use super::*;

#[test]
fn the_set_of_reactions_is_written_in_the_parent_file_and_only_then() {
    let file = |profile: &str| parent_json(&Parent::Formula("C2H6O".into()), "", profile).unwrap();
    assert_eq!(
        file(""),
        "{\"name\":\"\",\"formula\":\"C2H6O\",\"smiles\":\"\"}\n"
    );
    assert_eq!(
        file("metabolism_I_II"),
        "{\"name\":\"\",\"formula\":\"C2H6O\",\"smiles\":\"\",\"profile\":\"metabolism_I_II\"}\n"
    );
    // the plan names the file by its hash: a group with another set of reactions is another job
    let chain = |profile: &str| {
        let req = TpRequest {
            profile: profile.into(),
            ..ethanol()
        };
        let auto = run(&hr_series(), req);
        plan_json(&auto.groups[0].plan)
    };
    assert_eq!(
        chain(""),
        plan_json(&run(&hr_series(), ethanol()).groups[0].plan)
    );
    assert_ne!(chain("metabolism_I_II"), chain(""));
}

#[test]
fn only_metabolism_generates_and_filters_two_generations() {
    for (profile, depth) in [
        ("", 1.),
        ("nitrate_photolysis", 1.),
        ("metabolism_I_II", 2.),
    ] {
        let req = TpRequest {
            profile: profile.into(),
            ..ethanol()
        };
        let auto = run(&hr_series(), req);
        let group = &auto.groups[0];
        assert!(group.problems.is_empty(), "{:?}", group.problems);
        let generate = group.plan.steps.iter().find(|s| s.id == "tpg").unwrap();
        for key in ["max_steps", "filter_steps"] {
            let value = generate
                .params
                .iter()
                .find(|(k, _)| k == key)
                .and_then(|(_, v)| v.f64());
            assert_eq!(value, Some(depth), "{profile} {key}");
        }
    }
}
