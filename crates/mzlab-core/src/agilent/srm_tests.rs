use super::super::lcmethod::{LcMethod, MsTable};
use super::super::lcms::tests::visit;
use super::Srm;

#[test]
fn an_srm_trace_carries_the_polarity_of_its_visits_and_two_polarities_stay_apart() {
    let mut srm = Srm::default();
    // one transition seen in both polarities, one in a visit that does not say (code 7), one positive
    for (q1, code, t) in [
        (300.0, 0, 0.1),
        (300.0, 1, 0.2),
        (400.0, 7, 0.1),
        (500.0, 0, 0.1),
    ] {
        let r = visit(q1, code, t);
        let pol = match r.polarity {
            0 => 1,
            1 => -1,
            _ => 0,
        };
        srm.add(&r, pol, &[100.0], &[5.0], &|_| None);
    }
    let ids: Vec<String> = srm.finish(0).into_iter().map(|c| c.id).collect();
    assert_eq!(
        ids,
        [
            "SRM SIC Q1=300 Q3=100 polarity=negative",
            "SRM SIC Q1=300 Q3=100 polarity=positive",
            "SRM SIC Q1=400 Q3=100",
            "SRM SIC Q1=500 Q3=100 polarity=positive",
        ]
    );
}

#[test]
fn a_transition_whose_stored_q3_moves_a_little_stays_one_trace() {
    let mut s = Srm::default();
    // the second transition is stored as 250.348, then as 250.35; the third lies 4 thousandths from it in every visit
    for (k, q3) in [250.348, 250.348, 250.35].into_iter().enumerate() {
        let r = visit(400.0, 1, k as f64);
        s.add(&r, 1, &[100.2, q3, q3 + 0.004], &[1.0, 2.0, 3.0], &|_| None);
    }
    let v = s.finish(0);
    let got: Vec<_> = v.iter().map(|c| (c.q3, c.intensity.clone())).collect();
    assert_eq!(
        got,
        [
            (Some(100.2), vec![1.0; 3]),
            (Some(250.348), vec![2.0; 3]),
            (Some(250.352), vec![3.0; 3]),
        ]
    );
}

#[test]
fn a_damaged_q3_at_the_end_of_the_numbers_is_a_trace_and_not_a_panic() {
    let mut s = Srm::default();
    for (k, q3) in [1e300, -1e300, 1e300].into_iter().enumerate() {
        s.add(&visit(400.0, 1, k as f64), 1, &[q3], &[1.0], &|_| None);
    }
    assert_eq!(s.finish(0).len(), 2);
}

#[test]
fn a_trace_has_an_energy_only_when_all_its_visits_have_the_same() {
    let mut s = Srm::default();
    for (q1, energies) in [
        (300.0, [Some(12.0), Some(12.0), Some(12.0)]),
        (400.0, [Some(12.0), Some(18.0), Some(12.0)]),
        (500.0, [None, Some(12.0), Some(12.0)]),
        (600.0, [Some(12.0), None, Some(12.0)]),
    ] {
        for (k, ce) in energies.into_iter().enumerate() {
            s.add(&visit(q1, 1, k as f64), -1, &[100.0], &[1.0], &|_| ce);
        }
    }
    let ids: Vec<String> = s.finish(0).into_iter().map(|c| c.id).collect();
    assert_eq!(
        ids,
        [
            "SRM SIC Q1=300 Q3=100 ce=12 polarity=negative",
            "SRM SIC Q1=400 Q3=100 polarity=negative",
            "SRM SIC Q1=500 Q3=100 polarity=negative",
            "SRM SIC Q1=600 Q3=100 polarity=negative",
        ]
    );
}

#[test]
fn a_transition_takes_its_energy_from_the_method_rows_that_agree() {
    let columns = ["Prec Ion", "Prod Ion", "CE (V)", "Polarity"];
    let rows = [
        ["300.1", "100.2", "11", "Positive"],
        ["300.1", "120.2", "22", "Positive"],
        ["300.1", "120.2", "-33", "Negative"],
        ["300.1", "140.2", "14", "Positive"],
        ["300.1", "140.2", "15", "Positive"],
        ["300.1", "150.2", "", "Positive"],
    ];
    let method = LcMethod {
        tables: vec![MsTable {
            seg: 1,
            name: "Scan Segments".into(),
            columns: columns.map(String::from).to_vec(),
            rows: rows
                .iter()
                .map(|r| r.map(|c| Some(c.to_string())).to_vec())
                .collect(),
        }],
        ..LcMethod::default()
    };
    let rows = super::rows_of(&method);
    let ce = |q3, polarity| super::energy_in(&rows, 300.1, q3, polarity);
    assert_eq!(ce(100.2, 1), Some(11.0));
    // the stored Q3 moves a little; the polarity picks the row
    assert_eq!(ce(120.203, 1), Some(22.0));
    assert_eq!(ce(120.2, -1), Some(33.0));
    // a run that does not say its polarity meets both rows
    assert_eq!(ce(120.2, 0), None);
    // rows that do not agree, a row without an energy, a transition the method has not
    for q3 in [140.2, 150.2, 160.2] {
        assert_eq!(ce(q3, 1), None, "{q3}");
    }
}
