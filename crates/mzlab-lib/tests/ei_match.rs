//! The EI match (`libmatch_req::match_text` with `"ei": true`): spectra with no precursor, scored by the Stein cosine and the retention-index factor.
use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::libmatch_req::match_text;
use mzlab_lib::libset::LibSet;
use mzlab_lib::read::Library;
use mzlab_lib::spec::{Meta, Spectrum};
use serde_json::Value;

const A: ([f64; 5], [f64; 5]) = (
    [51.0, 65.0, 77.0, 91.0, 92.0],
    [60.0, 120.0, 250.0, 999.0, 400.0],
);
const B: ([f64; 5], [f64; 5]) = (
    [43.0, 58.0, 71.0, 85.0, 100.0],
    [999.0, 300.0, 200.0, 150.0, 80.0],
);

fn ei(name: &str, key: &str, p: &([f64; 5], [f64; 5]), ri: Option<f64>) -> Spectrum {
    Spectrum {
        prec: 0.0,
        pol: 1,
        mz: p.0.to_vec(),
        it: p.1.to_vec(),
        meta: Meta {
            name: name.into(),
            inchikey: key.into(),
            accession: format!("ACC-{name}"),
            ..Meta::default()
        },
        rt: None,
        ri,
        ei: true,
        isolation: None,
    }
}

fn set(spectra: &[Spectrum]) -> LibSet<Vec<u8>> {
    let (b, _) = build_in_memory(spectra, BuildOpts::default()).unwrap();
    LibSet::new(vec![Library::open(b, 1 << 20).unwrap()]).unwrap()
}

fn request(extra: &str) -> String {
    format!("{{\"ei\":true,\"mz\":{:?},\"it\":{:?}{extra}}}", A.0, A.1)
}

