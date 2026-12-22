//! `mzlab-cli ion read TEXT [--set NAME=VALUE...] [--out PATH]`: every valid reading of a typed text (`read/1`, `mzlab_core::textread::route`),
//! byte for byte what the page and the app answer for the same request. Exit 2 when the text has no valid reading (the answer still comes out).

use std::path::PathBuf;

use mzlab_core::json::Value;
use mzlab_core::jsonb::{num, text, write, Obj};

use crate::Outcome;

pub const HELP: &str = "mzlab-cli ion read: every valid reading of a typed text, ranked, never one silent choice (JSON).

usage: mzlab-cli ion read TEXT [--set NAME=VALUE...] [--out PATH]

  TEXT           a number, an m/z (305.12 5 ppm, m/z 305.1, 288.2+16), a retention time (rt 4.2, 4.2 min), a range (250.8-251.5),
                 an expression (305.1 - 261.1), a formula with an optional adduct (C9H8O4 [M-H]-), a SMILES or an InChI
  --set res=hr|lr   high or unit resolution: it changes the ranking of the readings (default lr)
  --set pol=+|-     the polarity: the adduct a formula gets by default (default: unknown)
  --set want=K,K    keep only these kinds (mz, rt, range, expr, number, formula, smiles, inchi, name, command);
                    want=name alone looks TEXT up in the built-in catalog and the contaminant lists: every compound of that name with its
                    formula and adduct, the one written after the name (DBP [M+Na]+, DBP+16) if any, and names that hold the text
  --set ans=N       the value `Ans` stands for in an expression (default 0)
  --out PATH     write there instead of the standard output

The answer is {schema \"read/1\", text, context, readings: [{kind, score, ...}], not_wanted, error (only without readings)}.
Exit 0 with at least one reading, 2 when there is none or TEXT is empty. A reading is a candidate, never an identification.";

/// The request of the arguments; `Ok(None)` = help.
fn request(args: Vec<String>) -> Result<Option<(String, Option<PathBuf>)>, String> {
    let (mut pos, mut out, mut o) = (Vec::new(), None, Obj::new());
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Ok(None),
            "--json" => {}
            "--out" => out = Some(PathBuf::from(it.next().ok_or("--out needs a path")?)),
            "--set" => {
                let kv = it.next().ok_or("--set needs NAME=VALUE")?;
                let (k, v) = kv.split_once('=').ok_or("--set needs NAME=VALUE")?;
                match (k, v) {
                    ("res", "hr" | "lr") => o.set("hr", Value::Bool(v == "hr")),
                    ("pol", "+" | "-") => o.set("pol", num(if v == "+" { 1.0 } else { -1.0 })),
                    ("want", _) => {
                        let kinds = v.split(',').map(|k| text(k.trim()));
                        o.set("want", Value::Arr(kinds.collect()));
                    }
                    ("ans", _) => {
                        let n = v.parse::<f64>().ok().filter(|x| x.is_finite());
                        o.set(
                            "ans",
                            num(n.ok_or(format!("--set ans needs a number, not {v:?}"))?),
                        );
                    }
                    _ => return Err(format!("unknown --set {k}={v}")),
                }
            }
            f if f.starts_with("--") => return Err(format!("unknown option {f}")),
            _ => pos.push(a),
        }
    }
    let t = pos.join(" ");
    if t.trim().is_empty() {
        return Err("ion read needs a TEXT".into());
    }
    Ok(Some((
        write(&Obj::new().put("text", text(&t)).extend(o).done()),
        out,
    )))
}

/// The text of a request that asks for names alone: they come from the catalogue and the lists, which the reader of the other kinds does not hold.
fn names_only(req: &str) -> Option<String> {
    let v = mzlab_core::json::parse(req.as_bytes()).ok()?;
    let want = v.get("want")?.arr();
    (want.len() == 1 && want[0].str() == Some("name"))
        .then(|| v.get("text").and_then(Value::str).map(str::to_string))?
}

pub fn run(args: Vec<String>) -> Outcome {
    let (req, out) = match request(args) {
        Ok(Some(r)) => r,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(m) => return Outcome::fail(&m),
    };
    let answer = match names_only(&req) {
        Some(t) => crate::plain::mol_find_cmd::read_names(&t).map(|j| {
            let n = usize::from(!j.contains("\"readings\":[]"));
            (j, n)
        }),
        None => mzlab_core::textread::route_counted(&req),
    };
    match answer {
        Ok((j, n)) => {
            let mut o = crate::emit(format!("{j}\n"), &out);
            if n == 0 && o.code == 0 {
                o.code = 2;
                o.stderr =
                    "error: the text has no valid reading (see `error` in the answer)\n".into();
            }
            o
        }
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "ion_read_tests.rs"]
mod tests;
