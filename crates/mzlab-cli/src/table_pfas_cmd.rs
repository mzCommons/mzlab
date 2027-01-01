//! `mzlab-cli table pfas`: PFAS evidence for the features of a table (`pfas/1`): the candidate formula, MD/C and m/C, and the diagnostic fragments, neutral losses and CF2 ladder of the
//! best MS2 scan of the mzML files given with `--ms2`. The bytes are the ones the browser panel shows (`mzlab_feat::flow_pfas`); `--dry-run` prints `pfas-plan/1` and computes nothing.

use mzlab_core::budget::MemBudget;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;
use mzlab_core::jsonb::{num, text};

use crate::extract;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli table pfas: PFAS evidence per feature (candidate formula, MD/C, m/C, diagnostic fragments, neutral losses, CF2 ladder).

usage: mzlab-cli table pfas TABLE [--ms2 FILE...] [--set NAME=VALUE...] [--json] [--dry-run] [--out PATH]

  TABLE         the `features` CSV or a .mzfeat; over max_features rows, those with the largest area are looked at and a warning says so
  --ms2 FILE    an mzML or .mzidx with MS1 and MS2 scans (repeat --ms2 for each file); without it only the formula, MD/C and m/C are given
  --set N=V     ion (default [M-H]-), tol_ppm 3 (composition), ms2_tol_ppm 5 and ms2_tol_da 0.002 (a product ion matches within the wider), min_rel 1 (% of the base peak), prec_tol 0.02 (Da), rt_tol 0.5 (min),
                max_features 5000, max_candidates 50, min_f 3 (fluorines a formula needs), scans 3 (nearest scans searched per file), elements C:1-30,H:0-10,F:3-40,O:0-6,N:0-1,S:0-1
  --json        the pfas/1 document (the default; stable keys, no final newline)
  --dry-run     print pfas-plan/1 and compute nothing
  --out PATH    write there instead of the standard output

The default elements have no Cl and no P. When the MS1 scans of a file show the 37Cl line of one or two chlorines, the formula is searched again with them and `chlorine`
says so (atoms, m2_ratio, applied, instead_of); with `elements` of your own it is only said. A compound with P needs `--set elements=...,P:1-2`.
An ion that may be an internal standard labelled with 13C has `labelled` (its evidence, the labelled formula when the unlabelled compound is in the table) and `formula` null.
Evidence only: a count of matched fragments and losses with their ppm error; nothing says what an ion is. Every default taken is in `params`, every automatic choice in `choices`.
Exit codes: 0 ok; 2 usage (bad option, bad --set, ion or elements the search refuses); 4 table or mzML missing or unreadable; 1 the table has no feature; 6 --out cannot be written.";

fn unreadable(path: &str, e: std::io::Error) -> Error {
    Error::new("err.pfas.input").with("detail", format!("{path}: {e}"))
}

fn read(path: &str) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| unreadable(path, e))
}

pub fn run(args: Vec<String>) -> Outcome {
    let p = match extract::parse(args, &["--ms2", "--set", "--out"], &["--dry-run"]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let [table] = p.pos.as_slice() else {
        return Outcome::fail(&format!(
            "table pfas takes one table, not {}; write --ms2 before each MS2 file: mzlab-cli table pfas --help",
            p.pos.len()
        ));
    };
    let mut params: Vec<(String, Value)> = Vec::new();
    for s in p.all("--set") {
        let Some((k, v)) = s.split_once('=') else {
            return Outcome::fail(&format!("--set takes NAME=VALUE, not {s}"));
        };
        params.push((
            k.trim().into(),
            v.trim().parse().map_or_else(|_| text(v.trim()), num),
        ));
    }
    let ms2 = p.all("--ms2");
    let go = || -> Result<String> {
        let bytes = read(table)?;
        let names: Vec<&str> = ms2
            .iter()
            // the platform's separator, so a Windows path gives the file name too (as the app does)
            .map(|f| {
                std::path::Path::new(f)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(f)
            })
            .collect();
        if p.flag("--dry-run") {
            return mzlab_feat::flow_pfas::pfas_plan(&params, &bytes, &names);
        }
        // a missing file is said before the formula search, not after it
        for f in &ms2 {
            std::fs::File::open(f).map_err(|e| unreadable(f, e))?;
        }
        let cap = MemBudget::mb(mzlab_core::budget_auto::native_auto_mb()).cap();
        let load = |k: usize| read(ms2[k]).map(Into::into);
        mzlab_feat::flow_pfas::pfas_read(&params, &bytes, &names, load, cap)
    };
    match go() {
        Err(e) => Outcome::fail_error(&e),
        Ok(t) => {
            let left = left_out(&t);
            let mut o = crate::emit(t, &p.out());
            if let Some((seen, rows)) = left.filter(|_| o.code == 0) {
                o.stderr += &format!("note.table.pfas.features: {seen} of {rows} features looked at, those with the largest area; --set max_features={rows} looks at all\n");
            }
            o
        }
    }
}

/// (features looked at, rows of the table) of a `pfas/1` document that leaves rows out; the plan of `--dry-run` has its own counts.
fn left_out(doc: &str) -> Option<(usize, usize)> {
    let v = mzlab_core::json::parse(doc.as_bytes()).ok()?;
    let rows = v.get("table_features").and_then(Value::f64)? as usize;
    let seen = v.get("features")?.arr().len();
    (seen < rows).then_some((seen, rows))
}

#[cfg(test)]
#[path = "table_pfas_cmd_tests.rs"]
mod tests;
