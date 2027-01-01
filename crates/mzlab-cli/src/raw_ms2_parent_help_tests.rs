//! The help of `raw ms2 parent` states the ranges its error sends the reader to.

#[test]
fn the_help_states_the_ranges_of_the_parent_options() {
    let text = super::MS2_HELP;
    let least = mzlab_core::rawms2_parent::MIN_IONS;
    for said in [
        &format!("--ions LIST  {least} to 60"),
        "--alpha P     parent: 1e-12 to 1",
        "--min-rel P  parent: 0 to 100",
    ] {
        assert!(text.contains(said), "{said}");
    }
}
