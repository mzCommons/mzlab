//! `lib-manifest/1`: what is installed, as a portable list (name, kind, source, version, content fingerprint, licences) and the comparison of two such lists.
//! One function for `mzlab-cli lib manifest`, the app and the `.wasm` of the site. A list never holds spectra, only what is needed to fetch the same packages again.

use crate::find::Catalog;
use crate::libinfo::LibInfo;
use crate::sha256::{hex, sha256};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out, Value};

/// One installed library as the list shows it.
#[derive(Clone, Default)]
pub struct Item {
    pub name: String,
    pub kind: String,
    pub tech: String,
    pub source: String,
    pub version: String,
    pub sha256: String,
    /// Identifies the content: equal fingerprints, equal libraries (the SHA-256 of a text file, the content id of an `.mzlib`).
    pub fingerprint: String,
    pub spectra: usize,
    pub licenses: Vec<String>,
    /// Spectra per polarity (not written in the list): what `flowmatch::installed::choose_items` reads.
    pub pos: u32,
    pub neg: u32,
}

impl Item {
    /// The item of a library from its info (empty for a text file), its fingerprint and the licences of its entries.
    pub fn new(name: &str, info: &LibInfo, fingerprint: [u8; 32], cat: &Catalog) -> Item {
        let licenses: std::collections::BTreeSet<String> = cat
            .entries
            .iter()
            .map(|e| e.meta.license.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        let licenses: Vec<String> = licenses.into_iter().collect();
        Item {
            name: name.to_string(),
            kind: info.kind.map_or("", |k| k.as_str()).to_string(),
            tech: info.tech.map_or("", |k| k.as_str()).to_string(),
            source: info.source.clone(),
            version: info.version.clone(),
            sha256: info.sha256.clone(),
            fingerprint: hex(&fingerprint),
            spectra: cat.entries.len(),
            licenses,
            pos: info.pos,
            neg: info.neg,
        }
    }

    /// The item of a text library: no info, the fingerprint is the SHA-256 of the file.
    pub fn of_text(name: &str, bytes: &[u8], cat: &Catalog) -> Item {
        Item::new(name, &LibInfo::default(), sha256(&[bytes]), cat)
    }
}

fn write_item(o: &mut Out, i: &Item) {
    o.raw("{\"name\":").str(&i.name);
    for (k, v) in [
        ("kind", &i.kind),
        ("tech", &i.tech),
        ("source", &i.source),
        ("version", &i.version),
        ("sha256", &i.sha256),
        ("fingerprint", &i.fingerprint),
    ] {
        o.raw(",\"").raw(k).raw("\":").str(v);
    }
    o.raw(&format!(",\"spectra\":{},\"licenses\":[", i.spectra));
    for (j, l) in i.licenses.iter().enumerate() {
        o.raw(if j > 0 { "," } else { "" }).str(l);
    }
    o.raw("]}");
}

fn text_of(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::str).unwrap_or("").to_string()
}

fn read_items(doc: &str) -> Result<Vec<Item>> {
    let v = parse(doc.as_bytes()).map_err(|_| Error::new("err.lib.manifest.format"))?;
    if v.get("schema").and_then(Value::str) != Some("lib-manifest/1") {
        return Err(Error::new("err.lib.manifest.format"));
    }
    Ok(v.get("libraries")
        .map_or(&[][..], Value::arr)
        .iter()
        .map(|l| Item {
            name: text_of(l, "name"),
            source: text_of(l, "source"),
            version: text_of(l, "version"),
            fingerprint: text_of(l, "fingerprint"),
            ..Item::default()
        })
        .collect())
}

fn short(o: &mut Out, name: &str, source: &str, version: &str) {
    o.raw("{\"name\":")
        .str(name)
        .raw(",\"source\":")
        .str(source);
    o.raw(",\"version\":").str(version).raw("}");
}

