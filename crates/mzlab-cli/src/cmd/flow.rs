//! The `flow` commands and the list of Flow steps.

use super::Entry;

// `flow recipe` and `flow archive` (the crate root is at its line limit)
#[cfg(not(target_family = "wasm"))]
#[path = "../archive_cmd.rs"]
pub(crate) mod archive_cmd;
// In the wasm build the command exists in the help but runs nowhere (it writes through `pack_cmd`, native only).
#[cfg(target_family = "wasm")]
mod archive_cmd {
    pub fn run(_: Vec<String>) -> crate::Outcome {
        crate::Outcome::fail("unknown command flow archive")
    }
}
#[path = "../flow_auto.rs"]
mod flow_auto;
#[path = "../flow_batch.rs"]
mod flow_batch;
#[path = "../recipe_cmd.rs"]
mod recipe_cmd;
use crate::Outcome;

/// `mzlab-cli flow command PLAN.json [--json]`: the script that reruns the plan, on stdout (or `flowcommand/1` with the script as `script`).
fn command(args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let args: Vec<String> = args.into_iter().filter(|a| a != "--json").collect();
    if let Err(e) = crate::argv::no_options(&args) {
        return Outcome::fail_error(&e);
    }
    let [path] = args.as_slice() else {
        return Outcome::fail("usage: mzlab-cli flow command PLAN.json [--json]");
    };
    let plan = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => return Outcome::fail(&format!("{path}: {e}")),
    };
    match mzlab_core::flow::command_route(&plan) {
        Ok(s) if json => {
            use mzlab_core::jsonb::{text, write, Obj};
            let doc = Obj::new()
                .put("schema", text("flowcommand/1"))
                .put("script", text(&s))
                .done();
            Outcome::ok((write(&doc) + "\n").into_bytes())
        }
        Ok(s) => Outcome::ok(s.into_bytes()),
        Err(e) => Outcome::fail_error(&e),
    }
}

fn report(args: Vec<String>) -> Outcome {
    crate::flow_report::run(args)
}

pub(crate) static TABLE: &[Entry] = &[
    Entry::new("flow run", "mzlab-cli flow run PLAN.json [--in FILE|FOLDER...] --out FOLDER [--set INSTANCE.NAME=VALUE...]   a whole Flow plan", |a| crate::flow_run::run(a, None)),
    Entry::new("flow auto", "mzlab-cli flow auto FILE... [--preset P] [--lib F...] [--set I.N=V...] [--out DIR]   Flow button plan", flow_auto::run).schema("flowauto/1").exits(&[0, 1, 2, 3, 4, 6]),
    Entry::new("flow batch", "mzlab-cli flow batch FILE... --out DIR [--preset P] [--lib F...] [--set I.N=V...] [--max-runtime T]   Flow button batch", flow_batch::run).schema("flowbatch/1").exits(&[0, 1, 2, 3, 4, 6, 9]),
    Entry::new("flow check", "mzlab-cli flow check PLAN.json|- [--set INSTANCE.NAME=VALUE...] [--json]   plan validity, no files", crate::flow_json::check).schema("flowcheck/1"),
    Entry::new("flow steps", "mzlab-cli flow steps [--json] [--compact] [--id ID[@V] [--template]]   Flow steps", crate::steps_cmd::run),
    Entry::new("flow tables", "mzlab-cli flow tables RUNDIR [--json]   feature tables of a run", crate::flow_report::tables::run).schema("tables/1").exits(&[0, 1, 2, 4]),
    Entry::new("flow defaults", "mzlab-cli flow defaults STEP[@V] [--json]   step parameters, limits", crate::flow_defaults::run).schema("step-params/1").exits(&[0, 2, 5]),
    Entry::new("flow report", "mzlab-cli flow report RUNDIR [--out FILE]   a run's report", report).exits(&[0, 2, 3, 4, 6]).schema("run-report/2"),
    Entry::new("flow record", "mzlab-cli flow record RUNDIR --roles ROLES.json [--decisions LOG] [--out FILE]   mzrun/2 record of a run", crate::flow_mzrun::record).schema("mzrun/2"),
    Entry::new("flow bp4nta", "mzlab-cli flow bp4nta RECORD [...] [--out PATH]   BP4NTA sheet", crate::flow_mzrun::bp4nta::run).schema("bp4nta/1"),
    Entry::new("flow archive", "mzlab-cli flow archive RUNDIR --out FILE [--in PATH...] [--dry-run] [--force]   one ZIP of a run", archive_cmd::run).schema("archive/1").exits(&[0, 1, 2, 3, 4, 6, 8]),
    Entry::new("flow verify", "mzlab-cli flow verify RECORD [OTHER]   check record fingerprints", crate::flow_mzrun::check).schema("verify/1"),
    Entry::new("flow recipe", "mzlab-cli flow recipe [FILE] [--json]   worked plans", recipe_cmd::run).schema("recipes/1").exits(&[0, 2, 5]),
    Entry::new("flow command", "mzlab-cli flow command PLAN.json [--json]   rerun script", command).schema("flowcommand/1").exits(&[0, 2, 3, 4]),
];
