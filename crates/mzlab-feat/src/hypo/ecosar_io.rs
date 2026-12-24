//! ECOSAR by file exchange: mzLab writes the accepted structures as an `ID,SMILES` list and reads the result file back as per-structure predictions (`ecosar/1`),
//! optionally joined to a table as columns marked `_pred` with a provenance. Nothing of ECOSAR is bundled or run and no network is used. The result reader matches
//! columns by header name (case and punctuation ignored), keeps every endpoint row it reads and logs each row it leaves out, so a changed column order costs nothing.
//! The column layout of a real ECOSAR export is not checked against a run (no licence taken); the synthetic file is `tests/dati/ecosar_output.csv`.

use super::biot::{col, key, records};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out, Value};

pub const INPUT_FORMAT: &str = "ecosar-input/1";
pub const FORMAT: &str = "ecosar/1";
/// The columns added to a joined table.
pub const COLUMNS: [&str; 3] = [
    "ecosar_acute_mg_l_pred",
    "ecosar_chronic_mg_l_pred",
    "ecosar_provenance",
];
pub(super) const ID_NAMES: &[&str] = &[
    "id",
    "name",
    "featureid",
    "feature",
    "compoundid",
    "compound",
    "tpid",
    "candidate",
    "casnumber",
    "cas",
];
const SMILES: &[&str] = &["smiles", "canonicalsmiles", "structure"];

fn quote(s: &str) -> String {
    let s = &*mzlab_core::csv_safe::safe_cell(s);
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\"").replace(['\n', '\r'], " "))
    } else {
        s.to_string()
    }
}

pub(super) fn skipped_json(o: &mut Out, skipped: &[(usize, String)]) {
    o.raw("\"skipped\":[");
    for (i, (line, why)) in skipped.iter().enumerate() {
        if i > 0 {
            o.raw(",");
        }
        o.raw("{\"line\":")
            .int(*line as i64)
            .raw(",\"reason\":")
            .str(why)
            .raw("}");
    }
    o.raw("]");
}

/// The structures of a table, the rows left out and how many rows were read (`structures_of`).
pub(super) type Structures = (Vec<(String, String)>, Vec<(usize, String)>, usize);

/// The structures of a table with a SMILES column (and an optional ID column), in order, and the rows left out with their line and reason (`no_smiles`,
/// `bad_smiles` = a comma, quote or line break in the SMILES, `duplicate_id`); a row with no ID is `s<line>`. `errs` are the caller's keys for an empty table, a
/// table with no SMILES column and a table with no usable row. The ECOSAR list and the baseline estimate read a table the same way.
pub(super) fn structures_of(table: &str, errs: [&'static str; 3]) -> Result<Structures> {
    let recs = records(table);
    let Some((_, head)) = recs.first() else {
        return Err(Error::new(errs[0]));
    };
    let Some(sc) = col(head, SMILES) else {
        return Err(Error::new(errs[1]));
    };
    let ic = col(head, ID_NAMES);
    let (mut kept, mut skipped) = (Vec::new(), Vec::new());
    for (line, f) in &recs[1..] {
        let smiles = f.get(sc).map_or("", |s| s.trim());
        let id = ic
            .and_then(|c| f.get(c))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("s{line}"));
        let why = if smiles.is_empty() {
            "no_smiles"
        } else if smiles.contains(['"', '\n', '\r', ',']) {
            "bad_smiles"
        } else if kept.iter().any(|(k, _): &(String, String)| *k == id) {
            "duplicate_id"
        } else {
            ""
        };
        if why.is_empty() {
            kept.push((id, smiles.to_string()));
        } else {
            skipped.push((*line, why.to_string()));
        }
    }
    if kept.is_empty() {
        return Err(Error::new(errs[2]));
    }
    Ok((kept, skipped, recs.len() - 1))
}

