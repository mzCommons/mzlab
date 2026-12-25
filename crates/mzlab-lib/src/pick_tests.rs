use super::*;

fn pkg(id: &str, polarity: i64, size: u64) -> Pkg {
    Pkg {
        id: id.into(),
        name: id.into(),
        description: String::new(),
        polarity,
        size,
        optional: false,
        ei: false,
        energies: None,
        replicates: None,
    }
}

fn set() -> Vec<Pkg> {
    vec![
        pkg("a-pos", 1, 20),
        pkg("a-neg", -1, 8),
        pkg("std", 0, 1),
        pkg("b-pos", 1, 30),
        pkg("b-neg", -1, 10),
    ]
}

fn ids(p: &Pick) -> Vec<&str> {
    p.packages.iter().map(|x| x.id.as_str()).collect()
}

fn counts(files: u64, pos: u64, neg: u64) -> Counts {
    Counts {
        files,
        pos,
        neg,
        ..Counts::default()
    }
}

#[test]
fn positive_scans_take_the_positive_packages_and_the_standards() {
    let p = pick(&counts(1, 40, 0), &set());
    assert_eq!(
        (p.reason, ids(&p), p.total_bytes(), p.polarity()),
        (
            Reason::PositiveOnly,
            vec!["a-pos", "std", "b-pos"],
            51,
            "pos"
        )
    );
}

#[test]
fn negative_scans_take_the_negative_ones() {
    let p = pick(&counts(2, 0, 7), &set());
    assert_eq!(
        (p.reason, ids(&p), p.polarity()),
        (Reason::NegativeOnly, vec!["a-neg", "std", "b-neg"], "neg")
    );
}

#[test]
fn both_polarities_take_everything() {
    for c in [counts(1, 5, 5), counts(2, 5, 0).with_neg(1)] {
        let p = pick(&c, &set());
        assert_eq!(
            (p.reason, p.packages.len(), p.polarity(), p.total_bytes()),
            (Reason::Mixed, 5, "both", 69)
        );
    }
}

#[test]
fn no_file_or_no_ms2_scan_takes_both_the_owners_choice() {
    assert_eq!(pick(&counts(0, 0, 0), &set()).reason, Reason::NoFile);
    let p = pick(
        &Counts {
            files: 1,
            unknown: 9,
            ..Counts::default()
        },
        &set(),
    );
    assert_eq!((p.reason, p.packages.len()), (Reason::NoMs2, 5));
}

#[test]
fn gc_ei_data_gets_no_lc_package_but_an_lc_file_with_ms2_wins() {
    let p = pick(
        &Counts {
            files: 1,
            gc_ei: true,
            ..Counts::default()
        },
        &set(),
    );
    assert_eq!(
        (p.reason, p.packages.len(), p.polarity()),
        (Reason::GcEi, 0, "none")
    );
    let q = pick(
        &Counts {
            files: 2,
            pos: 3,
            gc_ei: true,
            ..Counts::default()
        },
        &set(),
    );
    assert_eq!(q.reason, Reason::PositiveOnly);
}

impl Counts {
    fn with_neg(mut self, n: u64) -> Counts {
        self.neg = n;
        self
    }
}

const CAT: &str = r#"{"format":"libraries/2","piece":4194304,"libraries":[
 {"id":"massbank-pos","name":"MassBank Europe · ESI+ · MS2","description":"All MassBank ESI+ records with a free licence.","polarity":1,"size":22000000},
 {"id":"massbank-neg","name":"MassBank Europe · ESI− · MS2","polarity":-1,"size":6000000},
 {"id":"unito-standard","name":"Lab standards","polarity":0,"size":40000}],"sources":[]}"#;

