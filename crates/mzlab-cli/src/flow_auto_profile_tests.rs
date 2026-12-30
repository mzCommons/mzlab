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

#[test]
fn metabolism_depth_matches_explicit_settings_in_both_polarities() {
    let registry = crate::flow::steps();
    for polarity in [1, -1] {
        let mut files = hr_series();
        for file in &mut files {
            file.polarity = vec![polarity];
        }
        let plan = |profile: &str, depth: Option<u8>| {
            let mut opts = Options {
                tp: Some(TpRequest {
                    profile: profile.into(),
                    ..ethanol()
                }),
                ..Options::default()
            };
            if let Some(depth) = depth {
                opts.sets = vec![
                    format!("tpg.max_steps={depth}"),
                    format!("tpg.filter_steps={depth}"),
                ];
            }
            let auto = compile(&files, &opts, &registry).unwrap();
            assert_eq!(auto.groups.len(), 1);
            let group = &auto.groups[0];
            assert!(group.problems.is_empty(), "{:?}", group.problems);
            // The profile changes the parent file digest. Compare the generation
            // parameters independently of that input and of --set insertion order.
            let step = group.plan.steps.iter().find(|s| s.id == "tpg").unwrap();
            let mut params: Vec<_> = step
                .params
                .iter()
                .map(|(key, value)| (key.clone(), mzlab_core::flow::value_text(value)))
                .collect();
            params.sort();
            params
        };
        let metabolism = "metabolism_I_II";
        assert_eq!(plan(metabolism, None), plan("", Some(2)));
        assert_eq!(plan(metabolism, Some(1)), plan("", None));
    }
}
