//! `--max-runtime` of `flow run`: a time limit that never cuts a step. Once the limit has passed, a job that has not started ends with `err.cli.timeout`
//! instead of running (the ones running finish whole); a rerun takes the finished steps from the cache. The clock is injected, so tests never sleep.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use mzlab_core::error::Error;
use mzlab_core::flow::Run;

use crate::flow::FileRunner;
use crate::Outcome;

pub(crate) const KEY: &str = "err.cli.timeout";

/// Seconds since a fixed start.
pub(crate) type Clock = Arc<dyn Fn() -> f64 + Send + Sync>;

/// The clock of a real run.
pub(crate) fn wall() -> Clock {
    #[cfg(test)]
    if let Some(c) = tests::CLOCK.with(|c| c.borrow().clone()) {
        return c;
    }
    let t0 = Instant::now();
    Arc::new(move || t0.elapsed().as_secs_f64())
}

impl FileRunner {
    /// The runner with the working memory of the alignment set to `mb` (None: the automatic budget) and the time limit of the run.
    pub(crate) fn armed(mut self, mb: Option<f64>, limit: Option<Limit>) -> FileRunner {
        if let Some(mb) = mb {
            self.budget = crate::flow_out::Budget::given(mb);
        }
        self.limit = limit;
        self
    }
}

/// A limit in seconds on a clock, counted from the moment it was made.
pub(crate) struct Limit {
    secs: f64,
    start: f64,
    clock: Clock,
    /// User cancellation from the batch page or Ctrl-C, independent of the deadline.
    stop: Option<Arc<AtomicBool>>,
}

impl Limit {
    pub(crate) fn new(secs: f64, clock: Clock) -> Limit {
        Limit {
            secs,
            start: clock(),
            clock,
            stop: None,
        }
    }

    /// The same limit, over as soon as `stop` is up.
    pub(crate) fn or_when(mut self, stop: Option<Arc<AtomicBool>>) -> Limit {
        self.stop = stop;
        self
    }

    fn elapsed(&self) -> f64 {
        (self.clock)() - self.start
    }

    /// Tell a user cancellation apart from a deadline, including when both are armed.
    pub(crate) fn expired(&self) -> Option<Error> {
        let at = self.elapsed();
        if self.stop.as_ref().is_some_and(|s| s.load(Ordering::SeqCst)) {
            return Some(Error::new("err.flow.cancelled"));
        }
        (at >= self.secs).then(|| {
            Error::new(KEY)
                .with("elapsed_s", format!("{at:.1}"))
                .with("limit_s", self.secs)
        })
    }
}

/// `90s`, `20m`, `2h` (a number, decimals allowed, and the unit) in seconds.
pub(crate) fn parse(text: &str) -> Result<f64, String> {
    parse_for("--max-runtime", text)
}

pub(crate) fn parse_for(flag: &str, text: &str) -> Result<f64, String> {
    let bad = || format!("{flag} {text}: expected a number and a unit, as 90s, 20m or 2h");
    let (n, unit) = text
        .split_at_checked(text.len().saturating_sub(1))
        .ok_or_else(bad)?;
    let k = match unit {
        "s" => 1.0,
        "m" => 60.0,
        "h" => 3600.0,
        _ => return Err(bad()),
    };
    n.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n > 0.0)
        .map(|n| n * k)
        .ok_or_else(bad)
}

/// What the stop left: the steps whose jobs were not started (`left`, with those that wait for them) and the steps done.
pub(crate) struct Stopped {
    pub limit_s: f64,
    pub elapsed_s: f64,
    pub done: usize,
    pub left: usize,
}