#[test]
fn the_json_has_stable_keys_and_the_sizes_of_the_catalogue() {
    let j = pick_json(CAT, r#"{"files":1,"pos":12,"neg":0,"unknown":1}"#).unwrap();
    assert_eq!(
        j,
        r#"{"files":1,"gc_ei":false,"ms2_scans":{"neg":0,"pos":12,"unknown":1},"packages":[{"description":"All MassBank ESI+ records with a free licence.","id":"massbank-pos","name":"MassBank Europe · ESI+ · MS2","polarity":1,"size_bytes":22000000},{"description":"","id":"unito-standard","name":"Lab standards","polarity":0,"size_bytes":40000}],"polarity":"pos","reason":"positive_only","schema":"lib-default/1","total_bytes":22040000}"#
    );
}

#[test]
fn a_catalogue_that_is_not_one_is_an_error_not_a_guess() {
    assert_eq!(pick_json("{}", "{}").unwrap_err().key, "lib.dl.err.catalog");
    assert_eq!(
        pick_json(r#"{"format":"libraries/1","libraries":[]}"#, "{}")
            .unwrap_err()
            .key,
        "lib.dl.err.catalog"
    );
    assert_eq!(
        pick_json(CAT, "not json").unwrap_err().key,
        "lib.dl.err.catalog"
    );
}

#[test]
fn a_package_with_an_unknown_polarity_is_not_offered() {
    let cat = r#"{"format":"libraries/2","libraries":[{"id":"x","name":"x","polarity":2,"size":10},{"id":"y","name":"y","polarity":1,"size":5}]}"#;
    let ids: Vec<_> = packages_of(cat)
        .unwrap()
        .into_iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(ids, ["y"]);
}

#[test]
fn an_integer_that_does_not_fit_i64_is_not_a_polarity() {
    let cat = r#"{"format":"libraries/2","libraries":[{"id":"x","polarity":9223372036854775808},{"id":"y","polarity":1}]}"#;
    let ids: Vec<_> = packages_of(cat)
        .unwrap()
        .into_iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(ids, ["y"]);
}

#[test]
fn an_optional_package_is_never_in_a_default_pick_and_is_read_from_the_catalogue() {
    let cat = r#"{"format":"libraries/2","libraries":[
        {"id":"mzlab-pos","name":"p","polarity":1,"size":10},
        {"id":"mzlab-ei","name":"e","polarity":1,"size":3,"optional":true},
        {"id":"x","name":"x","polarity":1,"size":1,"optional":"yes"}]}"#;
    let pkgs = packages_of(cat).unwrap();
    assert_eq!(
        pkgs.iter().map(|p| p.optional).collect::<Vec<_>>(),
        [false, true, false]
    );
    for c in [counts(0, 0, 0), counts(1, 5, 0), counts(1, 5, 5)] {
        assert!(!ids(&pick(&c, &pkgs)).contains(&"mzlab-ei"));
    }
}

#[test]
fn gc_ei_files_get_the_ei_package_and_lc_files_do_not() {
    let cat = r#"{"format":"libraries/2","libraries":[
        {"id":"mzlab-pos","name":"p","polarity":1,"size":10},
        {"id":"mzlab-ei","name":"e","polarity":1,"size":3,"optional":true},
        {"id":"mzlab-mona","name":"m","polarity":0,"size":2,"optional":true}],
        "sources":[{"id":"mzlab-pos","tech":"lc_msms"},{"id":"mzlab-ei","tech":"gc_ei"},{"id":"mzlab-mona","tech":"lc_msms"}]}"#;
    let v: Value =
        serde_json::from_str(&pick_json(cat, r#"{"files":1,"gc_ei":true}"#).unwrap()).unwrap();
    assert_eq!(v["packages"].as_array().unwrap().len(), 1);
    assert_eq!(v["packages"][0]["id"], "mzlab-ei");
    assert_eq!(
        (&v["polarity"], &v["reason"], &v["total_bytes"]),
        (&json!("none"), &json!("gc_ei"), &json!(3))
    );
    let pkgs = packages_of(cat).unwrap();
    assert_eq!(ids(&pick(&counts(1, 5, 0), &pkgs)), ["mzlab-pos"]);
}

#[test]
fn energies_and_replicates_of_the_catalogue_are_told() {
    let cat = r#"{"format":"libraries/2","libraries":[
        {"id":"a","polarity":1,"size":5,"energies":{"one":3,"several":2,"unstated":1},"replicates":"merged"},
        {"id":"b","polarity":1,"size":5,"energies":{"one":3}}]}"#;
    let doc = pick_json(cat, r#"{"files":1,"pos":4}"#).unwrap();
    let v: Value = serde_json::from_str(&doc).unwrap();
    let p = &v["packages"];
    assert_eq!(
        p[0]["energies"],
        json!({"one": 3, "several": 2, "unstated": 1})
    );
    assert_eq!(p[0]["replicates"], "merged");
    assert!(p[1].get("energies").is_none() && p[1].get("replicates").is_none());
}