/// Compares this machine's items with another list: same content, same source in another version, and what only one side has.
fn write_diff(o: &mut Out, here: &[Item], there: &[Item]) {
    let mut taken = vec![false; there.len()];
    let (mut same, mut changed, mut only_here) = (0, Vec::new(), Vec::new());
    for h in here {
        let by_fp = there
            .iter()
            .position(|t| !h.fingerprint.is_empty() && t.fingerprint == h.fingerprint);
        let by_src = || {
            there
                .iter()
                .enumerate()
                .position(|(k, t)| !taken[k] && !h.source.is_empty() && t.source == h.source)
        };
        match by_fp.or_else(by_src) {
            Some(k) if by_fp.is_some() => {
                taken[k] = true;
                same += 1;
            }
            Some(k) => {
                taken[k] = true;
                changed.push((h, &there[k]));
            }
            None => only_here.push(h),
        }
    }
    o.raw(&format!(",\"diff\":{{\"same\":{same},\"changed\":["));
    for (n, (h, t)) in changed.iter().enumerate() {
        o.raw(if n > 0 { "," } else { "" })
            .raw("{\"source\":")
            .str(&h.source);
        o.raw(",\"here\":")
            .str(&h.version)
            .raw(",\"there\":")
            .str(&t.version)
            .raw("}");
    }
    o.raw("],\"only_here\":[");
    for (n, h) in only_here.iter().enumerate() {
        o.raw(if n > 0 { "," } else { "" });
        short(o, &h.name, &h.source, &h.version);
    }
    o.raw("],\"only_there\":[");
    let mut first = true;
    for (k, t) in there.iter().enumerate().filter(|(k, _)| !taken[*k]) {
        o.raw(if std::mem::take(&mut first) { "" } else { "," });
        short(o, &t.name, &t.source, &t.version);
    }
    o.raw("]}");
}

/// The `lib-manifest/1` document of the libraries; with `against` (a document of another machine) it also holds a `diff`.
pub fn manifest_text(libs: &[Catalog], against: Option<&str>) -> Result<String> {
    manifest_cut(libs, against, &[])
}

/// `manifest_text` that also names the libraries a limit left out (`left_out`, absent when there are none).
fn manifest_cut(libs: &[Catalog], against: Option<&str>, left_out: &[&str]) -> Result<String> {
    let there = against.map(read_items).transpose()?;
    let mut o = Out::default();
    o.raw("{\"schema\":\"lib-manifest/1\",\"libraries\":[");
    for (n, c) in libs.iter().enumerate() {
        o.raw(if n > 0 { "," } else { "" });
        write_item(&mut o, &c.item);
    }
    o.raw("]");
    crate::flowmatch::installed::write_left_out(&mut o, left_out);
    if let Some(t) = &there {
        let here: Vec<Item> = libs.iter().map(|c| c.item.clone()).collect();
        write_diff(&mut o, &here, t);
    }
    o.raw("}");
    Ok(o.0)
}

/// `manifest_text` for library files read in full (the CLI and the app).
pub fn manifest_named(libs: &[crate::flowmatch::Named], against: Option<&str>) -> Result<String> {
    let cats = libs
        .iter()
        .map(|l| Catalog::from_named(*l))
        .collect::<Result<Vec<_>>>()?;
    manifest_text(&cats, against)
}

/// `manifest_named` for the libraries a Flow match would search in `mode` (`flowmatch::installed::choose_items`: the same choice, the same order); a list with none is
/// still a valid document with no library. Those over the limit of a set are named in `left_out`.
pub fn manifest_named_for(
    libs: &[crate::flowmatch::Named],
    against: Option<&str>,
    mode: crate::flowmatch::installed::Mode,
) -> Result<String> {
    let cats = libs
        .iter()
        .map(|l| Catalog::from_named(*l))
        .collect::<Result<Vec<_>>>()?;
    let k = {
        let items: Vec<&Item> = cats.iter().map(|c| &c.item).collect();
        crate::flowmatch::installed::choose_items(&items, mode)
    };
    let mut slots: Vec<Option<Catalog>> = cats.into_iter().map(Some).collect();
    let mut take =
        |k: Vec<usize>| -> Vec<Catalog> { k.into_iter().filter_map(|i| slots[i].take()).collect() };
    let (chosen, over) = (take(k.picked), take(k.left_out));
    let names: Vec<&str> = over.iter().map(|c| c.item.name.as_str()).collect();
    manifest_cut(&chosen, against, &names)
}

/// `manifest_text` for the browser: the error as the JSON of `error_json`; an empty `against` is no comparison.
pub fn manifest_json(libs: &[Catalog], against: &str) -> std::result::Result<String, String> {
    manifest_text(libs, Some(against).filter(|a| !a.trim().is_empty()))
        .map_err(|e| crate::flowmatch::error_json(&e))
}

#[cfg(test)]
#[path = "manifest_tests.rs"]
mod tests;
