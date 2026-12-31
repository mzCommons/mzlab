//! `tp.link@2` for a parent that no row has as its reference ion: here the "parent" is an ion the family step put in the row of a stronger one (an in-source
//! relative of the synthetic identity series), with no time in its file. The link finds it among the members and says its own m/z in `tp/2`; the page gives
//! the same bytes (`tests/test_link_biot_wasm.py`). A compound that is in no row is still refused.

use mzlab_feat::hypo::{generate, HypoParams, Inputs, Rules};
use mzlab_feat::interp::store;
use mzlab_feat::store::{read_table_from, Slice};
use mzlab_feat::tp::{ST_PARENT, ST_TP};

use super::{fixture, hypotheses, run, series, FORMULA, RULES};

/// An ion of the series that is a member of the row of `super::FORMULA`, and one of no file.
pub(crate) const MEMBER: (&str, f64) = ("C21H29N3O3S", 404.200239);
const ABSENT: &str = "C21H30N4O7S";

fn hypotheses_of(parent: &str, profile: Option<&str>) -> String {
    let inp = Inputs {
        parent,
        suspects: None,
        families: &[],
        imported: &[],
        fragments: &[],
        groups: None,
    };
    let rules = Rules::parse_profile(RULES, profile).unwrap();
    generate(&rules, &inp, &HypoParams::default())
        .unwrap()
        .to_json()
}

#[test]
fn a_parent_inside_the_row_of_another_ion_gives_its_products() {
    let Some(out) = series("member") else { return };
    // the values of the fixture are invented, so the score of the engine does not apply to them: this test is about the parent inside another row
    let params = r#"{"min_score":-99}"#;
    let parent = |f: &str| format!(r#"{{"formula":"{f}"}}"#);
    let dir = fixture(&out, &parent(MEMBER.0), &hypotheses_of(MEMBER.0, None));
    let got = run(&dir, params).unwrap();
    let (t, _) = read_table_from(&mut Slice(&got), got.len() as u64).unwrap();
    let row = t.tp.parent_row as usize;
    // the family member has a row of its own since #7902, so the parent is the reference ion of a row made from its family
    assert!(
        (t.mz[row] - MEMBER.1).abs() < 2e-3,
        "the parent has its own row"
    );
    assert!((t.tp.parent_ion_mz(&t) - MEMBER.1).abs() < 2e-3);
    assert_eq!(t.tp.status[row], ST_PARENT);
    assert!(t.tp.status.contains(&ST_TP), "it has products");
    assert_eq!(got, run(&dir, params).unwrap());

    let dir = fixture(&out, &parent(ABSENT), &hypotheses_of(ABSENT, None));
    let err = run(&dir, params).unwrap_err();
    assert!(err.contains("err.flow.link.parent"), "{err}");
    let _ = std::fs::remove_dir_all(&out);
}

/// The set of reactions of the parent file reaches the search and is kept beside the rows, where the scheme, the network and the pillars read it.
#[test]
fn the_set_of_reactions_of_the_parent_file_reaches_the_products() {
    let Some(out) = series("profile") else {
        return;
    };
    let made = |profile: &str| {
        let hyp = hypotheses_of(FORMULA, Some(profile));
        let parent = format!(r#"{{"formula":"{FORMULA}","rt":1.0,"profile":"{profile}"}}"#);
        run(&fixture(&out, &parent, &hyp), "{}").unwrap()
    };
    for profile in ["nitrate_photolysis", "metabolism_I_II"] {
        let bytes = made(profile);
        let n = bytes.len() as u64;
        let (meta, _) = store::read_meta(&mut Slice(&bytes), n).unwrap().unwrap();
        assert_eq!(Rules::parse_for(RULES, &meta).unwrap().profile, profile);
    }
    let _ = std::fs::remove_dir_all(&out);
}

/// `parent_rt` of the step replaces the time of the parent file: the same bytes as a file that says that time.
#[test]
fn the_parent_time_of_the_step_replaces_the_one_of_the_file() {
    let Some(out) = series("parent_rt") else {
        return;
    };
    let parent = |rt: f64| format!(r#"{{"formula":"{FORMULA}","rt":{rt:?}}}"#);
    let dir = fixture(&out, &parent(1.0), &hypotheses());
    let said = run(&dir, "{}").unwrap();
    let dir = fixture(&out, &parent(9.0), &hypotheses());
    assert_eq!(said, run(&dir, r#"{"parent_rt":1.0}"#).unwrap());
    let _ = std::fs::remove_dir_all(&out);
}
