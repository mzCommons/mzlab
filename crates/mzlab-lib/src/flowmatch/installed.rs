//! Which installed libraries a Flow match searches (FLOW-LIBSET, #6274): the `.mzlib` files of the user's library folder whose spectra have the polarity of the
//! run, in the order of their file names, as one set (`flowmatch::match_text_set`) of at most 16; the libraries over that are named (`left_out`). The list is plain data
//! (name, version, SHA-256) so the plan and `prov/1` can state exactly what was searched; the same function serves the site, the app and the CLI. Nothing is downloaded here: an empty list is the "no library" state.

use crate::libinfo::Tech;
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

/// The one choice of every surface: which of the libraries (`name` and whether it `serves` the mode, by position) are searched, and which are left out by `MAX_LIBS`.
/// The order is the one of the file names: the folder in front of a name as the CLI is given it does not count; ties by the whole name, then by position.
fn choose<'a>(n: usize, name: impl Fn(usize) -> &'a str, ok: impl Fn(usize) -> bool) -> Choice {
    let file = |i: usize| name(i).rsplit(['/', '\\']).next().unwrap_or("");
    let mut picked: Vec<usize> = (0..n).filter(|&i| ok(i)).collect();
    picked.sortc_by(|&a, &b| (file(a), name(a)).cmp(&(file(b), name(b))).then(a.cmp(&b)));
    let left_out = picked.split_off(picked.len().min(MAX_LIBS));
    Choice { picked, left_out }
}

/// Positions of the libraries to search, in search order, and of those over the limit.
pub struct Choice {
    pub picked: Vec<usize>,
    pub left_out: Vec<usize>,
}

/// `choose` over the items of a `lib-manifest/1` list (the CLI reads libraries as items).
pub fn choose_items(items: &[&crate::manifest::Item], mode: Mode) -> Choice {
    choose(
        items.len(),
        |i| &items[i].name,
        |i| {
            let l = items[i];
            serves(l.tech == Tech::GcEi.as_str(), l.pos, l.neg, mode)
        },
    )
}

/// `,"left_out":[names]`, written only when the limit left a library out.
pub fn write_left_out(o: &mut Out, names: &[&str]) {
    for (j, name) in names.iter().enumerate() {
        o.raw(if j == 0 { ",\"left_out\":[" } else { "," })
            .str(name);
    }
    if !names.is_empty() {
        o.raw("]");
    }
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
    let k = choose(
        rows.len(),
        |i| &rows[i].name,
        |i| serves(rows[i].gc_ei, rows[i].pos, rows[i].neg, mode),
    );
    Ok(doc_of(&rows, &k, mode))
}

/// `installed-libs/1` of the chosen rows: `mode`, `libraries` (each with its `id`), `none` (true when the list is empty: the page says that no library is installed) and `left_out`.
fn doc_of(rows: &[Row], k: &Choice, mode: Mode) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"installed-libs/1\",\"mode\":")
        .str(if mode == Mode::Pos { "pos" } else { "neg" });
    o.raw(",\"none\":")
        .raw(if k.picked.is_empty() { "true" } else { "false" });
    o.raw(",\"libraries\":[");
    for (j, &i) in k.picked.iter().enumerate() {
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
    o.raw("]");
    let out: Vec<&str> = k.left_out.iter().map(|&i| rows[i].name.as_str()).collect();
    write_left_out(&mut o, &out);
    o.raw("}");
    o.0
}

#[cfg(test)]
#[path = "installed_tests.rs"]
mod tests;
