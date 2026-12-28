use super::*;

#[test]
fn auto_and_shared_sample_readers_agree_on_controls_and_doses() {
    let names = [
        "SolventBlank01.mzML",
        "C0__run.mzML",
        "40ppm_5min.mzML",
        "PMS_40ppm/run.mzML",
        "std_40ppm_10min.mzML",
    ];
    let facts = names.map(|name| Facts {
        name: name.into(),
        ..Facts::default()
    });
    let files = facts.iter().collect::<Vec<_>>();
    let (list, decisions, _) = roles(&files);
    for (i, expected) in ["blank", "t0", "sample", "sample", "std"]
        .iter()
        .enumerate()
    {
        assert_eq!(list[i].role(), *expected, "{}", names[i]);
        assert_eq!(decisions[i].role, *expected);
        assert_eq!(samples::role_and_minutes(names[i]).0, *expected);
        assert_eq!(samples::table_kind_of_name(names[i]), *expected);
    }
    assert_eq!(list[1].time_min, Some(0.0));
    assert_eq!(list[2].time_min, Some(5.0));
    let mut notes = Vec::new();
    role_notes(&files, &decisions, &mut notes);
    for expected in [
        "reaction time, chose sample",
        "reagent, chose sample",
        "reaction time, chose std",
    ] {
        assert!(notes.iter().any(|s| s.contains(expected)), "{notes:?}");
    }
}
