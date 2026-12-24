//! `mzlab-cli mol baseline STRUCTURES.csv [--table T.csv] [--id COL] [--out PATH] [--json]`: the floor of aquatic toxicity of each structure, for a product that no
//! record names. The bytes of `mzlab_feat::hypo::baseline::baseline_text`, which the molkit `.wasm` (`baseline`) and the app (`feat/grafo`, kind `baseline`) call too.

use std::path::PathBuf;

use mzlab_core::error::Error;
use mzlab_core::json::{Out, Value};
use mzlab_feat::hypo::baseline::baseline_text;

use crate::Outcome;

pub const HELP: &str = "mzlab-cli mol baseline: the floor of aquatic toxicity of a structure, from its logP and one published equation.

usage: mzlab-cli mol baseline STRUCTURES.csv [--table TABLE.csv [--id COL]] [--out PATH] [--json]

  STRUCTURES.csv  a CSV or TSV with a SMILES column and an optional ID column (id, name, feature, ...); a row with no ID is `s<line>`; rows left out (no_smiles,
                  bad_smiles, duplicate_id) are listed with their line on standard error
  --table FILE    the table with baseline_fish_lc50_mg_l_pred, baseline_logp_pred and baseline_provenance added (matched on --id, default the first id-like column;
                  written as comma-separated text; structure IDs with no row on standard error)
  --id COL        the ID column of the table
  --out PATH      write there instead of the standard output
  --json          always the JSON object baseline/1 (the table in `table`); errors as error/1

What the number is: the fish 96-h LC50 that the published non-polar narcosis equation gives for the Crippen logP of the structure (Veith, Call & Brooke 1983). It is a
QSAR prediction, not a measurement, and it is a floor: a compound that reacts with its target, or acts on one, is more toxic than this, never less. Each structure
carries the groups found in it that say the floor is the wrong number for it, and no value at all above logP 5 or 1000 Da.

Exit codes: 2 bad option or file (no SMILES column, no usable row, existing _pred columns, no ID column in the table); 4 missing file; 6 --out.";

#[derive(Default)]
struct Args {
    pos: Vec<String>,
    table: Option<String>,
    id: Option<String>,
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
            "--table" => r.table = Some(value("--table")?),
            "--id" => r.id = Some(value("--id")?),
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

/// One `note:` line per row left out and per structure that matched no row of the table.
fn notes(v: &Value) -> String {
    let mut s = String::new();
    for r in v.get("skipped").map_or(&[][..], Value::arr) {
        let line = r.get("line").and_then(Value::f64).unwrap_or(0.0);
        let why = r.get("reason").and_then(Value::str).unwrap_or("");
        s += &format!("note: line {line} left out ({why})\n");
    }
    for u in v.get("unmatched").map_or(&[][..], Value::arr) {
        s += &format!(
            "note: structure {} is not in the table\n",
            u.str().unwrap_or("")
        );
    }
    s
}

/// The request from the files named on the command line.
fn request(a: &Args) -> Result<String, Outcome> {
    let [structures] = a.pos.as_slice() else {
        return Err(Outcome::fail("mol baseline needs one STRUCTURES file"));
    };
    if a.id.is_some() && a.table.is_none() {
        return Err(Outcome::fail("--id goes with --table"));
    }
    let mut req = Out::default();
    req.raw("{\"structures\":").str(&read_file(structures)?);
    if let Some(t) = &a.table {
        req.raw(",\"table\":").str(&read_file(t)?);
    }
    if let Some(id) = &a.id {
        req.raw(",\"id\":").str(id);
    }
    req.raw("}");
    Ok(req.0)
}

pub fn run(args: Vec<String>) -> Outcome {
    let a = match parse(args) {
        Ok(a) => a,
        Err(o) => return o,
    };
    let req = match request(&a) {
        Ok(r) => r,
        Err(o) => return o,
    };
    let json = match baseline_text(&req) {
        Ok(j) => j,
        Err(e) => return Outcome::fail_error(&e),
    };
    let v = match mzlab_core::json::parse(json.as_bytes()) {
        Ok(v) => v,
        Err(e) => return Outcome::fail_error(&e),
    };
    let text = match (a.json, v.get("table")) {
        (false, Some(t)) => t.str().unwrap_or("").to_string(),
        _ => format!("{json}\n"),
    };
    let mut o = crate::emit(text, &a.out);
    if o.code == 0 {
        o.stderr += &notes(&v);
    }
    o
}

#[cfg(test)]
#[path = "mol_baseline_cmd_tests.rs"]
mod tests;
