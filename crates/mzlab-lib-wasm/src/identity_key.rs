//! «Identify all» of the site: the best hit of a library with its rivals, and the structural alternative for callers that read only the library-local `alt`.

use super::{measured_json, merge, meta_json};
use mzlab_lib::compound::{id_of, same as one_compound, Id};
use mzlab_lib::error::Result;
use mzlab_lib::io::Source;
use mzlab_lib::read::Library;
use mzlab_lib::search::{identity, Hit, IdentityOpts, Query};
use serde_json::{json, Value};

/// Rivals sent with the best hit, whatever their compound.
const RIVALS: usize = 7;
/// Spectra looked at for the rivals: more than one compound has in the public libraries.
pub(super) const SEARCHED: usize = 128;

/// The JSON of the best hit with `alt` and `rivals`, or `null` without a hit that is not weak (`Hit::is_weak`).
pub(super) fn best<S: Source>(lib: &Library<S>, q: &Query, o: &IdentityOpts) -> Result<String> {
    let mut hits = identity(lib, q, o)?;
    hits.retain(|h| !h.is_weak());
    let Some((first, rest)) = hits.split_first() else {
        return Ok("null".into());
    };
    let light = |h: &Hit| {
        merge(
            meta_json(lib, h.index),
            json!({"ent": h.entropy, "entDn": h.entropy_denoised, "cos": h.cosine, "shared": h.shared, "dprec": h.dprec, "prec": h.prec, "nlib": h.spec.mz.len(), "explained": h.explained, "measured": measured_json(&h.measured)}),
        )
    };
    let key = |h: &Hit| id_of(&lib.meta(h.index).unwrap_or_default());
    let k = key(first);
    let alt = rest
        .iter()
        .find(|x| !same(&k, &key(x)))
        .map(light)
        .unwrap_or(Value::Null);
    // Name or connectivity agreement is not transitive across libraries: the worker compares every rival with the global winner. The spectra of one compound
    // can fill the seven places; the first hit of another one is then sent too, or the match would look distinct.
    let n = rest.len().min(RIVALS);
    let other = rest.iter().position(|x| !one_compound(&k, &key(x)));
    let far = other.filter(|i| *i >= n).and_then(|i| rest.get(i));
    // L2a needs a stated structure (#10608): a first hit without one also sends the first spectrum of its compound that has it
    let stated = |h: &Hit| {
        let m = lib.meta(h.index).unwrap_or_default();
        !m.inchikey.is_empty() || !m.smiles.is_empty()
    };
    let own = rest
        .iter()
        .skip(n)
        .find(|x| !stated(first) && stated(x) && one_compound(&k, &key(x)));
    let rivals: Vec<Value> = rest
        .iter()
        .take(n)
        .chain(far)
        .chain(own)
        .map(light)
        .collect();
    Ok(merge(light(first), json!({"alt": alt, "rivals": rivals})).to_string())
}

/// One structure for `alt`: the key decides when both records have one, else the name.
fn same(a: &Id, b: &Id) -> bool {
    if mzlab_lib::compound::lipid_pair(a, b) {
        return one_compound(a, b);
    }
    if !a.0.is_empty() && !b.0.is_empty() {
        return a.0 == b.0;
    }
    !a.1.is_empty() && a.1 == b.1
}

#[cfg(test)]
fn key(ik: &str, name: &str) -> Id {
    use mzlab_lib::compound::{key_block, name_key};
    (key_block(ik), name_key(name))
}

#[test]
fn the_next_distinct_hit_survives_compaction() {
    assert!(!same(&key("AAA", "Acid"), &key("BBB", "Acid")));
    assert!(!same(&key("AAA", "α-acid"), &key("BBB", "β-acid")));
    assert!(same(&key("", "Α-acid"), &key("", "α acid [M+H]+")));
    let first = key("AAAAAAAAAAAAAA-B", "A-cid [M+H]+");
    let hits = [key("", "Acid M-Na"), key("", "B")];
    assert_eq!(hits.iter().position(|x| !same(&first, x)), Some(1));
    assert!(!same(&key("", "unknown"), &key("", "Unknown")));
}

