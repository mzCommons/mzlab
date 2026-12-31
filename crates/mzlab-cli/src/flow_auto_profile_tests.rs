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

/// The chromatography the user gives goes to the RT pillar (`tpe`) as parameters; a run that says nothing writes none, so its plan keeps its bytes.
#[test]
fn the_phase_column_and_gradient_reach_the_pillars_step_and_nothing_said_adds_nothing() {
    let registry = crate::flow::steps();
    let files = hr_series();
    let tpe_params = |phase: &str, column: &str, gradient: &str| {
        let opts = Options {
            tp: Some(TpRequest {
                roles_confirmed: true,
                phase: phase.into(),
                column: column.into(),
                gradient: gradient.into(),
                ..ethanol()
            }),
            ..Options::default()
        };
        let auto = compile(&files, &opts, &registry).unwrap();
        let group = &auto.groups[0];
        assert!(group.problems.is_empty(), "{:?}", group.problems);
        let step = group.plan.steps.iter().find(|s| s.id == "tpe").unwrap();
        let mut p: Vec<_> = step
            .params
            .iter()
            .map(|(k, v)| (k.clone(), mzlab_core::flow::value_text(v)))
            .collect();
        p.sort();
        p
    };
    assert!(tpe_params("", "", "").is_empty());
    assert!(tpe_params("auto", "", "").is_empty());
    let p = tpe_params("hilic", "BEH Amide", "0:95;10:50");
    let has = |k: &str, v: &str| p.contains(&(k.to_string(), format!("\"{v}\"")));
    assert!(
        has("phase", "hilic") && has("column", "BEH Amide") && has("lc_gradient", "0:95;10:50"),
        "{p:?}"
    );
}

/// The page sends the pump program of the method it already asked for (`lc_method`); a gradient typed in the dialog wins over it, and a method with no program gives none.
#[test]
fn the_method_the_page_read_gives_its_gradient_and_a_typed_one_wins() {
    use mzlab_core::flow::auto_input::tp_request;
    let method = r#""lc_method":{"lc":{"gradient":[{"t_min":0,"B_pct":80},{"t_min":15,"B_pct":0}],"eluents":[{"channel":"A","name":"Water"},{"channel":"B","name":"ACN"}]}}"#;
    let doc = |extra: &str| format!("{{\"query\":\"ethanol\",{extra}}}");
    assert_eq!(tp_request(&doc(method)).unwrap().gradient, "0:80;15:0");
    assert_eq!(
        tp_request(&doc(&format!("{method},\"lc_gradient\":\"0:5;10:95\"")))
            .unwrap()
            .gradient,
        "0:5;10:95"
    );
    assert_eq!(
        tp_request(&doc(r#""lc_method":{"lc":{"gradient":[],"eluents":[]}}"#))
            .unwrap()
            .gradient,
        ""
    );
    assert_eq!(tp_request(&doc(r#""phase":"auto""#)).unwrap().gradient, "");
}

/// The column text of the method goes to the plan as the file wrote it; a typed column wins, and a text that is not one line is not passed on.
#[test]
fn the_column_the_method_names_goes_to_the_plan_and_a_typed_one_wins() {
    use mzlab_core::flow::auto_input::tp_request;
    let method = |c: &str| format!(r#""lc_method":{{"lc":{{"gradient":[],"column":"{c}"}}}}"#);
    let doc = |extra: &str| format!("{{\"query\":\"ethanol\",{extra}}}");
    let column = |extra: &str| tp_request(&doc(extra)).unwrap().column;
    assert_eq!(column(&method(" BEH Amide 1.7 um ")), "BEH Amide 1.7 um");
    assert_eq!(
        column(&format!("{},\"column\":\"ZIC-HILIC\"", method("BEH C18"))),
        "ZIC-HILIC"
    );
    assert_eq!(column(&method("")), "");
    assert_eq!(column(&method("two\\nlines")), "");
}
