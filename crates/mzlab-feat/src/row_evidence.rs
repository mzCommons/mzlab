//! `row-evidence/1` (`docs/schemi/row-evidence-1.json`): what mzLab already knows of a row, joined by the id of the row in one short record: the product table
//! (`tptab/1`), the library matches (`candidates/1`), the formula candidates (`formulas/1`), blanks, time course and in-source ions, each with a link to its
//! source. It computes no identity and no score: a source without the row is `null`, never zero. `shortlist` groups the rows left out, each with a reason.

mod read;
mod shortlist;

use std::collections::BTreeMap;

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, round, write_value, Out, Value};

use crate::tp::*;
use read::{Formula, Library};

pub const SCHEMA: &str = "row-evidence/1";
/// Longest name copied into a record, in characters: a record stays under 1.5 KB.
const NAME: usize = 120;
/// Largest difference of H between the ion of the parent and a neutral formula of the same molecule.
const ION_H: u64 = 1;

/// What the caller asks: the rows, the documents of the run to join and whether to propose a shortlist.
#[derive(Default)]
pub struct Asked {
    pub ids: Vec<u32>,
    pub shortlist: bool,
    /// Rows the user put back: the shortlist never leaves them out.
    pub keep: Vec<u32>,
    library: BTreeMap<u32, Library>,
    formulas: BTreeMap<u32, Formula>,
    libraries: Vec<String>,
    formula_files: Vec<String>,
}

fn ids(v: Option<&Value>) -> Result<Vec<u32>> {
    let bad = || Error::new("err.row_evidence.ids");
    let one = |x: &Value| {
        let n = x.f64().filter(|n| *n >= 0.0 && n.fract() == 0.0);
        n.filter(|n| *n <= f64::from(u32::MAX)).map(|n| n as u32)
    };
    let all = v.map_or(&[][..], Value::arr).iter();
    all.map(|x| one(x).ok_or_else(bad)).collect()
}

impl Asked {
    /// `{"ids":[..],"shortlist":bool,"keep":[..],"candidates":[{"name","doc"}],"formulas":[{"name","doc"}]}`; every key is optional and `doc` is the document itself.
    pub fn from_json(text: &str) -> Result<Asked> {
        let j = parse(text.as_bytes())?;
        let mut a = Asked {
            ids: ids(j.get("ids"))?,
            keep: ids(j.get("keep"))?,
            shortlist: j.get("shortlist").and_then(Value::bool).unwrap_or(false),
            ..Asked::default()
        };
        for (name, doc) in read::documents(&j, "candidates", "candidates/1")? {
            read::library(&mut a.library, &name, doc);
            a.libraries.push(name);
        }
        for (name, doc) in read::documents(&j, "formulas", "formulas/1")? {
            read::formulas(&mut a.formulas, &name, doc);
            a.formula_files.push(name);
        }
        Ok(a)
    }

    /// The rows to read (positions in the table): the ones asked for; for a shortlist without ids the products, the formed rows, the parent, every row a rule,
    /// a match or a fragment ties to it, and every row with a library match.
    pub fn rows(&self, t: &crate::table::Aligned) -> Result<Vec<usize>> {
        // Avoid a temporary sorted copy of the row index in the table WASM.
        let mut of = BTreeMap::new();
        for r in 0..t.len() {
            of.insert(t.id(r), r);
        }
        for id in self.ids.iter().chain(&self.keep) {
            if !of.contains_key(id) {
                return Err(Error::new("err.row_evidence.row").with("row", id.to_string()));
            }
        }
        if !self.ids.is_empty() {
            return Ok(self.ids.iter().map(|id| of[id]).collect());
        }
        if !self.shortlist {
            return Err(Error::new("err.row_evidence.ids"));
        }
        let block = !t.tp.is_empty() && t.tp.len() == t.len();
        let tied = |r: usize| match t.tp.status[r] {
            ST_CONTROL | ST_ISF => t.tp.kinship[r] > KIN_NONE || t.tp.via[r] != 0,
            s => matches!(s, ST_TP | ST_UNEXPLAINED | ST_PARENT),
        };
        let wanted = |&r: &usize| {
            let id = t.id(r);
            block && tied(r) || self.library.contains_key(&id) || self.keep.contains(&id)
        };
        Ok((0..t.len()).filter(wanted).collect())
    }
}

