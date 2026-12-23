//! What a page must bring to `revise_packed`: the searches of a saved run and, for one that reads its spectra from the indexes, what makes them again.

use mzlab_core::budget::sha256_hex;
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::value_text;
use mzlab_core::json::{parse, Value};

use super::{object, searches, text, word, Search};

impl Search<'_> {
    /// The member of a package with the attribution of the table the search read.
    pub fn attribution(&self, prov: &Value) -> Option<String> {
        let table = self.used(prov, "table").first().map(|e| word(e.1, "label"));
        table.map(|t| format!("attrib/{}.json", t.trim_end_matches(".mzfeat")))
    }
}

/// The name of the raw file an index was made from: `STEP.index[NAME]`.
pub fn raw_name(index: &str) -> &str {
    let name = index.split_once('[').map_or("", |x| x.1);
    name.trim_end_matches(']')
}

/// `{"searches": [{"instance", "attrib", "rows"}]}` of the packed run (`prov.json`, `run/*`). `rows` is null for a search on a spectra file; else it names
/// the table and the samples among `run/*` (null when they are not there), the parameters, and each index in its order by the raw file and its SHA-256.
pub fn needs_packed(body: &[u8]) -> Result<String> {
    let bad = || Error::new("err.flow.json");
    let all = mzlab_core::zip::unpack(body).map_err(|_| bad())?;
    let prov = all.iter().find(|f| f.0 == "prov.json").ok_or_else(bad)?;
    let prov = parse(prov.1)?;
    let null = |v: Option<String>| v.map_or(Value::Null, Value::Str);
    let held = |s: &Search, ty: &str| {
        let used = s.used(&prov, ty);
        let sha = word(used.first()?.1, "sha256");
        let mut run = all
            .iter()
            .filter_map(|f| Some((f.0.strip_prefix("run/")?, f.1)));
        run.find(|f| sha256_hex(f.1) == sha)
            .map(|f| f.0.to_string())
    };
    let rows = |s: &Search| {
        let index = |(key, e): (&str, &Value)| {
            object(vec![
                ("name", text(raw_name(key))),
                ("sha256", text(word(e, "sha256"))),
            ])
        };
        let table = s.used(&prov, "table");
        let table = table.first().map_or("", |e| word(e.1, "sha256"));
        let params = s.activity.get("params").cloned();
        object(vec![
            ("table", null(held(s, "table"))),
            ("table_sha256", text(table)),
            ("samples", null(held(s, "samples"))),
            ("params", params.unwrap_or(Value::Obj(Vec::new()))),
            (
                "indexes",
                Value::Arr(s.used(&prov, "mzidx").into_iter().map(index).collect()),
            ),
        ])
    };
    let one = |s: Search| {
        object(vec![
            ("instance", text(s.instance)),
            ("attrib", null(s.attribution(&prov))),
            ("rows", if s.from_rows() { rows(&s) } else { Value::Null }),
        ])
    };
    let list = searches(&prov).into_iter().map(one).collect();
    Ok(value_text(&object(vec![("searches", Value::Arr(list))])))
}
