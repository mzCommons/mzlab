//! The recipe values that differ and the parameters of `table diff`; the classes on a synthetic pair are in `tests/tablediff.rs`.

use super::recipe_diff::differ;
use super::*;

#[test]
fn a_recipe_line_opens_into_its_leaves_and_only_the_changed_ones_are_listed() {
    let a = "mode=PerIon\nalign=FamAlignParams { ion: AlignParams { ppm: 5.0, rt_gap: 0.1, split_gap: None }, fam: 2 }\nweak=1";
    let b = "mode=PerIon\nalign=FamAlignParams { ion: AlignParams { ppm: 8.0, rt_gap: 0.1, split_gap: Some(0.3) }, fam: 2 }\nfill=off";
    let d = differ(a, b);
    let s = |x: &str| Some(x.to_string());
    assert_eq!(
        d,
        vec![
            ("align.ion.ppm".to_string(), s("5.0"), s("8.0")),
            ("align.ion.split_gap".to_string(), s("None"), s("Some(0.3)")),
            ("weak".to_string(), s("1"), None),
            ("fill".to_string(), None, s("off")),
        ]
    );
    assert!(differ(a, a).is_empty());
    assert!(
        differ("", b).is_empty(),
        "a table without its recipe says nothing"
    );
}

#[test]
fn the_parameters_take_numbers_and_flags_and_refuse_the_rest() {
    let (p, w) = params_of("", false).unwrap();
    assert_eq!((p, w.len()), (DEFAULT, 0));
    assert_eq!(params_of("", true).unwrap().0.da, UNIT_DA);
    let (p, w) = params_of(
        r#"{"ppm":3,"rt_tol":"0.2","list_kept":1,"allow_other_files":true}"#,
        false,
    )
    .unwrap();
    assert_eq!(
        (p.ppm, p.rt_tol, p.list_kept, p.allow_other_files),
        (3.0, 0.2, true, true)
    );
    assert_eq!(w, ["ppm", "rt_tol", "list_kept", "allow_other_files"]);
    for bad in [
        r#"{"nope":1}"#,
        r#"{"ppm":-1}"#,
        r#"{"list_kept":2}"#,
        "[1]",
        "{",
    ] {
        assert_eq!(
            params_of(bad, false).unwrap_err().key,
            "err.tablediff.param",
            "{bad}"
        );
    }
}

#[test]
fn shared_hash_requires_an_unambiguous_matching_name() {
    let hash = "a".repeat(64);
    let files = [
        ("a.mzML".into(), hash.clone()),
        ("b.mzML".into(), hash.clone()),
    ];
    let mut samples = crate::samples::propose(&files);
    samples[0].kind = "blank".into();
    samples[1].kind = "sample".into();
    assert_eq!(kind_by_hash(&samples, &hash, "a.mzML"), Some("blank"));
    assert_eq!(kind_by_hash(&samples, &hash, "b.mzML"), Some("sample"));
    assert_eq!(kind_by_hash(&samples, &hash, "other"), None);
    samples[1].file = "a.mzML".into();
    assert_eq!(kind_by_hash(&samples, &hash, "a.mzML"), None);
}

#[test]
fn blank_change_requires_measured_blanks_and_samples() {
    use crate::aligned::CELL_DETECTED;
    let files = [
        ("blank".into(), String::new()),
        ("sample".into(), String::new()),
    ];
    let mut samples = crate::samples::propose(&files);
    samples[0].kind = "blank".into();
    samples[1].kind = "sample".into();
    let make = |state: [u8; 2], area: [f64; 2]| Side {
        t: Aligned {
            n_files: 2,
            mz: vec![200.0],
            rt: vec![5.0],
            area: area.to_vec(),
            state: state.to_vec(),
            ..Aligned::default()
        },
        names: vec!["blank".into(), "sample".into()],
        shas: Vec::new(),
        originals: Vec::new(),
        recipe: String::new(),
        unit: false,
        invalid: 0,
        damaged_areas: 0,
    };
    let class = |a: &Side, b: &Side| {
        let x = blank_level(a, &samples, DEFAULT.blank_fold);
        let y = blank_level(b, &samples, DEFAULT.blank_fold);
        match_rows::groups(&a.t, &b.t, &DEFAULT, (x.as_deref(), y.as_deref()))[0].class
    };
    let sample = make([CELL_DETECTED; 2], [100.0, 1000.0]);
    let absent = make([CELL_DETECTED, CELL_ABSENT], [100.0, f64::NAN]);
    let no_sample = make([CELL_DETECTED, CELL_NA], [100.0, f64::NAN]);
    let no_blank = make([CELL_NA, CELL_DETECTED], [f64::NAN, 1000.0]);
    assert_eq!(class(&sample, &absent), Class::BlankChanged);
    assert_eq!(class(&sample, &no_sample), Class::Kept);
    assert_eq!(class(&no_blank, &absent), Class::Kept);
}

#[test]
fn inconsistent_table_dimensions_are_rejected_before_matching() {
    use crate::aligned::CELL_DETECTED;
    use crate::recipe::Recipe;
    use crate::store::{write_table, Origin};

    let valid = Aligned {
        n_files: 2,
        mz: vec![200.0],
        rt: vec![5.0],
        area: vec![100.0, 200.0],
        state: vec![CELL_DETECTED; 2],
        height: vec![10.0; 2],
        apex_rt: vec![5.0; 2],
        width: vec![0.1; 2],
        ..Aligned::default()
    };
    let read = |t: &Aligned| {
        let mut bytes = write_table(t, &Recipe::default(), &Origin::default());
        let size = bytes.len() as u64;
        side(&mut bytes, size, "B")
    };
    assert!(read(&valid).is_ok());
    for bad in [
        Aligned {
            area: vec![100.0],
            ..valid.clone()
        },
        Aligned {
            state: vec![CELL_DETECTED],
            ..valid.clone()
        },
        Aligned {
            width: vec![0.1; 3],
            ..valid.clone()
        },
        Aligned {
            rt: Vec::new(),
            ..valid.clone()
        },
        Aligned {
            q3: vec![50.0; 2],
            ..valid
        },
    ] {
        let Err(err) = read(&bad) else {
            panic!("inconsistent table accepted");
        };
        assert_eq!(err.key, "err.tablediff.table");
        assert!(err.params.contains(&("table", "B".into())));
    }
}

#[test]
fn a_dark_control_neither_hides_nor_makes_a_blank_level_row() {
    use crate::aligned::CELL_DETECTED;
    let files = [
        ("blank".into(), String::new()),
        ("sample".into(), String::new()),
        ("dark".into(), String::new()),
    ];
    let mut samples = crate::samples::propose(&files);
    for (s, k) in samples.iter_mut().zip(["blank", "sample", "dark"]) {
        s.kind = k.into();
    }
    let side = |dark: f64| Side {
        t: Aligned {
            n_files: 3,
            mz: vec![200.0],
            rt: vec![5.0],
            area: vec![100.0, 200.0, dark],
            state: vec![CELL_DETECTED; 3],
            ..Aligned::default()
        },
        names: vec!["blank".into(), "sample".into(), "dark".into()],
        shas: Vec::new(),
        originals: Vec::new(),
        recipe: String::new(),
        unit: false,
        invalid: 0,
        damaged_areas: 0,
    };
    // blank x 3 reaches the sample whatever the dark control holds
    for dark in [0.0, 5.0e6] {
        let got = blank_level(&side(dark), &samples, DEFAULT.blank_fold);
        assert_eq!(got, Some(vec![Some(true)]), "dark {dark}");
    }
}
