use super::role_and_time;
use mzlab_core::samples::Sample;

fn row(kind: &str, phase: &str, light: Option<f64>) -> Option<Sample> {
    let mut s = Sample::new("a.mzML", "", 0);
    s.kind = kind.into();
    s.phase = phase.into();
    s.phase_confirmed = !phase.is_empty();
    s.irradiation_time = light;
    s.irradiation_time_unit = "h".into();
    s.time_min = Some(90.0);
    Some(s)
}

fn read(rows: &[Option<Sample>], i: usize) -> (String, Option<f64>) {
    let s = rows[i].as_ref().unwrap();
    role_and_time(rows, s, &s.kind, s.time_min)
}

fn pair(role: &str, time: Option<f64>) -> (String, Option<f64>) {
    (role.to_string(), time)
}

#[test]
fn the_light_series_reads_its_own_clock_and_leaves_the_dark_part_out() {
    let rows = [
        row("sample", "light", Some(0.5)),
        row("sample", "adsorption", None),
        row("sample", "parallel_dark", None),
        row("sample", "adsorbed", Some(0.0)),
        row("sample", "", None),
    ];
    assert_eq!(read(&rows, 0), pair("sample", Some(30.0)));
    assert_eq!(read(&rows, 1), pair("other", None));
    assert_eq!(read(&rows, 2), pair("dark", Some(90.0)));
    assert_eq!(read(&rows, 3), pair("t0", Some(0.0)));
    assert_eq!(read(&rows, 4), pair("sample", Some(90.0)));
}

#[test]
fn a_light_zero_of_its_own_wins_over_the_end_of_adsorption() {
    let rows = [
        row("sample", "adsorbed", Some(0.0)),
        row("sample", "light", Some(0.0)),
    ];
    assert_eq!(read(&rows, 0), pair("other", None));
    assert_eq!(read(&rows, 1), pair("sample", Some(0.0)));
}

#[test]
fn the_phase_of_a_saved_document_reaches_the_table_row() {
    let saved = mzlab_core::samples::to_json(&[row("sample", "light", Some(1.0)).unwrap()]);
    let rows: Vec<_> = crate::samples::from_json(saved.as_bytes())
        .unwrap()
        .into_iter()
        .map(Some)
        .collect();
    let full = super::full_rows(saved.as_bytes(), &rows).unwrap();
    assert_eq!(full[0].as_ref().map(|s| s.phase.as_str()), Some("light"));
}
