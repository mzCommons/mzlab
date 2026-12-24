//! `mzlab-cli mol fukui-sites SITES.json --reactivity REATT.json [--out PATH] [--json]`: the classes of sites a run left for every product
//! (`sites/1` of `tp.position`) beside the condensed Fukui f(-) of the parent (`reatt/1` of `structure.reactivity`), as one table. The bytes of
//! `mzlab_feat::interp::fukui_sites`, which the `interp` `.wasm` (`fukui_sites`) and the app (`feat/interp/fukui_sites`) call too.

use std::path::PathBuf;

use mzlab_core::error::Error;
use mzlab_feat::interp::fukui_sites::{fukui_sites_csv, fukui_sites_json};

use crate::Outcome;

pub const HELP: &str = "mzlab-cli mol fukui-sites: the changed sites of a run beside the reactivity of its parent (a prediction, never a level and never a filter).

usage: mzlab-cli mol fukui-sites SITES.json --reactivity REATT.json [--out PATH] [--json]

  SITES.json       the sites/1 of the run (the output of the step tp.position)
  --reactivity F   the reatt/1 of the same parent (the output of the step structure.reactivity, or `mzlab-cli flow run` on a plan that has it)
  --out PATH       write there instead of the standard output
  --json           the fukui-sites/1 object instead of the table; errors as error/1

Every number is a prediction and carries the suffix _pred: f_minus_mean_pred is the mean f(-) of the atoms of the class, rank_pred its rank among the
classes of that row (1 = the most reactive), ranks how many ranks that row has. A row whose change is not an electrophilic attack has no prediction and
is left out; a halogenation carries a caveat.

Exit codes: 2 bad option, unreadable sites/1 or reactivity; 4 missing file; 6 --out.";

#[derive(Default)]
struct Args {
    pos: Vec<String>,
    reactivity: Option<String>,
    out: Option<PathBuf>,
    json: bool,
}

fn parse(args: Vec<String>) -> Result<Args, Outcome> {
    let mut r = Args::default();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut value = |name: &str| {
            it.next()
                .ok_or_else(|| Outcome::fail(&format!("{name} needs a value")))
        };
        match a.as_str() {
            "--help" | "-h" => return Err(Outcome::ok(format!("{HELP}\n").into_bytes())),
            "--json" => r.json = true,
            "--reactivity" => r.reactivity = Some(value("--reactivity")?),
            "--out" => r.out = Some(PathBuf::from(value("--out")?)),
            o if o.starts_with("--") => return Err(Outcome::fail(&format!("unknown option {o}"))),
            _ => r.pos.push(a),
        }
    }
    Ok(r)
}

fn read_file(path: &str) -> Result<String, Outcome> {
    std::fs::read_to_string(path)
        .map_err(|_| Outcome::fail_error(&Error::new("err.cli.file").with("path", path)))
}

pub fn run(args: Vec<String>) -> Outcome {
    let a = match parse(args) {
        Ok(a) => a,
        Err(o) => return o,
    };
    let (sites, reatt) = match (a.pos.as_slice(), &a.reactivity) {
        ([f], Some(r)) => match (read_file(f), read_file(r)) {
            (Ok(s), Ok(r)) => (s, r),
            (Err(o), _) | (_, Err(o)) => return o,
        },
        _ => {
            return Outcome::fail(
                "mol fukui-sites needs one SITES.json and --reactivity REATT.json",
            );
        }
    };
    let text = if a.json {
        fukui_sites_json(&sites, &reatt)
    } else {
        fukui_sites_csv(&sites, &reatt)
    };
    match text {
        Ok(t) => crate::emit(t, &a.out),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "mol_fukui_sites_cmd_tests.rs"]
mod tests;
