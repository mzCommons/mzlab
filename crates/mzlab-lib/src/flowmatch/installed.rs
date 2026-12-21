//! Which installed libraries a Flow match searches (FLOW-LIBSET, #6274): the `.mzlib` files of the user's library folder whose spectra have the polarity of the
//! run, in the order of their names, as one set (`flowmatch::match_text_set`). The list is plain data (name, version, SHA-256) so the plan and `prov/1` can state
//! exactly what was searched; the same function serves the site, the app and the CLI. Nothing is downloaded here: an empty list is the "no library" state.

use crate::libinfo::{LibInfo, Tech};
use crate::libset::MAX_LIBS;
use mzlab_core::json::Out;
use mzlab_picchi::sortc::SortC;

/// The ion mode of the run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Pos,
    Neg,
}

impl Mode {
    /// `pos` or `neg` (also `esi+`, `esi-`, `+`, `-`, any case).
    pub fn parse(s: &str) -> Option<Mode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "pos" | "positive" | "esi+" | "+" => Some(Mode::Pos),
            "neg" | "negative" | "esi-" | "esi−" | "-" | "−" => Some(Mode::Neg),
            _ => None,
        }
    }
}

/// One installed library as it is offered to the choice.
pub struct Offer<'a> {
    pub name: &'a str,
    pub info: &'a LibInfo,
}

/// Whether the library serves a liquid-chromatography run in `mode`: it is not a GC-EI library and holds spectra of that polarity (a library that states no polarity
/// at all is kept for both, it is never silently left out).
fn serves(gc_ei: bool, pos: u32, neg: u32, mode: Mode) -> bool {
    if gc_ei {
        return false;
    }
    let own = match mode {
        Mode::Pos => pos,
        Mode::Neg => neg,
    };
    own > 0 || (pos == 0 && neg == 0)
}

/// `choose` over the items of a `lib-manifest/1` list (the CLI and the app read libraries as items).
pub fn choose_items(items: &[&crate::manifest::Item], mode: Mode) -> Vec<usize> {
    let mut k: Vec<usize> = (0..items.len())
        .filter(|&i| {
            serves(
                items[i].tech == Tech::GcEi.as_str(),
                items[i].pos,
                items[i].neg,
                mode,
            )
        })
        .collect();
    k.sortc_by(|&a, &b| items[a].name.cmp(&items[b].name).then(a.cmp(&b)));
    k.truncate(MAX_LIBS);
    k
}

/// The positions in `offers` of the libraries to search, in the order of their names (ties by position), at most `MAX_LIBS`.
pub fn choose(offers: &[Offer], mode: Mode) -> Vec<usize> {
    let mut k: Vec<usize> = (0..offers.len())
        .filter(|&i| {
            serves(
                offers[i].info.tech == Some(Tech::GcEi),
                offers[i].info.pos,
                offers[i].info.neg,
                mode,
            )
        })
        .collect();
    k.sortc_by(|&a, &b| offers[a].name.cmp(offers[b].name).then(a.cmp(&b)));
    k.truncate(MAX_LIBS);
    k
}

/// `installed-libs/1`: `mode`, `libraries` (name, version, sha256 of the source, as the plan and `prov/1` record them) and `none` (true when the list is empty: the caller
/// shows "no library installed" and the download offer of the Libraries window).
pub fn to_json(offers: &[Offer], picked: &[usize], mode: Mode) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"installed-libs/1\",\"mode\":")
        .str(if mode == Mode::Pos { "pos" } else { "neg" });
    o.raw(",\"none\":")
        .raw(if picked.is_empty() { "true" } else { "false" });
    o.raw(",\"libraries\":[");
    for (n, &i) in picked.iter().enumerate() {
        o.raw(if n > 0 { "," } else { "" })
            .raw("{\"name\":")
            .str(offers[i].name);
        o.raw(",\"version\":").str(&offers[i].info.version);
        o.raw(",\"sha256\":").str(&offers[i].info.sha256).raw("}");
    }
    o.raw("]}");
    o.0
}

/// What the page knows of one installed library.
struct Row {
    id: String,
    name: String,
    version: String,
    sha256: String,
    gc_ei: bool,
    pos: u32,
    neg: u32,
}

fn rows_of(offers: &str) -> Option<Vec<Row>> {
    use mzlab_core::json::{parse, Value};
    let v = parse(offers.as_bytes()).ok()?;
    let text = |o: &Value, k: &str| o.get(k).and_then(Value::str).unwrap_or("").to_string();
    let n = |o: &Value, k: &str| o.get(k).and_then(Value::f64).unwrap_or(0.0) as u32;
    Some(
        v.arr()
            .iter()
            .map(|o| Row {
                id: text(o, "id"),
                name: text(o, "name"),
                version: text(o, "version"),
                sha256: text(o, "sha256"),
                gc_ei: text(o, "tech") == Tech::GcEi.as_str(),
                pos: n(o, "pos"),
                neg: n(o, "neg"),
            })
            .collect(),
    )
}

/// The choice for the page: `offers` is a JSON array of `{id, name, version, sha256, tech, pos, neg}` (what the library worker knows of each installed library) and the answer is
/// `installed-libs/1` with the `id` of each chosen library, so the page maps it back. The error is the JSON of `error_json`.
pub fn choose_json(offers: &str, mode: &str) -> std::result::Result<String, String> {
    let bad = || super::error_json(&mzlab_core::error::Error::new("err.flow.match.library"));
    let mode = Mode::parse(mode).ok_or_else(bad)?;
    let rows = rows_of(offers).ok_or_else(bad)?;
    let mut k: Vec<usize> = (0..rows.len())
        .filter(|&i| serves(rows[i].gc_ei, rows[i].pos, rows[i].neg, mode))
        .collect();
    k.sortc_by(|&a, &b| rows[a].name.cmp(&rows[b].name).then(a.cmp(&b)));
    k.truncate(MAX_LIBS);
    Ok(doc_of(&rows, &k, mode))
}

/// `installed-libs/1` of the chosen rows (each with its `id`).
fn doc_of(rows: &[Row], k: &[usize], mode: Mode) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"installed-libs/1\",\"mode\":")
        .str(if mode == Mode::Pos { "pos" } else { "neg" });
    o.raw(",\"none\":")
        .raw(if k.is_empty() { "true" } else { "false" });
    o.raw(",\"libraries\":[");
    for (j, &i) in k.iter().enumerate() {
        let r = &rows[i];
        o.raw(if j > 0 { "," } else { "" })
            .raw("{\"id\":")
            .str(&r.id);
        o.raw(",\"name\":")
            .str(&r.name)
            .raw(",\"version\":")
            .str(&r.version);
        o.raw(",\"sha256\":").str(&r.sha256).raw("}");
    }
    o.raw("]}");
    o.0
}

#[cfg(test)]
#[path = "installed_tests.rs"]
mod tests;
