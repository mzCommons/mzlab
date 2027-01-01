//! The one channel of many MS2 windows is named after the acquisition of the run.

use super::tests::{da, scan};

#[test]
fn many_windows_of_a_dia_run_or_of_a_precursor_list_are_not_dda() {
    // 70 windows of 10 m/z tiling the range, three cycles after a survey: DIA; 70 narrow targets apart with no survey: a precursor list
    let run = |survey: bool, step: f64, width: f64, jitter: f64| {
        let mut scans = vec![];
        for cycle in 0..6 {
            let rt = cycle as f64;
            if survey {
                scans.push(scan(1, rt, &[]));
            }
            for i in 0..70 {
                let mz = 400.0 + i as f64 * step + (i % 3) as f64 * jitter;
                let mut s = scan(2, rt + 0.01 * (i + 1) as f64, &[(mz, 30.0)]);
                s.iso = Some((mz - width / 2.0, mz + width / 2.0));
                scans.push(s);
            }
        }
        let c = da(&scans);
        let dd = c.v.iter().find(|c| c.id == "dd:2").expect("one channel");
        (
            dd.sigla,
            dd.label.clone(),
            c.experiment.proposed,
            c.experiment.reason,
        )
    };
    assert_eq!(
        run(true, 10.0, 10.0, 0.0),
        (Some("DIA"), "MS² DIA".into(), "lc-dia", "many_windows")
    );
    assert_eq!(
        run(false, 7.3, 0.7, 1.9),
        (
            Some("PRM"),
            "MS² PRM".into(),
            "lc-ms2-targeted",
            "many_targets"
        )
    );
}
