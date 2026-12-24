//! BioTransformer by file exchange: mzLab writes the SMILES of the parent and reads the output file as a list of imported compounds (`imported/1`) that
//! `tp.generate` merges with the rule hypotheses, each keeping where it came from. Nothing of BioTransformer is bundled, no rule file is taken, no network is used.
//! The CSV reader matches columns by header name (case and punctuation ignored) and logs every row it leaves out, so a changed column order costs nothing.

use super::Imported;
use mzlab_core::elements;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out, Value};

/// Format of the list that `read_list` gives back and `list_json` writes.
pub const FORMAT: &str = "imported/1";

/// What BioTransformer takes for one parent: its SMILES on one line. Its site has a box for one SMILES and its program the option `-ismi`; neither reads a CSV.
pub fn export_input(smiles: &str) -> Result<String> {
    let smiles = smiles.trim();
    if smiles.is_empty() || smiles.contains(|c: char| c.is_whitespace() || c == ',' || c == '"') {
        return Err(Error::new("error.biot.smiles"));
    }
    Ok(format!("{smiles}\n"))
}

/// A cell on one line: the tool writes the enzymes of a reaction one per line inside the quotes.
fn one_line(s: &str) -> String {
    let parts: Vec<&str> = s.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    parts.join(", ")
}

/// What a read of a BioTransformer output gave: the compounds, the rows left out with the reason, and the number of data rows.
#[derive(Debug, Default)]
pub struct Parsed {
    pub rows: usize,
    pub kept: Vec<Imported>,
    pub skipped: Vec<(usize, String)>,
}

/// The fields of one CSV text (comma, or tab when the header has tabs and no comma); quoted fields may hold the delimiter and doubled quotes.
pub(crate) fn records(text: &str) -> Vec<(usize, Vec<String>)> {
    let first = text.lines().next().unwrap_or("");
    let delim = if first.contains('\t') && !first.contains(',') {
        '\t'
    } else {
        ','
    };
    let (mut out, mut row, mut cur) = (Vec::new(), Vec::new(), String::new());
    let (mut quoted, mut line, mut start) = (false, 1usize, 1usize);
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == delim && !quoted => row.push(std::mem::take(&mut cur)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cur));
                if row.iter().any(|f| !f.trim().is_empty()) {
                    out.push((start, std::mem::take(&mut row)));
                }
                row.clear();
                line += 1;
                start = line;
            }
            c => {
                if c == '\n' {
                    line += 1;
                }
                cur.push(c);
            }
        }
    }
    row.push(cur);
    if row.iter().any(|f| !f.trim().is_empty()) {
        out.push((start, row));
    }
    out
}