fn names(doc: &str) -> Vec<(String, f64)> {
    let v: Value = serde_json::from_str(doc).unwrap();
    v["compounds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["name"].as_str().unwrap().to_string(),
                c["spectra"][0]["score"].as_f64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn a_query_with_no_precursor_finds_its_compound_and_ranks_it_first() {
    let lc = Spectrum {
        prec: 300.1,
        pol: 1,
        mz: A.0.to_vec(),
        it: A.1.to_vec(),
        meta: Meta {
            name: "lc".into(),
            ..Meta::default()
        },
        ..Spectrum::default()
    };
    let s = set(&[
        ei("toluene", "YXFVVABEGXRONW-UHFFFAOYSA-N", &A, Some(760.0)),
        ei("other", "AAAAAAAAAAAAAA-BBBBBBBBBB-N", &B, Some(760.0)),
        lc,
    ]);
    let doc = match_text(&s, &request("")).unwrap();
    let v: Value = serde_json::from_str(&doc).unwrap();
    assert_eq!(v["schema"], "libmatch/1");
    let n = names(&doc);
    assert_eq!(
        n[0].0, "toluene",
        "the identical spectrum comes first, the LC entry never appears: {n:?}"
    );
    assert!((n[0].1 - 1.0).abs() < 1e-9);
    assert!(n.iter().all(|(name, _)| name != "lc"));
    assert_eq!(
        v["compounds"][0]["spectra"][0]["score_kind"],
        "stein_cosine"
    );
    assert_eq!(v["compounds"][0]["spectra"][0]["matched"], 5);
    assert_eq!(v["compounds"][0]["badge"], "exact");
}

/// The library holds integer masses, the instrument the measured ones: the heavy ions of a hydrogen-rich compound are over 0.3 away. An explicit window still wins.
#[test]
fn heavy_ions_pair_with_the_integer_masses_of_the_library() {
    let whole = ([57.0, 71.0, 281.0, 296.0], [800.0, 500.0, 600.0, 999.0]);
    let entry = Spectrum {
        mz: whole.0.to_vec(),
        it: whole.1.to_vec(),
        ..ei("wax", "AAAAAAAAAAAAAA-BBBBBBBBBB-N", &A, None)
    };
    let s = set(&[entry]);
    let ask = |extra: &str| {
        let doc = match_text(
            &s,
            &format!("{{\"ei\":true,\"mz\":[57.07,71.09,281.32,296.34],\"it\":[800,500,600,999]{extra}}}"),
        )
        .unwrap();
        let v: Value = serde_json::from_str(&doc).unwrap();
        v["compounds"][0]["spectra"][0]["matched"].as_u64().unwrap()
    };
    assert_eq!(ask(""), 4);
    assert_eq!(ask(",\"frag_da\":0.3"), 2);
}

#[test]
fn the_retention_index_lowers_the_score_and_the_window_removes_entries() {
    let s = set(&[
        ei("near", "AAAAAAAAAAAAAA-BBBBBBBBBB-N", &A, Some(762.0)),
        ei("far", "CCCCCCCCCCCCCC-DDDDDDDDDD-N", &A, Some(840.0)),
        ei("none", "EEEEEEEEEEEEEE-FFFFFFFFFF-N", &A, None),
    ]);
    let n = names(&match_text(&s, &request(",\"ri\":760")).unwrap());
    let get = |k: &str| n.iter().find(|(x, _)| x == k).map(|x| x.1).unwrap();
    assert!(
        get("near") > get("far") && get("far") > get("none"),
        "{n:?}"
    );
    let weight = |gap: f64, sigma: f64| (1.0 + (-(gap / sigma).powi(2) / 2.0).exp()) / 2.0;
    assert!((get("near") - weight(2.0, 100.0)).abs() < 1e-9);
    assert!((get("none") - 0.75).abs() < 1e-9);
    // a laboratory with its own library can narrow it; 0 leaves the index out of the score
    let own = names(&match_text(&s, &request(",\"ri\":760,\"ri_sigma\":10")).unwrap());
    let far = own.iter().find(|x| x.0 == "far").unwrap().1;
    assert!((far - weight(80.0, 10.0)).abs() < 1e-9 && far < 0.75);
    let off = names(&match_text(&s, &request(",\"ri\":760,\"ri_sigma\":0")).unwrap());
    assert!(off.iter().all(|x| (x.1 - 1.0).abs() < 1e-9), "{off:?}");
    let n = names(&match_text(&s, &request(",\"ri\":760,\"ri_window\":30")).unwrap());
    let all: Vec<&str> = n.iter().map(|x| x.0.as_str()).collect();
    assert!(
        all.contains(&"near") && all.contains(&"none") && !all.contains(&"far"),
        "{all:?}"
    );
}

#[test]
fn nothing_is_found_without_ei_entries_and_a_precursor_is_still_required_otherwise() {
    let lc = Spectrum {
        prec: 300.1,
        pol: 1,
        mz: A.0.to_vec(),
        it: A.1.to_vec(),
        meta: Meta {
            name: "lc".into(),
            ..Meta::default()
        },
        ..Spectrum::default()
    };
    let s = set(&[lc]);
    assert!(names(&match_text(&s, &request("")).unwrap()).is_empty());
    let no_prec = format!("{{\"mz\":{:?},\"it\":{:?}}}", A.0, A.1);
    assert!(match_text(&s, &no_prec).is_err());
}

#[test]
fn an_ei_request_with_no_usable_peak_keeps_its_top_and_still_refuses_a_bad_setting() {
    let s = set(&[ei("alpha", "AAAAAAAAAAAAAA", &A, None)]);
    let ok = match_text(&s, r#"{"ei":true,"mz":[],"it":[],"top":3}"#).unwrap();
    let v: Value = serde_json::from_str(&ok).unwrap();
    assert_eq!(v["top_compounds"], 3, "{ok}");
    assert!(match_text(&s, r#"{"ei":true,"mz":[],"it":[],"ri":"x"}"#).is_err());
}
