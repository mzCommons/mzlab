//! Several sets of reactions of `regole_tp/3` joined with `+`: all their rules, each reaction once, and a single name as before. Invented formula.

use mzlab_feat::hypo::*;

const FILE: &[u8] = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");

fn ids(profile: &str) -> Vec<String> {
    let r = Rules::parse_profile(FILE, Some(profile)).unwrap();
    r.rules.iter().map(|x| x.id.clone()).collect()
}

#[test]
fn a_set_that_inherits_the_other_adds_nothing_when_both_are_chosen() {
    assert_eq!(
        ids("photocatalysis+nitrate_photolysis"),
        ids("nitrate_photolysis")
    );
    assert_eq!(
        ids("nitrate_photolysis+photocatalysis"),
        ids("nitrate_photolysis")
    );
}

#[test]
fn the_rules_of_every_set_chosen_are_there_once() {
    let all = ids("photocatalysis+nitrate_photolysis+chlorination+ozonation");
    let mut once = all.clone();
    once.sort();
    once.dedup();
    assert_eq!(all.len(), once.len(), "{all:?}");
    let sum = ids("nitrate_photolysis").len() + ids("chlorination").len() + ids("ozonation").len();
    assert_eq!(all.len(), sum);
    // the first set keeps its place: the rules of before come first
    assert_eq!(
        all[..ids("photocatalysis").len()],
        ids("photocatalysis")[..]
    );
}

#[test]
fn a_single_name_and_the_default_read_as_before() {
    let one = Rules::parse_profile(FILE, Some("chlorination")).unwrap();
    assert_eq!(one.profile, "chlorination");
    assert_eq!(
        Rules::parse_profile(FILE, None).unwrap().rules.len(),
        ids("photocatalysis").len()
    );
}

#[test]
fn the_name_is_kept_as_chosen_and_spaces_around_a_part_do_not_count() {
    let r = Rules::parse_profile(FILE, Some("photocatalysis + ozonation")).unwrap();
    assert_eq!(r.profile, "photocatalysis+ozonation");
    assert_eq!(r.rules.len(), ids("photocatalysis+ozonation").len());
}

#[test]
fn a_part_the_file_lacks_or_has_frozen_stops_the_whole_choice() {
    let said = |p: &str| Rules::parse_profile(FILE, Some(p)).unwrap_err().to_string();
    assert!(said("photocatalysis+nothing").contains("error.hypo.profile"));
    assert!(said("photocatalysis+").contains("error.hypo.profile"));
    assert!(said("photocatalysis+ozone_chlorine").contains("error.hypo.profileFrozen"));
}

#[test]
fn the_products_of_a_link_are_read_with_the_sets_they_were_made_with() {
    let v = mzlab_core::json::parse(br#"{"parent":{"profile":"photocatalysis+chlorination"}}"#)
        .unwrap();
    let r = Rules::parse_for(FILE, &v).unwrap();
    assert_eq!(r.profile, "photocatalysis+chlorination");
}
