//! The changed sites of a run beside the reactivity of its parent (`fukui-sites/1`): every class of sites that `tp.position` left for a row
//! (`sites/1`), with the condensed Fukui f(-) of its atoms from the `reatt/1` of the same parent (`structure.reactivity`) and its rank among the
//! classes of that row. Evidence for the chemist: a prediction in its own `_pred` columns, never a level, never a filter and never an order of the rows.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, round, Out, Value};

use crate::chem::positions::{reatt_values, HALOGEN_CAVEAT, TIE};
use crate::sortc::SortC;

pub const SCHEMA: &str = "fukui-sites/1";
/// The quantity of every `_pred` column: the condensed f(-) of Yang and Mortier.
pub const QUANTITY: &str = "f_minus";
/// Header of the table form, in the order the rows are written.
pub const COLUMNS: [&str; 10] = [
    "row_id",
    "transform",
    "confidence",
    "class_kind",
    "status",
    "atoms",
    "f_minus_mean_pred",
    "rank_pred",
    "ranks",
    "caveat",
];

/// One class of sites of a row with the reactivity of its atoms.
#[derive(Debug, Clone, PartialEq)]
pub struct ClassRow {
    pub kind: String,
    pub status: String,
    pub atoms: Vec<usize>,
    pub values: Vec<f64>,
    pub mean: f64,
    pub rank: u32,
    pub ranks: u32,
    pub caveat: Option<&'static str>,
}

/// One row of the run: its change, what `tp.position` declared and its classes.
#[derive(Debug, Clone, PartialEq)]
pub struct SiteRow {
    pub id: i64,
    pub transform: String,
    pub confidence: String,
    pub classes: Vec<ClassRow>,
}

fn bad(reason: &'static str) -> Error {
    Error::new("error.fukuisites.sites").with("reason", reason)
}

/// The caveat of a change: an electrophilic attack has none, a halogenation carries one, any other change has no prediction at all.
fn caveat_of(kind: &str) -> Option<Option<&'static str>> {
    match kind {
        "aromatic_oh" | "aliphatic_oh" | "n_oxide" | "s_oxide" => Some(None),
        "aromatic_cl" | "aromatic_br" => Some(Some(HALOGEN_CAVEAT)),
        _ => None,
    }
}

/// Dense ranks of the means (highest first): a mean within `TIE` of the first of the group takes its rank.
fn ranks_of(means: &[f64]) -> (Vec<u32>, u32) {
    let mut order: Vec<(usize, f64)> = means.iter().copied().enumerate().collect();
    order.sortc_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut rank = vec![0u32; means.len()];
    let (mut r, mut lead) = (0u32, f64::INFINITY);
    for (i, m) in order {
        if lead - m >= TIE {
            r += 1;
            lead = m;
        }
        rank[i] = r;
    }
    (rank, r)
}

fn text(v: Option<&Value>, reason: &'static str) -> Result<String> {
    v.and_then(Value::str)
        .map(str::to_string)
        .ok_or_else(|| bad(reason))
}

/// The classes of one row with a value for every atom; `None` when the change has no prediction or no class has an atom.
fn classes_of(site: &Value, f: &dyn Fn(usize) -> Option<f64>) -> Result<Option<Vec<ClassRow>>> {
    let mut kinds: Vec<(String, String, Vec<usize>, Vec<f64>)> = Vec::new();
    for c in site.get("classes").map(Value::arr).unwrap_or(&[]) {
        let kind = text(c.get("kind"), "kind")?;
        if caveat_of(&kind).is_none() {
            return Ok(None);
        }
        let status = text(c.get("status"), "status")?;
        let atoms: Vec<usize> = c
            .get("atoms")
            .map(Value::arr)
            .unwrap_or(&[])
            .iter()
            .filter_map(Value::f64)
            .map(|x| x as usize)
            .collect();
        if atoms.is_empty() {
            continue;
        }
        let mut values = Vec::with_capacity(atoms.len());
        for a in &atoms {
            values.push(f(*a).ok_or_else(|| bad("atom"))?);
        }
        kinds.push((kind, status, atoms, values));
    }
    if kinds.is_empty() {
        return Ok(None);
    }
    let means: Vec<f64> = kinds
        .iter()
        .map(|(_, _, _, v)| v.iter().sum::<f64>() / v.len() as f64)
        .collect();
    let (rank, ranks) = ranks_of(&means);
    Ok(Some(
        kinds
            .into_iter()
            .enumerate()
            .map(|(i, (kind, status, atoms, values))| ClassRow {
                caveat: caveat_of(&kind).flatten(),
                kind,
                status,
                atoms,
                values,
                mean: round(means[i], 4),
                rank: rank[i],
                ranks,
            })
            .collect(),
    ))
}

