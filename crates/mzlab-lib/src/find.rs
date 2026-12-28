//! `lib-find/1`: look a name, formula, InChIKey or precursor m/z up in several installed libraries at once.
//! One function for `mzlab-cli lib find`, the app and the `.wasm` of the site, so the text is the same byte for byte.
//! Nothing is looked up online. A compound that two libraries both carry (same InChIKey skeleton, adduct and polarity) is listed as a duplicate.

use crate::decoy::is_decoy;
use crate::flowmatch::{error_json, library_spectra, params_of_json, Named};
use crate::io::Source;
use crate::manifest::Item;
use crate::read::Library;
use crate::spec::Meta;
use mzlab_core::error::{Error, Result};
use mzlab_core::formula_any::typed_formula;
use mzlab_core::json::{Out, Value};

/// How a value is read when the request does not say: a number is an m/z, 14 capitals (optionally with the other blocks) an InChIKey,
/// capitals with digits a formula, anything else a name.
pub fn guess(value: &str) -> &'static str {
    let v = &*typed_formula(value.trim());
    let b: Vec<&str> = v.split('-').collect();
    let ik = (b.len() == 1 || (b.len() == 3 && b[1].len() == 10 && b[2].len() == 1))
        && b[0].len() == 14
        && v.bytes()
            .all(|c| c == b'-' || c.is_ascii_uppercase() || c.is_ascii_digit());
    if v.parse::<f64>().is_ok() {
        "mz"
    } else if ik {
        "inchikey"
    } else if is_formula(v) {
        "formula"
    } else {
        "name"
    }
}

fn is_formula(v: &str) -> bool {
    let s: Vec<u8> = v.bytes().filter(|c| *c != b' ').collect();
    !s.is_empty()
        && s[0].is_ascii_uppercase()
        && s.iter().any(u8::is_ascii_digit)
        && s.iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-' | b'(' | b')'))
}

fn skeleton(ik: &str) -> String {
    ik.split('-').next().unwrap_or("").to_ascii_uppercase()
}

/// A formula as compared: no spaces, subscript counts as digits.
fn plain(f: &str) -> String {
    typed_formula(f).replace(' ', "")
}

/// Does the entry carry the value in the field `by`?
fn keeps(by: &str, value: &str, exact: bool, ppm: f64, s: &Entry) -> Result<bool> {
    let low = value.to_lowercase();
    Ok(match by {
        "name" if exact => s.meta.name.to_lowercase() == low,
        "name" => s.meta.name.to_lowercase().contains(&low),
        "formula" => plain(&s.meta.formula) == plain(value),
        // 14 letters are the skeleton without the stereochemistry
        "inchikey" if low.len() == 14 => skeleton(&s.meta.inchikey) == value.to_ascii_uppercase(),
        "inchikey" => s.meta.inchikey.to_lowercase() == low,
        "mz" => {
            let mz: f64 = value
                .parse()
                .map_err(|_| Error::new("err.lib.find.value"))?;
            (s.prec - mz).abs() <= mz * ppm * 1e-6
        }
        _ => return Err(Error::new("err.lib.find.by")),
    })
}

/// One library entry without its peaks: what a search by name, formula, InChIKey or m/z needs.
#[derive(Clone)]
pub struct Entry {
    pub k: usize,
    pub prec: f64,
    pub pol: i8,
    pub meta: Meta,
}

/// The entries of one library, with the name the answer gives it.
pub struct Catalog {
    pub name: String,
    pub entries: Vec<Entry>,
    /// What the library says about itself, for `lib-manifest/1`.
    pub item: Item,
}

impl Catalog {
    /// A text library (any format) or an `.mzlib` held in memory.
    pub fn from_named(file: Named) -> Result<Catalog> {
        let entries = library_spectra(file)?
            .into_iter()
            .enumerate()
            .map(|(k, s)| Entry {
                k,
                prec: s.prec,
                pol: s.pol,
                meta: s.meta,
            })
            .collect();
        let mut cat = Catalog {
            name: file.0.to_string(),
            entries,
            item: Default::default(),
        };
        cat.item = if file.0.ends_with(".mzlib") {
            let lib = Library::open(file.1.to_vec(), crate::read::CACHE_BYTES)
                .map_err(|_| Error::new("err.flow.match.library"))?;
            Item::new(file.0, lib.info(), lib.fingerprint(), &cat)
        } else {
            Item::of_text(file.0, file.1, &cat)
        };
        Ok(cat)
    }

    /// An `.mzlib` read through a `Source` (the site reads the OPFS file in pieces, never whole). Decoys are not entries.
    pub fn from_lib<S: Source>(name: &str, lib: &Library<S>) -> crate::error::Result<Catalog> {
        let mut entries = Vec::new();
        for i in 0..lib.n_spectra() {
            let meta = lib.meta(i)?;
            if is_decoy(&meta.accession) {
                continue;
            }
            let rec = lib.rec(i)?;
            entries.push(Entry {
                k: entries.len(),
                prec: rec.prec,
                pol: rec.pol,
                meta,
            });
        }
        let mut cat = Catalog {
            name: name.to_string(),
            entries,
            item: Default::default(),
        };
        cat.item = Item::new(name, lib.info(), lib.fingerprint(), &cat);
        Ok(cat)
    }
}

