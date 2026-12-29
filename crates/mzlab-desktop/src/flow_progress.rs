//! The jobs a `flow/run` has finished so far, for the route `flow/progress` that the Flow page asks while a plan runs (one run at a time).
//! `flow_run` calls `start` and gives the result to the runner; the route answers with `snapshot`.

use mzlab_core::Result;
use serde_json::{json, Value};

use crate::engine::State;
use crate::rpc::{text, Answer};

static JOBS: std::sync::Mutex<Vec<Value>> = std::sync::Mutex::new(Vec::new());

/// Empties the list and gives the runner the function that fills it after each job.
pub(crate) fn start() -> mzlab_cli::flow::DoneFn {
    JOBS.lock().unwrap_or_else(|e| e.into_inner()).clear();
    std::sync::Arc::new(|id, item, ms, cached, err| {
        let job = json!({ "id": id, "item": item, "ms": ms, "cached": cached, "error": err });
        JOBS.lock().unwrap_or_else(|e| e.into_inner()).push(job);
    })
}

impl State {
    /// `{}` -> `{jobs: [{id, item, ms, cached, error}]}`: the jobs of the run in progress (or the last one) that have finished.
    pub(crate) fn flow_progress(&self, _p: &Value) -> Result<Answer> {
        let jobs = JOBS.lock().unwrap_or_else(|e| e.into_inner()).clone();
        text(json!({ "jobs": jobs }).to_string())
    }
}

/// Per desktop session. Never hold the mutex while reading data or computing.
#[derive(Default)]
pub(crate) struct Reports {
    running: bool,
    cancelled: bool,
    done: usize,
    total: usize,
    run: u64,
}

impl State {
    fn report_state(&self) -> std::sync::MutexGuard<'_, Reports> {
        self.reports.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// flow/reports runs on the binary body. Poll with op=progress. To stop
    /// just that batch, send op=cancel and the run number from progress.
    pub(crate) fn flow_reports(&self, p: &Value, body: &[u8]) -> Result<Answer> {
        let invalid = || mzlab_core::Error::new("err.flow.json");
        {
            let mut s = self.report_state();
            match p.get("op").map(Value::as_str) {
                Some(Some("progress" | "cancel")) => {
                    if p["op"] == "cancel" {
                        let run = p["run"].as_u64().ok_or_else(invalid)?;
                        if s.running && s.run == run && (s.total == 0 || s.done < s.total) {
                            s.cancelled = true;
                            crate::job_signal::note_cancel();
                        }
                    }
                    return text(
                        json!({"run":s.run, "running":s.running, "cancelled":s.cancelled,
                        "done":s.done, "total":s.total})
                        .to_string(),
                    );
                }
                None | Some(Some("run")) if !s.running => {
                    *s = Reports {
                        running: true,
                        run: s.run + 1,
                        ..Reports::default()
                    };
                }
                // what each report misses, without running one
                Some(Some("ready")) => return text(mzlab_feat::flow_reports::run(body)?),
                Some(Some("map")) => return text(mzlab_feat::flow_reports::emerging_map(body)?),
                _ => return Err(invalid()),
            }
        }
        struct Batch<'a>(&'a State);
        impl Drop for Batch<'_> {
            fn drop(&mut self) {
                self.0.report_state().running = false;
            }
        }
        let _batch = Batch(self);
        let ready = mzlab_feat::flow_reports::run(body)?;
        let output = mzlab_feat::flow_reports::with_progress(&ready, |done, total| {
            let mut s = self.report_state();
            s.done = done;
            s.total = total;
            !s.cancelled
        })?;
        text(output)
    }
}

#[test]
fn cancel_targets_only_the_current_report_batch() {
    let _events = crate::job_signal::EVENTS.lock().unwrap();
    let state = State::new();
    *state.report_state() = Reports {
        running: true,
        run: 2,
        total: 3,
        done: 1,
        cancelled: false,
    };
    let stop = |run| {
        let request = json!({"op":"cancel","run":run});
        let Answer::Text(reply) = state.rpc("flow/reports", &request, &[]).unwrap() else {
            panic!("missing progress");
        };
        serde_json::from_str::<Value>(&reply).unwrap()
    };
    assert!(state.rpc("flow/reports", &json!({}), &[]).is_err());
    assert_eq!(stop(1)["cancelled"], false);
    assert_eq!(stop(2)["cancelled"], true);
    assert_eq!(stop(2)["done"], 1);
    assert!(crate::job_signal::take_events().0);
}