pub(crate) fn key(h: &str) -> String {
    h.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// The column of the first header that matches one of the names.
pub(crate) fn col(head: &[String], names: &[&str]) -> Option<usize> {
    names
        .iter()
        .find_map(|n| head.iter().position(|h| key(h) == *n))
}

/// Reads a BioTransformer output CSV. A row needs a molecular formula or a mass; the row of the query molecule itself (no reaction, no precursor) is left out.
pub fn read_csv(text: &str) -> Result<Parsed> {
    let recs = records(text);
    let Some((_, head)) = recs.first() else {
        return Err(Error::new("error.biot.empty"));
    };
    let formula = col(head, &["molecularformula", "formula"]);
    let mass = col(
        head,
        &["majorisotopemass", "monoisotopicmass", "exactmass", "mass"],
    );
    if formula.is_none() && mass.is_none() {
        return Err(Error::new("error.biot.columns"));
    }
    let id = col(head, &["metaboliteid", "id", "name", "metabolite"]);
    let smiles = col(head, &["smiles"]);
    let precursor = col(head, &["precursorid", "precursor"]);
    let reaction = col(head, &["reaction", "reactiontype"]);
    let enzyme = col(head, &["enzymes", "enzyme"]);
    let biosystem = col(head, &["biosystem"]);
    let mut out = Parsed::default();
    for (line, f) in &recs[1..] {
        out.rows += 1;
        let get = |c: Option<usize>| c.and_then(|i| f.get(i)).map_or("", |s| s.trim());
        if get(reaction).is_empty()
            && get(precursor).is_empty()
            && (reaction.is_some() || precursor.is_some())
        {
            out.skipped.push((*line, "query".into()));
            continue;
        }
        let fm = match get(formula) {
            "" => String::new(),
            t => match elements::parse_formula(t) {
                Ok(p) => elements::fmt(&p),
                Err(_) => {
                    out.skipped.push((*line, "formula".into()));
                    continue;
                }
            },
        };
        let m = get(mass)
            .parse::<f64>()
            .ok()
            .filter(|m| m.is_finite() && *m > 0.0);
        if fm.is_empty() && m.is_none() {
            out.skipped.push((*line, "no_formula_or_mass".into()));
            continue;
        }
        let name = [get(id), get(smiles)]
            .into_iter()
            .find(|s| !s.is_empty())
            .map_or_else(|| format!("row {line}"), one_line);
        let mut prov = vec!["BioTransformer".to_string()];
        for (k, v) in [
            ("reaction", get(reaction)),
            ("enzyme", get(enzyme)),
            ("biosystem", get(biosystem)),
            ("precursor", get(precursor)),
        ] {
            if !v.is_empty() {
                prov.push(format!("{k}={}", one_line(v)));
            }
        }
        out.kept.push(Imported {
            name,
            formula: fm,
            mass: m,
            provenance: prov.join("; "),
            smiles: one_line(get(smiles)),
        });
    }
    Ok(out)
}

/// `imported/1`: the compounds that stay and the rows that were left out, each with its line and reason.
pub fn list_json(p: &Parsed) -> String {
    let mut o = Out::default();
    o.raw("{\"format\":")
        .str(FORMAT)
        .raw(",\"source\":\"biotransformer\",\"rows\":")
        .int(p.rows as i64)
        .raw(",\"skipped\":[");
    for (i, (line, why)) in p.skipped.iter().enumerate() {
        if i > 0 {
            o.raw(",");
        }
        o.raw("{\"line\":")
            .int(*line as i64)
            .raw(",\"reason\":")
            .str(why)
            .raw("}");
    }
    o.raw("],\"compounds\":[");
    for (i, c) in p.kept.iter().enumerate() {
        if i > 0 {
            o.raw(",");
        }
        o.raw("{\"name\":")
            .str(&c.name)
            .raw(",\"formula\":")
            .str(&c.formula);
        o.raw(",\"mass\":")
            .opt(c.mass)
            .raw(",\"provenance\":")
            .str(&c.provenance);
        if !c.smiles.is_empty() {
            o.raw(",\"smiles\":").str(&c.smiles);
        }
        o.raw("}");
    }
    o.raw("]}");
    o.0
}

/// A list read back from `imported/1` text: its compounds and the rows its reader left out.
fn from_json(v: &Value) -> Result<Parsed> {
    if v.get("format").and_then(Value::str) != Some(FORMAT) {
        return Err(Error::new("error.biot.format"));
    }
    let s = |c: &Value, k: &str| c.get(k).and_then(Value::str).unwrap_or("").to_string();
    let kept: Vec<Imported> = v
        .get("compounds")
        .map_or(&[][..], Value::arr)
        .iter()
        .map(|c| Imported {
            name: s(c, "name"),
            formula: s(c, "formula"),
            mass: c.get("mass").and_then(Value::f64),
            provenance: s(c, "provenance"),
            smiles: s(c, "smiles"),
        })
        .collect();
    let skipped = v
        .get("skipped")
        .map_or(&[][..], Value::arr)
        .iter()
        .map(|r| {
            (
                r.get("line").and_then(Value::f64).unwrap_or(0.0) as usize,
                s(r, "reason"),
            )
        })
        .collect();
    let rows = v
        .get("rows")
        .and_then(Value::f64)
        .map_or(kept.len(), |n| n as usize);
    Ok(Parsed {
        rows,
        kept,
        skipped,
    })
}

/// The list a `tp.generate` input holds: `imported/1` text, or the BioTransformer CSV itself (read here, so a plan can point at the file the tool wrote).
pub fn read_list(bytes: &[u8]) -> Result<Parsed> {
    let text = String::from_utf8_lossy(bytes);
    if text.trim_start().starts_with('{') {
        return from_json(&parse(text.trim().as_bytes())?);
    }
    read_csv(&text)
}

/// What `tp.generate` writes in the registry for its imported lists, so that no row is left out unseen: per list the rows read and kept, and each left-out row.
pub fn log_json(lists: &[Parsed]) -> String {
    let mut o = Out::default();
    o.raw("{\"lists\":").int(lists.len() as i64);
    o.raw(",\"rows\":")
        .int(lists.iter().map(|l| l.rows as i64).sum());
    o.raw(",\"kept\":")
        .int(lists.iter().map(|l| l.kept.len() as i64).sum());
    o.raw(",\"skipped\":[");
    let rows = lists
        .iter()
        .enumerate()
        .flat_map(|(i, l)| l.skipped.iter().map(move |r| (i, r)));
    for (n, (list, (line, why))) in rows.enumerate() {
        if n > 0 {
            o.raw(",");
        }
        o.raw("{\"list\":")
            .int(list as i64)
            .raw(",\"line\":")
            .int(*line as i64);
        o.raw(",\"reason\":").str(why).raw("}");
    }
    o.raw("]}");
    o.0
}