/// The rows of a `sites/1` joined with the f(-) of a `reatt/1` of the same parent. A row without a site, or whose change is not an electrophilic
/// attack, is left out: the table says what the reactivity can be compared with, not what the run found.
pub fn join(sites: &str, reatt: &str) -> Result<(String, String, Vec<SiteRow>)> {
    let doc = json::parse(sites.as_bytes()).map_err(|_| bad("json"))?;
    if doc.get("schema").and_then(Value::str) != Some("sites/1") {
        return Err(bad("format"));
    }
    let parent = text(doc.get("parent"), "parent")?;
    let (f, method) = reatt_values(reatt, None)?;
    let at = |i: usize| f.get(i).copied().filter(|x| x.is_finite());
    let mut out = Vec::new();
    for r in doc.get("rows").map(Value::arr).unwrap_or(&[]) {
        let Some(site) = r.get("site").filter(|v| !matches!(v, Value::Null)) else {
            continue;
        };
        let id = r.get("id").and_then(Value::f64).ok_or_else(|| bad("id"))? as i64;
        let Some(classes) = classes_of(site, &at)? else {
            continue;
        };
        out.push(SiteRow {
            id,
            transform: text(site.get("transform"), "transform")?,
            confidence: text(site.get("confidence"), "confidence")?,
            classes,
        });
    }
    Ok((parent, method, out))
}

fn write_class(o: &mut Out, c: &ClassRow) {
    o.raw("{\"kind\":")
        .str(&c.kind)
        .raw(",\"status\":")
        .str(&c.status)
        .raw(",\"atoms\":[");
    for (i, a) in c.atoms.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"atom\":")
            .int(*a as i64)
            .raw(",\"f_minus_pred\":")
            .num(round(c.values[i], 4))
            .raw("}");
    }
    o.raw("],\"f_minus_mean_pred\":")
        .num(c.mean)
        .raw(",\"rank_pred\":")
        .int(i64::from(c.rank))
        .raw(",\"ranks\":")
        .int(i64::from(c.ranks));
    match c.caveat {
        Some(t) => o.raw(",\"caveat\":").str(t),
        None => o.raw(",\"caveat\":null"),
    };
    o.raw("}");
}

/// `fukui-sites/1` of a `sites/1` and the `reatt/1` of its parent.
pub fn fukui_sites_json(sites: &str, reatt: &str) -> Result<String> {
    let (parent, method, rows) = join(sites, reatt)?;
    let mut o = Out::default();
    o.raw("{\"schema\":\"")
        .raw(SCHEMA)
        .raw("\",\"parent\":")
        .str(&parent)
        .raw(",\"quantity\":\"")
        .raw(QUANTITY)
        .raw("\",\"method\":")
        .str(&method)
        .raw(",\"kind\":\"prediction\",\"rows\":[");
    for (i, r) in rows.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"id\":")
            .int(r.id)
            .raw(",\"transform\":")
            .str(&r.transform)
            .raw(",\"confidence\":")
            .str(&r.confidence)
            .raw(",\"classes\":[");
        for (j, c) in r.classes.iter().enumerate() {
            o.raw(if j > 0 { "," } else { "" });
            write_class(&mut o, c);
        }
        o.raw("]}");
    }
    o.raw("]}");
    Ok(o.0)
}

/// One text cell: the spreadsheet-formula guard first (a change is written `+O`, which Excel would run), then the CSV quoting.
fn cell(o: &mut Out, s: &str) {
    let s = &*mzlab_core::csv_safe::safe_cell(s);
    if s.contains([',', '"', '\n']) {
        o.raw("\"").raw(&s.replace('"', "\"\"")).raw("\"");
    } else {
        o.raw(s);
    }
}

/// The same join as one table: one line per class of a row, the columns of `COLUMNS`.
pub fn fukui_sites_csv(sites: &str, reatt: &str) -> Result<String> {
    let (_, method, rows) = join(sites, reatt)?;
    let mut o = Out::default();
    o.raw(&COLUMNS.join(",")).raw(",method\n");
    for r in &rows {
        for c in &r.classes {
            let atoms: Vec<String> = c.atoms.iter().map(usize::to_string).collect();
            o.raw(&r.id.to_string()).raw(",");
            cell(&mut o, &r.transform);
            o.raw(",");
            cell(&mut o, &r.confidence);
            o.raw(",");
            cell(&mut o, &c.kind);
            o.raw(",");
            cell(&mut o, &c.status);
            o.raw(",");
            cell(&mut o, &atoms.join(" "));
            o.raw(",");
            o.num(c.mean)
                .raw(",")
                .raw(&c.rank.to_string())
                .raw(",")
                .raw(&c.ranks.to_string())
                .raw(",");
            cell(&mut o, c.caveat.unwrap_or(""));
            o.raw(",");
            cell(&mut o, &method);
            o.raw("\n");
        }
    }
    Ok(o.0)
}

#[cfg(test)]
#[path = "fukui_sites_tests.rs"]
mod tests;
