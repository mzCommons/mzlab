//! `commands --find` for a mass axis that is off by a fraction of a Da and a UV trace that lags the MS: the flag and the estimate that exist
//! (`--mz-offset`, `dad delay`), the lock mass check (`raw masscal`) and the instrument log of a `.raw` (`raw log`) are among the first three answers.

use super::{search, words};

const TASKS: &[(&str, &str)] = &[
    ("mass shift", "trace xic"),
    ("mass calibration", "trace xic"),
    ("mass shift", "features"),
    ("calibrate m/z of the feature table", "features"),
    ("wrong mass in the xic, the peak is shifted", "trace xic"),
    ("mass shift in raw xic", "raw xic"),
    ("time offset between uv and ms", "dad delay"),
    ("apply the uv detector delay at conversion", "file convert"),
    ("convert to mzml with the dad delay applied", "file convert"),
    ("lock mass", "raw masscal"),
    ("mass calibration", "raw masscal"),
    (
        "check the mass calibration of a file on the background ions",
        "raw masscal",
    ),
    ("instrument log", "raw log"),
    ("instrument events", "raw events"),
    (
        "warnings and errors of the instrument during the run",
        "raw events",
    ),
    ("pressure trace", "raw log"),
    ("spray voltage over the run of a raw file", "raw log"),
];

#[test]
fn a_mass_shift_or_a_uv_lag_finds_the_flag_and_the_estimate_among_the_first_three() {
    for (task, want) in TASKS {
        let got: Vec<String> = search(&words(task))
            .into_iter()
            .take(3)
            .map(|(it, _, _)| it.name)
            .collect();
        assert!(
            got.iter().any(|g| g == want),
            "{task:?}: {want} not in {got:?}"
        );
    }
}

/// An RT drift between files of one trace finds `trace xic` (its `--rt-ref`) among the first three answers.
#[test]
fn an_rt_drift_of_a_trace_finds_trace_xic_and_its_reference() {
    for task in [
        "rt drift of the xic between files",
        "align the traces of files on an internal reference",
    ] {
        let got: Vec<String> = search(&words(task))
            .into_iter()
            .take(3)
            .map(|(it, _, _)| it.name)
            .collect();
        assert!(got.iter().any(|g| g == "trace xic"), "{task:?}: {got:?}");
    }
    let help = crate::execute(&["trace".into(), "xic".into(), "--help".into()]);
    assert!(String::from_utf8(help.stdout)
        .unwrap()
        .contains("--rt-ref MZ@RT[:S]"));
}

/// Fixed windows on a drifting run find `peak table` (its `--rt-ref`) among the first three answers.
#[test]
fn fixed_windows_on_a_drifting_run_find_peak_table_and_its_reference() {
    for task in [
        "move the fixed windows by an internal reference rt drift",
        "peak table windows retention time shift internal reference",
    ] {
        let got: Vec<String> = search(&words(task))
            .into_iter()
            .take(3)
            .map(|(it, _, _)| it.name)
            .collect();
        assert!(got.iter().any(|g| g == "peak table"), "{task:?}: {got:?}");
    }
    let help = crate::execute(&["peak".into(), "table".into(), "--help".into()]);
    assert!(String::from_utf8(help.stdout)
        .unwrap()
        .contains("--rt-ref MZ@RT[:S]"));
}

/// An RT drift between the files of a feature table finds `features` (its `--rt-ref`) or the Flow step `features.align` (`rt_ref`) among the first three.
#[test]
fn an_rt_drift_of_a_feature_table_finds_the_alignment_reference() {
    for task in [
        "rt drift between files in the feature table",
        "align the feature table on an internal reference",
        "retention shift of the features between batches",
    ] {
        let got: Vec<String> = search(&words(task))
            .into_iter()
            .take(3)
            .map(|(it, _, _)| it.name)
            .collect();
        assert!(
            got.iter().any(|g| g == "features" || g == "features.align"),
            "{task:?}: {got:?}"
        );
    }
    let help = crate::execute(&["features".into(), "--help".into()]);
    assert!(String::from_utf8(help.stdout)
        .unwrap()
        .contains("--rt-ref MZ@RT[:S]"));
}
