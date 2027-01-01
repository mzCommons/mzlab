//! Two optional records of a file beside its values: the fields stated missing, with the word that said so (`NA`, `n.d.`), and where a value was
//! taken from. A missing field has no value, so every computation skips it; both maps are sorted by field and written only when they hold something.

use super::json::bad;
use super::Sample;
use crate::error::Result;
use crate::json::{parse, Out, Value};

/// The words that state a missing value in a number, date, time or concentration cell. In a text column they are text (`NA` can be sodium).
const MISSING_WORDS: [&str; 6] = ["na", "n/a", "n.a.", "n.d.", "nd", "missing"];

pub(super) fn is_missing(v: &str) -> bool {
    let v = v.trim();
    MISSING_WORDS.iter().any(|w| v.eq_ignore_ascii_case(w))
}

/// Field name -> text, sorted by field.
pub type Marks = Vec<(String, String)>;

pub(super) fn of<'a>(m: &'a Marks, field: &str) -> Option<&'a str> {
    let at = m.iter().find(|(k, _)| k == field);
    at.map(|(_, v)| v.as_str())
}

pub(super) fn set(m: &mut Marks, field: &str, value: &str) {
    match m.binary_search_by(|(k, _)| k.as_str().cmp(field)) {
        Ok(i) => m[i].1 = value.to_string(),
        Err(i) => m.insert(i, (field.to_string(), value.to_string())),
    }
}

pub(super) fn remove(m: &mut Marks, field: &str) {
    m.retain(|(k, _)| k != field);
}

impl Sample {
    /// States that `field` is missing, in the words of the table: the value it had goes.
    pub fn mark_missing(&mut self, field: &str, word: &str) {
        match field {
            "time" => {
                let unit = self.time_unit.clone();
                self.set_time(None, &unit);
                self.time_confirmed = false;
            }
            "concentration" => self.conc = None,
            name => self.extra.retain(|(k, _)| k != name),
        }
        set(&mut self.missing, field, word);
    }
}

pub(super) fn object(m: &Marks) -> String {
    let mut o = Out::default();
    o.raw("{");
    for (i, (k, v)) in m.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(k).raw(":").str(v);
    }
    o.raw("}");
    o.0
}

fn entries(v: &Value) -> Result<Marks> {
    let Value::Obj(o) = v else { return Err(bad()) };
    let mut m = Marks::new();
    for (k, x) in o {
        set(&mut m, k, x.str().ok_or_else(bad)?);
    }
    Ok(m)
}

/// The map under `key` of a document; an absent one is empty.
pub(super) fn read(v: &Value, key: &str) -> Result<Marks> {
    match v.get(key) {
        None => Ok(Marks::new()),
        Some(x) => entries(x),
    }
}

/// The map written in one cell of a table (the text of a JSON object).
pub(super) fn from_cell(cell: &str) -> Result<Marks> {
    entries(&parse(cell.as_bytes()).map_err(|_| bad())?)
}
