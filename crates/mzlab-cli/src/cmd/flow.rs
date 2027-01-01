//! The `flow` commands and the list of Flow steps.

use super::{features, Entry};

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
pub(crate) mod flow_batch;
#[path = "../flow_facts.rs"]
mod flow_facts;
#[path = "../flow_package_cmd.rs"]
mod flow_package_cmd;
#[path = "../flow_preview_cmd.rs"]
mod flow_preview_cmd;
#[path = "../flow_report_libraries.rs"]
mod flow_report_libraries;
#[path = "../flow_report_text.rs"]
mod flow_report_text;
#[path = "../flow_results_cmd.rs"]
mod flow_results_cmd;
#[path = "../flow_signals_cmd.rs"]
mod flow_signals_cmd;
#[path = "../flow_tp_args.rs"]
mod flow_tp_args;
#[path = "../flow_why.rs"]
mod flow_why;
pub(crate) use flow_why::FileRoots;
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
    if args
        .iter()
        .any(|a| matches!(a.as_str(), "--lib" | "--help" | "-h"))
    {
        return flow_report_libraries::run(args);
    }
    if args.iter().any(|a| a == "--facts" || a == "--check") {
        return flow_report_text::run(args);
    }
    crate::flow_report::run(args)
}

pub(crate) static TABLE: &[Entry] = &[
    Entry::new("flow run", "mzlab-cli flow run PLAN.json [--in F...] (--dry-run | --out DIR) [--set I.N=V...]   run a plan", |a| crate::flow_run::run(a, None)).examples(&["mzlab-cli flow run PLAN.json --out DIR"]),
    Entry::new("flow auto", "mzlab-cli flow auto FILE... [--sample LIST] [--preset P] [--lib F...] [--set I.N=V...] [--out DIR]   plan", flow_auto::run).schema("flowauto/1").exits(&[0, 1, 2, 3, 4, 6]),
    Entry::new("flow batch", "mzlab-cli flow batch FILE... --out DIR [--sample LIST] [--lib F...] [--set I.N=V...]   run plans", flow_batch::run).schema("flowbatch/1").exits(&[0, 1, 2, 3, 4, 6]),
    Entry::new("flow sweep", "mzlab-cli flow sweep FILE... --out DIR --vary I.N=V1,V2... [options of flow batch]   try values, compare", flow_batch::sweep::run).schema("flowsweep/1").exits(&[0, 1, 2, 3, 4, 5, 6]),
    Entry::new("flow queue", "mzlab-cli flow queue [JOBS.json] [--job JSON...] --out DIR [--in FOLDER...] [--dry-run]   studies in turn", flow_batch::queue::run).schema("flowqueue/1").exits(&[0, 1, 2, 3, 4, 5, 6]),
    Entry::new("flow check", "mzlab-cli flow check PLAN.json|- [--set I.N=V...] [--json]   plan validity", crate::flow_json::check).schema("flowcheck/1"),
    Entry::new("flow steps", "mzlab-cli flow steps [--json] [--compact] [--id ID[@V] [--template]]   steps", crate::steps_cmd::run),
    Entry::new("flow tables", "mzlab-cli flow tables RUNDIR [--json]   run feature tables", crate::flow_report::tables::run).schema("tables/1").exits(&[0, 1, 2, 4]),
    Entry::new("flow missing", "mzlab-cli flow missing RUN (--mz M | --formula F)   ion missing", flow_why::run).schema("why-missing/1").exits(&[0, 2, 4, 6]),
    Entry::new("flow signals", flow_signals_cmd::USAGE, flow_signals_cmd::run).schema("signals/1").exits(&[0, 2, 4, 6]),
    Entry::new("flow preview", flow_preview_cmd::USAGE, flow_preview_cmd::run).schema("flowpreview/1"),
    Entry::new("flow defaults", "mzlab-cli flow defaults STEP[@V] [--json]   parameters", crate::flow_defaults::run).schema("step-params/1").exits(&[0, 2, 5]),
    Entry::new("flow report", "mzlab-cli flow report PATH [--lib F...] [--inclusion ID] [--sheet BOOK.xlsx | --tables] [--samples S.json] [--out FILE]   report", report).exits(&[0, 2, 3, 4, 6]).schema("run-report/2"),
    Entry::new("flow record", "mzlab-cli flow record RUNDIR --roles F [--decisions F] [--out FILE]   record", crate::flow_mzrun::record).schema("mzrun/2"),
    Entry::new("flow bp4nta", "mzlab-cli flow bp4nta RECORD [...] [--out PATH]   BP4NTA", crate::flow_mzrun::bp4nta::run).schema("bp4nta/1"),
    Entry::new("flow archive", "mzlab-cli flow archive RUNDIR --out FILE [--in PATH...] [--dry-run] [--force]   ZIP", archive_cmd::run).schema("archive/1").exits(&[0, 1, 2, 3, 4, 6, 8]),
    flow_results_cmd::ENTRY,
    flow_package_cmd::SAVE,
    flow_package_cmd::OPEN,
    flow_package_cmd::IMPORT,
    Entry::new("flow verify", "mzlab-cli flow verify RECORD [OTHER]   check hashes", crate::flow_mzrun::check).schema("verify/1"),
    Entry::new("flow recipe", "mzlab-cli flow recipe [FILE] [--json]   worked plans", recipe_cmd::run).schema("recipes/1").exits(&[0, 2, 5]),
    Entry::new("flow command", "mzlab-cli flow command PLAN.json [--json]   rerun script", command).schema("flowcommand/1").exits(&[0, 2, 3, 4]),
];