/// The `lib-find/1` document for a request (`by`, `value`, `exact`, `ppm`, `top_n`) over the libraries, in the order given.
pub fn find_text(params: &[(String, Value)], libs: &[Named]) -> Result<String> {
    let cats = libs
        .iter()
        .map(|l| Catalog::from_named(*l))
        .collect::<Result<Vec<_>>>()?;
    find_catalogs(params, &cats)
}

/// The compounds that two or more libraries both carry among the hits (InChIKey skeleton, adduct, polarity).
fn write_duplicates(o: &mut Out, hits: &[(usize, &Entry)], libs: &[Catalog]) {
    let mut seen: Vec<(String, String, i8)> = Vec::new();
    let mut first = true;
    for (_, e) in hits {
        let key = (skeleton(&e.meta.inchikey), e.meta.adduct.clone(), e.pol);
        if key.0.is_empty() || seen.contains(&key) {
            continue;
        }
        seen.push(key.clone());
        let mut in_libs: Vec<usize> = Vec::new();
        for (l, x) in hits {
            if (skeleton(&x.meta.inchikey), &x.meta.adduct, x.pol) == (key.0.clone(), &key.1, key.2)
                && !in_libs.contains(l)
            {
                in_libs.push(*l);
            }
        }
        if in_libs.len() < 2 {
            continue;
        }
        o.raw(if first { "" } else { "," })
            .raw("{\"inchikey\":")
            .str(&key.0)
            .raw(",\"adduct\":")
            .str(&key.1);
        o.raw(&format!(",\"polarity\":{},\"libraries\":[", key.2));
        for (j, l) in in_libs.iter().enumerate() {
            o.raw(if j > 0 { "," } else { "" }).str(&libs[*l].name);
        }
        o.raw("]}");
        first = false;
    }
}

pub fn find_catalogs(params: &[(String, Value)], libs: &[Catalog]) -> Result<String> {
    let p = |n: &str| params.iter().find(|(k, _)| k == n).map(|(_, v)| v);
    let value = p("value").and_then(Value::str).unwrap_or("").trim();
    if value.is_empty() {
        return Err(Error::new("err.lib.find.value"));
    }
    let by = match p("by").and_then(Value::str) {
        None | Some("") | Some("auto") => guess(value),
        Some(b) => b,
    };
    let exact = p("exact").and_then(Value::bool) == Some(true);
    let ppm = p("ppm").and_then(Value::f64).unwrap_or(10.0);
    let top = p("top_n").and_then(Value::f64).unwrap_or(50.0).max(1.0) as usize;
    let (mut hits, mut counts): (Vec<(usize, &Entry)>, Vec<usize>) = (Vec::new(), Vec::new());
    for (i, lib) in libs.iter().enumerate() {
        let mut kept = 0;
        for s in &lib.entries {
            if keeps(by, value, exact, ppm, s)? {
                kept += 1;
                if kept <= top {
                    hits.push((i, s));
                }
            }
        }
        counts.push(kept);
    }
    let mut o = Out::default();
    o.raw("{\"schema\":\"lib-find/1\",\"by\":")
        .str(by)
        .raw(",\"value\":")
        .str(value)
        .raw(",\"libraries\":[");
    for (i, (lib, kept)) in libs.iter().zip(&counts).enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"name\":")
            .str(&lib.name);
        o.raw(&format!(
            ",\"entries\":{},\"matches\":{kept}}}",
            lib.entries.len()
        ));
    }
    o.raw("],\"hits\":[");
    for (i, (l, e)) in hits.iter().enumerate() {
        let m = &e.meta;
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"library\":")
            .str(&libs[*l].name);
        o.raw(&format!(",\"index\":{}", e.k));
        for (key, v) in [
            ("accession", &m.accession),
            ("name", &m.name),
            ("formula", &m.formula),
            ("inchikey", &m.inchikey),
            ("adduct", &m.adduct),
            ("license", &m.license),
        ] {
            o.raw(",\"").raw(key).raw("\":").str(v);
        }
        if m.charge != 0 {
            o.raw(",\"charge\":").int(m.charge as i64);
        }
        o.raw(",\"precursor_mz\":")
            .num(e.prec)
            .raw(&format!(",\"polarity\":{}}}", e.pol));
    }
    o.raw("],\"duplicates\":[");
    write_duplicates(&mut o, &hits, libs);
    o.raw("]}");
    Ok(o.0)
}

/// `find_catalogs` for the browser, over libraries read before: the request as JSON, the error as the JSON of `error_json`.
pub fn find_request(request_json: &str, libs: &[Catalog]) -> std::result::Result<String, String> {
    let params = params_of_json(request_json).map_err(|e| error_json(&e))?;
    find_catalogs(&params, libs).map_err(|e| error_json(&e))
}

/// `find_text` for the browser: the request as JSON, the error as the JSON of `error_json`.
pub fn find_json(request_json: &str, libs: &[Named]) -> std::result::Result<String, String> {
    let params = params_of_json(request_json).map_err(|e| error_json(&e))?;
    find_text(&params, libs).map_err(|e| error_json(&e))
}

#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