/// What the table says beside `tptab/1`.
pub struct Table<'a> {
    /// The parsed `tptab/1` of the rows.
    pub products: &'a Value,
    /// The formula of the ion of the parent, when the rows were interpreted.
    pub parent_ion: Option<String>,
    /// Two rows are the same ion within this many Da.
    pub mz_tol_da: f64,
}

/// One row with its evidence.
struct Row<'a> {
    id: u32,
    tab: &'a Value,
    library: Option<&'a Library>,
    formula: Option<&'a Formula>,
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap_or("")
}

fn num(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::f64).filter(|x| x.is_finite())
}

fn code(v: &Value, k: &str) -> Option<u8> {
    num(v, k).map(|x| x as u8)
}

fn short(s: &str) -> String {
    match s.char_indices().nth(NAME) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_string(),
    }
}

/// `text` as a string, null when empty.
fn word(o: &mut Out, text: &str) {
    if text.is_empty() {
        o.raw("null");
    } else {
        o.str(&short(text));
    }
}

impl Row<'_> {
    fn status(&self) -> Option<u8> {
        code(self.tab, "status")
    }

    /// The change of `interp/1`, null apart.
    fn change(&self) -> Option<&Value> {
        self.tab.get("change").filter(|c| c.get("delta").is_some())
    }

    /// Whether the product table takes the row for a product or the parent.
    fn product(&self) -> bool {
        matches!(self.status(), Some(ST_TP | ST_PARENT))
    }

    /// Whether the product table and the library name the same formula, `parent` being the ion of the parent.
    fn agreement(&self, parent: Option<&str>) -> Option<&'static str> {
        let hit = match (self.product(), self.library) {
            (true, Some(l)) => l,
            (true, None) => return Some("product_only"),
            (false, Some(_)) => return Some("library_only"),
            (false, None) => return None,
        };
        let open = Some("not_comparable");
        if hit.analogue {
            return open;
        }
        let Some(b) = read::counts(&hit.formula) else {
            return open;
        };
        if let Some(c) = self.change() {
            return match read::counts(text(c, "neutral_formula")) {
                Some(a) if a == b => Some("agree"),
                Some(_) => Some("disagree"),
                None => open,
            };
        }
        let ion = parent.filter(|_| self.status() == Some(ST_PARENT));
        match ion.and_then(read::counts) {
            Some(a) if read::same_molecule(&a, &b, ION_H) => Some("agree"),
            _ => open,
        }
    }

    fn write(&self, o: &mut Out, parent: Option<&str>) {
        let link = format!("tptab/1#id={}", self.id);
        o.raw("{\"id\":").int(i64::from(self.id));
        o.raw(",\"mz\":")
            .opt(num(self.tab, "mz").map(|x| round(x, 4)));
        o.raw(",\"rt\":").opt(num(self.tab, "rt"));
        o.raw(",\"agreement\":");
        word(o, self.agreement(parent).unwrap_or(""));
        o.raw(",\"product\":");
        self.product_json(o, &link);
        o.raw(",\"library\":");
        match self.library {
            Some(l) => l.write(o),
            None => _ = o.raw("null"),
        }
        o.raw(",\"formula\":");
        match self.formula {
            Some(f) => f.write(o),
            None => _ = o.raw("null"),
        }
        self.controls_json(o, &link);
        let area = num(self.tab, "max_area").filter(|a| *a > 0.0);
        o.raw(",\"time\":{\"files_with_peak\":")
            .opt(num(self.tab, "n_det"));
        o.raw(",\"max_area\":").opt(area);
        o.raw(",\"max_at_min\":").opt(num(self.tab, "tmax"));
        o.raw(",\"link\":").str(&link).raw("},\"in_source\":");
        o.raw(match self.status() {
            Some(ST_ISF) => "true",
            Some(_) => "false",
            None => "null",
        });
        o.raw("}");
    }

    fn product_json(&self, o: &mut Out, link: &str) {
        let (Some(status), Some(kin)) = (self.status(), code(self.tab, "kinship")) else {
            o.raw("null");
            return;
        };
        o.raw("{\"status\":").str(status_word(status));
        let kinship = ["none", "doubtful", "possible", "probable", "certain"];
        o.raw(",\"kinship\":")
            .str(kinship.get(kin as usize).unwrap_or(&"none"));
        let via = code(self.tab, "via").unwrap_or(0);
        let by = [
            (VIA_RULE, "rule"),
            (VIA_CLEAVAGE, "cleavage"),
            (VIA_IMPORTED, "imported"),
            (VIA_MS2, "ms2"),
            (VIA_NETWORK, "network"),
            (VIA_FORMULA, "formula"),
            (VIA_FAMILY, "family"),
        ];
        o.raw(",\"by\":[");
        for (i, (_, w)) in by.iter().filter(|(b, _)| via & b != 0).enumerate() {
            o.raw(if i > 0 { "," } else { "" }).str(w);
        }
        o.raw("],\"change\":");
        match self.change() {
            None => _ = o.raw("null"),
            Some(c) => {
                o.raw("{");
                let keys = ["delta", "neutral_formula", "ppm", "source", "from"];
                let held = keys.iter().filter_map(|k| Some((*k, c.get(k)?)));
                for (i, (k, v)) in held.enumerate() {
                    o.raw(if i > 0 { "," } else { "" }).str(k).raw(":");
                    write_value(o, v);
                }
                o.raw("}");
            }
        }
        o.raw(",\"link\":").str(link).raw("}");
    }

    fn controls_json(&self, o: &mut Out, link: &str) {
        o.raw(",\"controls\":{");
        for (key, ratio) in [("in_t0", "t0_ratio"), ("in_blank", "blank_ratio")] {
            o.str(key).raw(":");
            write_value(o, self.tab.get(key).unwrap_or(&Value::Null));
            o.raw(",").str(ratio).raw(":").opt(num(self.tab, ratio));
            o.raw(",");
        }
        o.raw("\"link\":").str(link).raw("}");
    }
}

