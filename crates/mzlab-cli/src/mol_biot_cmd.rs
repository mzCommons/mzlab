//! `mzlab-cli mol biot (SPEC | OUT.csv) [--out PATH] [--json]`: BioTransformer by file exchange. `SPEC` (as in `mol parent`) gives the SMILES line the
//! tool takes for the parent; a `.csv` file (its output) is turned into the `imported/1` list that the `imported` input of `tp.generate` takes (or hand `tp.generate` the
//! CSV itself). The bytes of `mzlab_ops::run::feat::run_tp::biot_text`, which the hr `.wasm` (`tp_biot`) and the app (`feat/grafo`, kind `biot`) call too.

use mzlab_core::error::Error;
use mzlab_core::json::{Out, Value};
use mzlab_ops::run::feat::run_tp::biot_text;

use crate::plain::mol_draw_cmd::{parse_common, resolve, MolArgs};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli mol biot: BioTransformer by file exchange (nothing is run, bundled or sent anywhere).

usage: mzlab-cli mol biot SPEC [--out PATH] [--json]
       mzlab-cli mol biot OUT.csv [--out PATH]

  SPEC           the parent as in mol parent: smiles:TEXT (or a bare SMILES), a molfile path or -; the SMILES is written on one line,
                 to paste in the site of the tool or to give to its program: -ismi \"SMILES\" -ocsv OUT.csv
  OUT.csv        the output file of BioTransformer (a path ending in .csv): gives imported/1 on standard output (the compounds with their reaction, enzyme, biosystem
                 and precursor; the rows left out with their line and reason on standard error); tp.generate takes it, or the CSV itself, on its imported input
  --out PATH     write there instead of the standard output
  --json         with SPEC: that line inside a JSON object {schema, id, smiles, input}; errors as error/1

Exit codes: 1 the parent has no SMILES that BioTransformer can take; 2 bad option, SMILES or output file (no formula or mass column); 4 missing file; 6 --out.";

type Args = MolArgs;

fn parse(args: Vec<String>) -> Result<Args, Outcome> {
    parse_common(args, HELP, |_, _| None)
}

fn read_file(path: &str) -> Result<String, Outcome> {
    std::fs::read_to_string(path)
        .map_err(|_| Outcome::fail_error(&Error::new("err.cli.file").with("path", path)))
}

/// The input for the parent of `spec`: the card (`parent/1`) holds its SMILES and name, `biot_text` writes the line.
fn export(spec: &str, json: bool) -> Result<String, Outcome> {
    let spec = resolve(spec)?;
    let mut req = Out::default();
    req.raw("{\"spec\":").str(&spec).raw("}");
    let card =
        mzlab_feat::chem::parent_card::parent_json(&req.0).map_err(|e| Outcome::fail_error(&e))?;
    let v = mzlab_core::json::parse(card.as_bytes()).map_err(|e| Outcome::fail_error(&e))?;
    let get = |k: &str| v.get(k).and_then(Value::str).unwrap_or("").to_string();
    let (name, smiles) = (get("name"), get("smiles"));
    let mut parent = Out::default();
    parent
        .raw("{\"name\":")
        .str(&name)
        .raw(",\"smiles\":")
        .str(&smiles)
        .raw("}");
    let mut r = Out::default();
    r.raw("{\"parent\":").str(&parent.0).raw("}");
    let input = biot_text(&r.0).map_err(|e| Outcome::fail_error(&e))?;
    if !json {
        return Ok(input);
    }
    let mut o = Out::default();
    // the name of the parent: an unnamed one is `parent`
    let id = Some(name.trim())
        .filter(|n| !n.is_empty())
        .unwrap_or("parent");
    o.raw("{\"schema\":\"biot-input/1\",\"id\":")
        .str(id)
        .raw(",\"smiles\":")
        .str(&smiles)
        .raw(",\"input\":")
        .str(&input)
        .raw("}\n");
    Ok(o.0)
}

/// One line per row of the output that did not become a compound, for standard error (the same rows as `skipped` of `imported/1`).
fn left_out(list: &str) -> String {
    let Ok(v) = mzlab_core::json::parse(list.as_bytes()) else {
        return String::new();
    };
    let mut s = String::new();
    for r in v.get("skipped").map_or(&[][..], Value::arr) {
        let line = r.get("line").and_then(Value::f64).unwrap_or(0.0);
        let why = r.get("reason").and_then(Value::str).unwrap_or("");
        s += &format!("note: line {line} left out ({why})\n");
    }
    s
}

pub fn run(args: Vec<String>) -> Outcome {
    let a = match parse(args) {
        Ok(a) => a,
        Err(o) => return o,
    };
    let body = match a.pos.as_slice() {
        [spec] if spec.ends_with(".csv") => read_file(spec).and_then(|csv| {
            let mut r = Out::default();
            r.raw("{\"read\":").str(&csv).raw("}");
            biot_text(&r.0)
                .map(|j| format!("{j}\n"))
                .map_err(|e| Outcome::fail_error(&e))
        }),
        [spec] => export(spec, a.json),
        _ => Err(Outcome::fail("mol biot needs one SPEC or one OUT.csv")),
    };
    match body {
        Ok(text) => {
            let notes = if a.pos.first().is_some_and(|p| p.ends_with(".csv")) {
                left_out(&text)
            } else {
                String::new()
            };
            let mut o = crate::emit(text, &a.out);
            if o.code == 0 {
                o.stderr += &notes;
            }
            o
        }
        Err(o) => o,
    }
}

#[cfg(test)]
#[path = "mol_biot_cmd_tests.rs"]
mod tests;