/// The input list for a table with a SMILES column (and an optional ID column): `ID,SMILES`, one line per structure. A row with no SMILES, a SMILES that a CSV
/// cannot carry (comma, quote, line break) or an ID already used is left out with its line and reason; a row with no ID is `s<line>`.
pub fn export_json(table: &str) -> Result<String> {
    let (kept, skipped, rows) = structures_of(
        table,
        [
            "error.ecosar.empty",
            "error.ecosar.columns",
            "error.ecosar.none",
        ],
    )?;
    let list: String = kept
        .iter()
        .map(|(id, smiles)| format!("{},{smiles}\n", quote(id)))
        .collect();
    let mut o = Out::default();
    o.raw("{\"format\":")
        .str(INPUT_FORMAT)
        .raw(",\"rows\":")
        .int(rows as i64)
        .raw(",\"kept\":")
        .int(kept.len() as i64)
        .raw(",");
    skipped_json(&mut o, &skipped);
    o.raw(",\"input\":")
        .str(&format!("ID,SMILES\n{list}"))
        .raw("}");
    Ok(o.0)
}

/// One endpoint row of a result file.
pub(super) struct Endpoint {
    pub line: usize,
    pub organism: String,
    pub duration: String,
    pub endpoint: String,
    pub class: String,
    pub mg_l: f64,
}

/// Every structure of a result file, in order of first appearance.
pub(super) struct Parsed {
    pub rows: usize,
    pub skipped: Vec<(usize, String)>,
    pub structures: Vec<(String, Vec<Endpoint>)>,
}

/// Reads a result file. A row needs an ID (or SMILES) and an organism, an endpoint and a numeric concentration (`NES` and the like are left out as `no_value`).
pub(super) fn read_csv(text: &str) -> Result<Parsed> {
    let recs = records(text);
    let Some((_, head)) = recs.first() else {
        return Err(Error::new("error.ecosar.empty"));
    };
    let id = col(head, ID_NAMES).or_else(|| col(head, SMILES));
    let (org, end) = (col(head, &["organism"]), col(head, &["endpoint"]));
    let val = col(
        head,
        &["concentrationmgl", "concentration", "valuemgl", "value"],
    );
    let (Some(id), Some(org), Some(end), Some(val)) = (id, org, end, val) else {
        return Err(Error::new("error.ecosar.columns"));
    };
    let dur = col(head, &["duration"]);
    let cls = col(head, &["ecosarclass", "class", "qsarclass"]);
    let mut p = Parsed {
        rows: recs.len() - 1,
        skipped: Vec::new(),
        structures: Vec::new(),
    };
    for (line, f) in &recs[1..] {
        let cell = |c: usize| f.get(c).map_or("", |s| s.trim()).to_string();
        let name = cell(id);
        if name.is_empty() {
            p.skipped.push((*line, "no_id".into()));
            continue;
        }
        let Some(mg_l) = cell(val).parse::<f64>().ok().filter(|v| v.is_finite()) else {
            p.skipped.push((*line, "no_value".into()));
            continue;
        };
        let e = Endpoint {
            line: *line,
            organism: cell(org),
            duration: dur.map_or_else(String::new, cell),
            endpoint: cell(end),
            class: cls.map_or_else(String::new, cell),
            mg_l,
        };
        match p.structures.iter_mut().find(|(n, _)| *n == name) {
            Some((_, v)) => v.push(e),
            None => p.structures.push((name, vec![e])),
        }
    }
    Ok(p)
}

/// `Some(true)` acute (fish or daphnid LC50, green algae EC50), `Some(false)` chronic (ChV of the three), `None` an organism or endpoint the columns do not take.
pub(super) fn kind(e: &Endpoint) -> Option<bool> {
    let (o, n) = (key(&e.organism), key(&e.endpoint));
    let taxon = ["fish", "daphnid", "algae"].iter().any(|t| o.contains(t));
    match n.as_str() {
        "lc50" | "ec50" if taxon => Some(true),
        "chv" if taxon => Some(false),
        _ => None,
    }
}

/// The request of the routes: `{"structures": TABLE}` gives `ecosar-input/1`, `{"read": CSV[, "table": TABLE, "id": COLUMN]}` gives `ecosar/1`.
pub fn ecosar_text(request: &str) -> Result<String> {
    let v = parse(request.as_bytes())?;
    if let Some(csv) = v.get("read").and_then(Value::str) {
        let table = v.get("table").and_then(Value::str);
        let id = v.get("id").and_then(Value::str);
        return super::ecosar_read::read_json(csv, table, id);
    }
    export_json(v.get("structures").and_then(Value::str).unwrap_or(""))
}

pub(super) fn csv_line(fields: &[String]) -> String {
    fields
        .iter()
        .map(|s| quote(s))
        .collect::<Vec<_>>()
        .join(",")
        + "\n"
}
