//! The batch of the page: `mzlab_core::flow::batch`, the code `mzlab-cli flow batch` runs, over JSON. The page runs the steps (flow-web-batch.js) and reports each
//! run of a group; which files go on and the bytes of `flowbatch/1` are decided here.
use crate::input::{facts_list, options, registry};
use crate::js_err;
use mzlab_core::error::Result;
use mzlab_core::flow::auto_input::unread;
use mzlab_core::flow::batch::{Batch, Lost, Pass, Problem};
use mzlab_core::flow::{plan_json, Mem, Room};
use mzlab_core::json::{parse, Out, Value};
use wasm_bindgen::prelude::*;

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::str).unwrap_or("").to_string()
}

/// `{"errors":[{"instance","file"|null,"error_key","params"?}],"undone":[{"instance","error_key"}],"stopped","align":{"mb","via"}|null}`, the errors in the order of the plan.
fn pass_of(b: &Batch, k: usize, json: &str) -> Result<Pass> {
    let v = parse(json.as_bytes())?;
    let mut p = Pass {
        stopped: v.get("stopped").and_then(Value::bool).unwrap_or(false),
        ..Pass::default()
    };
    for e in v.get("errors").map_or(&[][..], Value::arr) {
        let (file, step, error_key) = (text(e, "file"), text(e, "instance"), text(e, "error_key"));
        if file.is_empty() {
            let params = match e.get("params") {
                Some(Value::Obj(kv)) => kv.as_slice(),
                _ => &[],
            };
            let value = |v: &Value| v.str().unwrap_or("").to_string();
            let problem = Problem {
                instance: step,
                error_key,
                params: params.iter().map(|(n, v)| (n.clone(), value(v))).collect(),
            };
            b.failed(k, &mut p, problem);
        } else {
            p.lost.push(Lost {
                file,
                step,
                error_key,
            });
        }
    }
    let undone = v.get("undone").and_then(|u| u.arr().first());
    p.undone = undone.map(|u| (text(u, "instance"), text(u, "error_key")));
    let align = v.get("align");
    p.align = align
        .and_then(|a| a.get("mb"))
        .and_then(Value::f64)
        .map(|mb| Mem {
            mb,
            via: if align.map(|a| text(a, "via")).as_deref() == Some("slabs") {
                "slabs"
            } else {
                "memory"
            },
        });
    Ok(p)
}

/// The groups of a set of files and how far each one got.
#[wasm_bindgen]
pub struct FlowBatch {
    b: Batch,
}

#[wasm_bindgen]
impl FlowBatch {
    /// The arguments of `flow_auto`, and the files whose facts could not be read (`[{"file","detail"}]`).
    #[wasm_bindgen(constructor)]
    pub fn new(
        facts_json: &str,
        preset: &str,
        libraries_json: &str,
        sets: &str,
        steps_json: &str,
        unreadable_json: &str,
    ) -> std::result::Result<FlowBatch, JsValue> {
        let make = || {
            Batch::new(
                facts_list(facts_json)?,
                options(preset, libraries_json, sets)?,
                registry(steps_json)?,
                unread(unreadable_json)?,
            )
        };
        make().map(|b| FlowBatch { b }).map_err(js_err)
    }

    pub fn groups(&self) -> usize {
        self.b.auto.groups.len()
    }

    /// Group `k` as it has to run now: `{"id","preset","unit","files":[],"samples":"<samples/1>","parent":"<parent.json>"?,"plan":<mzflow/2>}`; `parent` is there only with the
    /// TP option: the page writes it next to `samples.json`, as the plan reads it as an input.
    pub fn group(&self, k: usize) -> String {
        let mut o = Out::default();
        let Some(g) = self.b.now(k) else {
            return "null".into();
        };
        o.raw("{\"id\":").str(&g.id);
        o.raw(",\"preset\":").str(&g.preset);
        o.raw(",\"unit\":").raw(if g.resolution == "lr" {
            "true"
        } else {
            "false"
        });
        o.raw(",\"files\":[");
        for (i, f) in g.files.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).str(f);
        }
        o.raw("],\"samples\":").str(&g.samples_json);
        if let Some(parent) = self.b.parent_file(k) {
            o.raw(",\"parent\":").str(&parent);
        }
        o.raw(",\"plan\":").raw(plan_json(&g.plan).trim()).raw("}");
        o.0
    }

    /// Group `k` runs the plan of the user (`mzflow/2`) as it is, with their sample list (`samples/1`) or, without one, the list of the group: `flow batch --plan`.
    pub fn use_plan(
        &mut self,
        k: usize,
        plan_json: &str,
        samples: Option<String>,
    ) -> std::result::Result<(), JsValue> {
        let plan = mzlab_core::flow::parse(plan_json.as_bytes()).map_err(js_err)?;
        self.b.use_plan(k, plan, samples).map_err(js_err)
    }

    /// Starts group `k`: false when its plan fails the check (nothing to run).
    pub fn begin(&mut self, k: usize) -> bool {
        k < self.groups() && self.b.begin(k)
    }

    /// Group `k` was not reached before Cancel.
    pub fn unreached(&mut self, k: usize) {
        if k < self.groups() {
            self.b.unreached(k);
        }
    }

    /// What a run of group `k` left (`pass_of`). True: the files that are left have to run again.
    pub fn report(&mut self, k: usize, pass_json: &str) -> std::result::Result<bool, JsValue> {
        if k >= self.groups() {
            return Ok(false);
        }
        let pass = pass_of(&self.b, k, pass_json).map_err(js_err)?;
        Ok(self.b.report(k, pass))
    }

    /// The tables of both polarities to pair now that the groups are done (`batch_pairs.rs`): `[{"pos","neg","csv","doc","params"}]`.
    pub fn twins(&self) -> String {
        self.b.twins_json()
    }

    /// The pairing that writes `csv` failed.
    pub fn twins_failed(&mut self, csv: &str, error_key: &str) {
        self.b.twins_failed(csv, error_key);
    }

    /// `flowbatch/1`: the memory of one job, how many run at once, and the paths written under the output folder, one per line.
    pub fn document(&self, budget_mb: f64, workers: usize, written: &str) -> String {
        let room = Room { budget_mb, workers };
        self.b.json(room, &|p| written.lines().any(|l| l == p))
    }
}

#[wasm_bindgen]
impl FlowBatch {
    /// As the constructor, with the TP option (`tp_json` as in `flow_auto_tp`).
    pub fn with_tp(
        facts_json: &str,
        preset: &str,
        libraries_json: &str,
        sets: &str,
        steps_json: &str,
        unreadable_json: &str,
        tp_json: &str,
    ) -> std::result::Result<FlowBatch, JsValue> {
        let make = || {
            let mut opts = options(preset, libraries_json, sets)?;
            opts.tp = Some(crate::input::tp_request(tp_json)?);
            Batch::new(
                facts_list(facts_json)?,
                opts,
                registry(steps_json)?,
                unread(unreadable_json)?,
            )
        };
        make().map(|b| FlowBatch { b }).map_err(js_err)
    }
}