/// `Some` when a job of `run` was refused by the limit and no step failed for another reason (a real failure keeps its exit code).
pub(crate) fn stopped(run: &Run) -> Option<Stopped> {
    let timed =
        |a: &&mzlab_core::flow::Activity| a.error.as_ref().is_some_and(|e| e.error_key == KEY);
    let first = run.activities.iter().find(timed)?;
    let e = first.error.as_ref()?;
    let get = |k: &str| {
        e.params
            .iter()
            .find(|(n, _)| n == k)
            .and_then(|(_, v)| v.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    let left = run.activities.iter().filter(timed).count() + run.skipped.len();
    Some(Stopped {
        limit_s: get("limit_s"),
        elapsed_s: get("elapsed_s"),
        done: run.activities.iter().filter(|a| a.error.is_none()).count(),
        left,
    })
}

/// Turns the outcome of a run into the stop of the limit when that is the only reason it failed: exit 9 and the message; a real failure keeps its code.
pub(crate) fn finish(run: &Run, o: &mut Outcome, out: &std::path::Path) {
    let only_timed = run
        .activities
        .iter()
        .filter_map(|a| a.error.as_ref())
        .all(|e| e.error_key == KEY);
    if let Some(stop) = stopped(run).filter(|_| o.code == 1 && only_timed) {
        o.code = crate::exit::TIMEOUT;
        o.stderr = message(&stop, out);
    }
}

/// The last lines on stderr of a stopped run.
pub(crate) fn message(s: &Stopped, out: &std::path::Path) -> String {
    format!(
        "stopped: --max-runtime {} s reached after {:.1} s; {} steps done, {} left\nhint: run the same command again to resume; the finished steps are in {}\n",
        s.limit_s,
        s.elapsed_s,
        s.done,
        s.left,
        out.display()
    )
}

/// The `stopped` member of `flowrun/1` (written only when the limit stopped the run).
pub(crate) fn json(s: &Stopped) -> String {
    format!(
        ",\"stopped\":{{\"reason\":\"max_runtime\",\"limit_s\":{},\"elapsed_s\":{:.1},\"done\":{},\"left\":{}}}",
        s.limit_s, s.elapsed_s, s.done, s.left
    )
}

thread_local! {
    /// The limit of the command running on this thread (`--max-runtime` / `MZLAB_MAX_RUNTIME` of the commands other than `flow run` and `flow batch`).
    static LIMIT: RefCell<Option<Arc<Limit>>> = const { RefCell::new(None) };
}

/// The limit of this thread, for a pool worker (`idx_cache::carry`).
pub(crate) fn current() -> Option<Arc<Limit>> {
    LIMIT.with(|l| l.borrow().clone())
}

pub(crate) fn set(l: Option<Arc<Limit>>) {
    LIMIT.with(|c| *c.borrow_mut() = l);
}

/// The limit of the command `name`; `flow run`, `flow batch`, `flow sweep` and `flow queue` read their own `--max-runtime`.
pub(crate) fn start(name: &str, args: &mut Vec<String>) -> Result<(), String> {
    if matches!(
        name,
        "flow run" | "flow batch" | "flow sweep" | "flow queue"
    ) {
        set(None);
        return Ok(());
    }
    take_flag(args)
}

/// Takes `--max-runtime TIME` out of `args` and starts the limit of this command: the flag, else `MZLAB_MAX_RUNTIME`, else none.
pub(crate) fn take_flag(args: &mut Vec<String>) -> Result<(), String> {
    take_flag_env(args, std::env::var("MZLAB_MAX_RUNTIME").ok())
}

/// `take_flag` with the value of the variable given (a test never sets the real one: the tests run side by side).
pub(crate) fn take_flag_env(args: &mut Vec<String>, env: Option<String>) -> Result<(), String> {
    let mut text = None;
    while let Some(i) = args.iter().position(|a| a == "--max-runtime") {
        let v = args
            .get(i + 1)
            .filter(|v| !v.starts_with("--"))
            .ok_or("--max-runtime needs a time: 90s, 20m or 2h")?
            .clone();
        args.drain(i..i + 2);
        if text.replace(v).is_some() {
            return Err("--max-runtime is given twice: it takes one value".into());
        }
    }
    let text = text.or(env.filter(|v| !v.is_empty()));
    let secs = text.map(|t| parse(&t).map_err(|m| m.replace("--max-runtime", "max runtime")));
    set(match secs {
        Some(s) => Some(Arc::new(Limit::new(s?, wall()))),
        None => None,
    });
    Ok(())
}

/// Called before a piece of work that is kept when it ends (an index build): the error of the limit once the time is up, else nothing.
pub(crate) fn guard() -> mzlab_core::error::Result<()> {
    match current().and_then(|l| l.expired()) {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

#[cfg(test)]
#[path = "flow_limit_tests.rs"]
mod tests;
