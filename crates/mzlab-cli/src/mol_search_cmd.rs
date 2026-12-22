//! `mzlab-cli mol search --sub QUERY TARGET... | --db LIST [--set stereo=1] [--set max=N] [--out PATH]`: where a drawn moiety occurs in the
//! given structures (`substructure/1`) or in a structure list (`substructure_db/1`), byte for byte what the desktop route `feat/grafo` (`kind: "sub"`) and the
//! `molkit` `.wasm` answer.

use std::path::PathBuf;

use mzlab_core::json::Out;

use crate::Outcome;

pub const HELP: &str = "mzlab-cli mol search: where a substructure occurs in structures, as JSON (substructure/1).

usage: mzlab-cli mol search --sub QUERY TARGET... [--set NAME=VALUE...] [--out PATH]
       mzlab-cli mol search --sub QUERY --db LIST [--set NAME=VALUE...] [--out PATH]

  QUERY           the substructure: a molfile (V2000/V3000, with atom lists, generic atoms A Q X * and query bonds) or a
                  SMILES; a path to a file or the text itself (- reads the standard input)
  TARGET          one or more structures, each a path to a molfile or a SMILES file, or a SMILES
  --db LIST       a structure list instead of targets: an SDF, a SMILES list (one per line, SMILES then name) or a table with a
                  smiles column such as the molecules catalog (mzlab/web/molecules/catalogue.csv); a path or - for the standard input
  --set stereo    1 = defined stereo centers and double bonds of the query must be the same in the target (default 0)
  --set max       at most this many matches per target (1-1000, default 1000)
  --out PATH      write there instead of the standard output

The answer is {\"schema\": \"substructure/1\", \"atoms\", \"stereo\", \"hits\": [{i, n, maps}], \"errors\": [{i, error}]}: for every target that
contains the query, its distinct matches as the target atoms (from 0) of each query atom; explicit query hydrogens ask for at least that
many hydrogens and have no column. With --db the answer is {\"schema\": \"substructure_db/1\", \"atoms\", \"stereo\", \"source\", \"total\", \"skipped\",
\"hits\": [{i, name, id, structure, n, maps}], \"errors\": [{i, name, error}]}. A hit is a suspect to check, never an identification.";

/// The text of an argument: a file when one exists at that path, the standard input for -, else the argument itself.
fn text(arg: &str) -> Result<String, String> {
    if arg == "-" || std::path::Path::new(arg).is_file() {
        return crate::emit::text_in(arg);
    }
    Ok(arg.to_string())
}

/// The request of the `.wasm` from the command line.
fn request(
    query: &str,
    targets: &[String],
    db: Option<&str>,
    sets: &[(String, String)],
) -> Result<String, String> {
    let mut o = Out::default();
    o.raw("{\"query\":").str(&text(query)?);
    if let Some(d) = db {
        let list = if d == "-" {
            text(d)?
        } else {
            std::fs::read_to_string(d).map_err(|e| format!("{d}: {e}"))?
        };
        o.raw(",\"db\":").str(&list);
    } else {
        o.raw(",\"targets\":[");
        for (k, t) in targets.iter().enumerate() {
            o.raw(if k > 0 { "," } else { "" }).str(&text(t)?);
        }
        o.raw("]");
    }
    for (k, v) in sets {
        match k.as_str() {
            "stereo" => match v.as_str() {
                "1" | "true" => o.raw(",\"stereo\":true"),
                "0" | "false" => o.raw(",\"stereo\":false"),
                _ => return Err(format!("--set stereo: {v} is not 0 or 1")),
            },
            "max" => match v.parse::<u32>() {
                Ok(n) if (1..=1000).contains(&n) => o.raw(",\"max\":").int(i64::from(n)),
                _ => return Err(format!("--set max: {v} is not a number from 1 to 1000")),
            },
            _ => return Err(format!("unknown --set name {k} (stereo, max)")),
        };
    }
    o.raw("}");
    Ok(o.0)
}

pub fn run(args: Vec<String>) -> Outcome {
    let (mut pos, mut out, mut sets, mut sub, mut db) = (Vec::new(), None, Vec::new(), None, None);
    let mut it = args.into_iter().peekable();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Outcome::ok(format!("{HELP}\n").into_bytes()),
            // the word after --sub is the query, wherever the targets stand
            "--sub" => sub = Some(it.next_if(|q| !q.starts_with("--"))),
            "--db" => match it.next() {
                Some(p) => db = Some(p),
                None => return Outcome::fail("--db needs a path (or - for the standard input)"),
            },
            "--out" => match it.next() {
                Some(p) => out = Some(PathBuf::from(p)),
                None => return Outcome::fail("--out needs a path"),
            },
            "--set" => match it.next().as_deref().and_then(|kv| kv.split_once('=')) {
                Some((k, v)) => sets.push((k.to_string(), v.to_string())),
                None => return Outcome::fail("--set needs NAME=VALUE"),
            },
            o if o.starts_with("--") => return Outcome::fail(&format!("unknown option {o}")),
            _ => pos.push(a),
        }
    }
    let Some(query) = sub else {
        return Outcome::fail("mol search needs --sub (the substructure search)");
    };
    let Some(query) = query else {
        return Outcome::fail("mol search --sub needs a query");
    };
    let targets = pos;
    if db.is_some() && !targets.is_empty() {
        return Outcome::fail("mol search --sub: give targets or --db, not both");
    }
    if db.is_none() && targets.is_empty() {
        return Outcome::fail("mol search --sub needs at least one target or --db LIST");
    }
    let req = match request(&query, &targets, db.as_deref(), &sets) {
        Ok(r) => r,
        Err(e) => return Outcome::fail(&e),
    };
    match mzlab_feat::chem::substructure::search_json(&req) {
        Ok(j) => crate::emit(format!("{j}\n"), &out),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "mol_search_tests.rs"]
mod tests;
