//! Several result tables of one study, joined by the sample IDs the user wrote (`study/1`): an audit of the join (what is missing, what conflicts, batch
//! against group).
//! Nothing is matched by guess. Same bytes in the site, the app and `mzlab-cli study`. Docs: docs/agenti/study.md.

mod join;
mod read;
mod text;

pub use join::{join, Joined};
pub use read::{read_sheet, read_table, Sheet, Table};

use mzlab_core::error::{Error, Result};

pub const SCHEMA: &str = "study/1";
/// The member of the route's body that is the sample sheet.
pub const SHEET: &str = "study/samples.csv";

/// A wrong input, told with what is wrong.
pub(crate) fn bad(key: &'static str, detail: impl Into<String>) -> Error {
    Error::new(key).with("detail", detail.into())
}

/// The tables and the sheet of one study, read and joined.
pub fn open(files: &[(&str, &[u8])], sheet: &[u8]) -> Result<Joined> {
    let sheet = read_sheet(sheet)?;
    let tables = files
        .iter()
        .map(|(name, bytes)| read_table(name, bytes, &sheet))
        .collect::<Result<Vec<_>>>()?;
    join(tables, &sheet)
}

/// The route of the site and the app: `op` is what follows `study.`: `sheet` (a sheet to fill in), `join` (JSON) or `join.csv`.
pub fn route_packed(op: &str, body: &[u8]) -> Result<Vec<u8>> {
    let files = mzlab_core::zip::unpack(body).map_err(|e| bad("err.study.input", &e))?;
    let files: Vec<(&str, &[u8])> = files.iter().map(|f| (f.0, f.1)).collect();
    route(op, &files)
}

/// The app's `flow/import`: `study.*` operations are this module, the rest is `import::flow::route`.
pub fn or_import(op: &str, pol: &str, body: &[u8]) -> Result<Vec<u8>> {
    match op.strip_prefix("study.") {
        Some(op) => route_packed(op, body),
        None => crate::import::flow::route(op, pol, body),
    }
}

pub fn route(op: &str, files: &[(&str, &[u8])]) -> Result<Vec<u8>> {
    if op == "sheet" {
        return text::template(files).map(String::into_bytes);
    }
    let at = files.iter().position(|f| f.0 == SHEET);
    let at = at.ok_or_else(|| bad("err.study.sheet", "no sample sheet"))?;
    let tables: Vec<(&str, &[u8])> = files
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != at)
        .map(|(_, f)| *f)
        .collect();
    let joined = open(&tables, files[at].1)?;
    let out = match op {
        "join" => joined.json(),
        "join.csv" => joined.csv(),
        _ => {
            return Err(bad(
                "err.study.input",
                "the operation is sheet, join or join.csv",
            ))
        }
    };
    Ok(out.into_bytes())
}