fn names(o: &mut Out, key: &str, list: &[String]) {
    o.raw(",").str(key).raw(":[");
    for (i, n) in list.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(n);
    }
    o.raw("]");
}

/// The answer: `sources`, then `rows` (the records of the ids asked for) or, for a shortlist, `shortlist`.
pub fn to_json(t: &Table, a: &Asked) -> Result<String> {
    let list = t.products.get("rows").map_or(&[][..], Value::arr);
    let rows: Vec<Row> = list
        .iter()
        .filter_map(|tab| {
            let id = num(tab, "id")? as u32;
            Some(Row {
                id,
                tab,
                library: a.library.get(&id),
                formula: a.formulas.get(&id),
            })
        })
        .collect();
    let parent = t.parent_ion.as_deref();
    let mut o = Out::default();
    let block = rows.iter().any(|r| r.status().is_some());
    o.raw("{\"schema\":").str(SCHEMA);
    o.raw(",\"sources\":{\"products\":")
        .raw(if block { "true" } else { "false" });
    names(&mut o, "candidates", &a.libraries);
    names(&mut o, "formulas", &a.formula_files);
    o.raw("}");
    if a.shortlist {
        shortlist::write(&mut o, &rows, t, &a.keep);
    } else {
        o.raw(",\"rows\":[");
        for (i, r) in rows.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" });
            r.write(&mut o, parent);
        }
        o.raw("]");
    }
    o.raw("}");
    Ok(o.0)
}

#[cfg(test)]
#[path = "row_evidence_tests.rs"]
mod tests;