#[test]
fn a_compound_with_many_spectra_does_not_hide_its_rival() {
    use mzlab_lib::build::{build_in_memory, BuildOpts};
    use mzlab_lib::parse::{parse_all, Format};
    let entry = |name: &str, key: char, first: f64| {
        let k = key.to_string().repeat(14);
        format!("Name: {name}\nPrecursorMZ: 201.1\nIon_mode: P\nInChIKey: {k}-UHFFFAOYSA-N\nNum Peaks: 4\n80.05 {first}\n95.06 40\n110.07 100\n125.08 60\n\n")
    };
    let mut text: String = (0..12)
        .map(|i| entry("Alpha", 'A', 20.0 + f64::from(i) * 0.01))
        .collect();
    text += &entry("Beta", 'B', 24.0);
    let bytes = build_in_memory(
        &parse_all(Format::Msp, text.as_bytes()).0,
        BuildOpts::default(),
    )
    .unwrap()
    .0;
    let lib = Library::open(bytes, 1 << 20).unwrap();
    let q = Query::new(
        201.1,
        1,
        &[80.05, 95.06, 110.07, 125.08],
        &[20.0, 40.0, 100.0, 60.0],
    )
    .unwrap();
    let o = IdentityOpts {
        prec_tol: mzlab_lib::search::Tol::Ppm(5.0),
        frag_da: 0.01,
        pol: 1,
        top: SEARCHED,
    };
    let v: Value = serde_json::from_str(&best(&lib, &q, &o).unwrap()).unwrap();
    let rivals = v["rivals"].as_array().unwrap();
    assert_eq!(
        (v["name"].as_str(), rivals.len()),
        (Some("Alpha"), RIVALS + 1)
    );
    assert_eq!(
        (rivals[RIVALS]["name"].as_str(), v["alt"]["name"].as_str()),
        (Some("Beta"), Some("Beta"))
    );
}

#[test]
fn a_hit_that_only_matches_the_mass_is_no_best() {
    use mzlab_lib::build::{build_in_memory, BuildOpts};
    use mzlab_lib::parse::{parse_all, Format};
    let text = "Name: Alpha\nPrecursorMZ: 201.1\nIon_mode: P\nNum Peaks: 4\n80.05 2\n96.06 100\n111.07 100\n126.08 100\n\n";
    let spectra = parse_all(Format::Msp, text.as_bytes()).0;
    let bytes = build_in_memory(&spectra, BuildOpts::default()).unwrap().0;
    let lib = Library::open(bytes, 1 << 20).unwrap();
    let q = Query::new(201.1, 1, &[80.05, 95.06, 110.07], &[100.0; 3]).unwrap();
    let o = IdentityOpts {
        prec_tol: mzlab_lib::search::Tol::Ppm(5.0),
        frag_da: 0.01,
        pol: 1,
        top: SEARCHED,
    };
    assert_eq!(best(&lib, &q, &o).unwrap(), "null");
}

#[test]
fn lipid_alternatives_survive_both_shortlists() {
    let cases: Vec<(String, String, String, String, bool)> =
        serde_json::from_str(include_str!("../../../tests/lipid_rivals.json")).unwrap();
    let id = |name: String, suffix: String| {
        id_of(&mzlab_lib::spec::Meta {
            name,
            inchikey: if suffix.is_empty() {
                suffix
            } else {
                format!("AAAAAAAAAAAAAA-{}-N", suffix.repeat(10))
            },
            ..Default::default()
        })
    };
    for (a, b, x, y, equal) in cases {
        let (left, right) = (id(a, x), id(b, y));
        for (u, v) in [(&left, &right), (&right, &left)] {
            assert_eq!(one_compound(u, v), equal);
            assert_eq!(same(u, v), equal);
        }
    }
}

#[test]
fn a_first_hit_without_a_structure_brings_one_of_its_compound() {
    use mzlab_lib::build::{build_in_memory, BuildOpts};
    use mzlab_lib::parse::{parse_all, Format};
    let entry = |extra: &str, first: f64| {
        format!("Name: Alpha\nPrecursorMZ: 201.1\nIon_mode: P\n{extra}Num Peaks: 4\n80.05 {first}\n95.06 40\n110.07 100\n125.08 60\n\n")
    };
    let mut text: String = (0..12)
        .map(|i| entry("", 20.0 + f64::from(i) * 0.01))
        .collect();
    text += &entry("SMILES: CCO\n", 24.0);
    let bytes = build_in_memory(
        &parse_all(Format::Msp, text.as_bytes()).0,
        BuildOpts::default(),
    )
    .unwrap()
    .0;
    let lib = Library::open(bytes, 1 << 20).unwrap();
    let q = Query::new(
        201.1,
        1,
        &[80.05, 95.06, 110.07, 125.08],
        &[20.0, 40.0, 100.0, 60.0],
    )
    .unwrap();
    let o = IdentityOpts {
        prec_tol: mzlab_lib::search::Tol::Ppm(5.0),
        frag_da: 0.01,
        pol: 1,
        top: SEARCHED,
    };
    let v: Value = serde_json::from_str(&best(&lib, &q, &o).unwrap()).unwrap();
    assert_eq!(v["smiles"], "");
    let rivals = v["rivals"].as_array().unwrap();
    assert_eq!(
        (rivals.len(), rivals[RIVALS]["smiles"].as_str()),
        (RIVALS + 1, Some("CCO"))
    );
}
