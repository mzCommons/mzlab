use super::{Ladder, Member, Method};

fn member(carbons: u32, rt: f64) -> Member {
    Member {
        carbons,
        rt,
        molecular_ion: true,
    }
}

fn ladder(method: Method, t0: Option<f64>) -> Ladder {
    let m = vec![member(10, 5.0), member(11, 7.0), member(13, 10.0)];
    Ladder::new(method, t0, m).unwrap()
}

#[test]
fn linear_index_between_members_and_over_a_gap() {
    let l = ladder(Method::Linear, None);
    assert_eq!(l.index_at(5.0), Some(1000.0));
    assert_eq!(l.index_at(6.0), Some(1050.0));
    // C11 to C13: 200 units over the gap
    assert_eq!(l.index_at(8.5), Some(1200.0));
    assert_eq!(l.index_at(10.0), Some(1300.0));
    assert_eq!(l.index_at(4.99), None);
    assert_eq!(l.index_at(10.01), None);
    assert_eq!(l.shown_at(6.001), Some(1050.0));
}

#[test]
fn kovats_index_is_linear_in_the_log_of_the_adjusted_time() {
    let l = ladder(Method::Log, Some(1.0));
    // t' = 4 and 6: the geometric mean lies half way
    let mid = 1.0 + (4.0f64 * 6.0).sqrt();
    assert!((l.index_at(mid).unwrap() - 1050.0).abs() < 1e-9);
    assert!(l.index_at(6.0).unwrap() > 1050.0);
}

#[test]
fn a_series_that_does_not_rise_and_a_late_dead_time_are_refused() {
    let e = Ladder::new(Method::Linear, None, vec![member(10, 5.0), member(11, 5.0)]);
    assert_eq!(e.unwrap_err().key, "err.ri.ladder");
    let e = Ladder::new(Method::Linear, None, vec![member(10, 5.0)]);
    assert_eq!(e.unwrap_err().key, "err.ri.ladder");
    for t0 in [None, Some(5.0), Some(-1.0)] {
        let m = vec![member(10, 5.0), member(11, 7.0)];
        assert_eq!(
            Ladder::new(Method::Log, t0, m).unwrap_err().key,
            "err.ri.t0"
        );
    }
}

#[test]
fn the_document_reads_back_and_may_be_edited() {
    let l = ladder(Method::Log, Some(1.0));
    let mut o = crate::json::Out::default();
    o.raw("{\"schema\":\"ri-ladder/1\",\"left_out\":[],");
    l.write_members(&mut o);
    o.raw("}");
    assert_eq!(Ladder::parse(o.0.as_bytes()).unwrap(), l);
    let hand = br#"{"schema":"ri-ladder/1","members":[{"carbons":8,"rt_min":2},{"carbons":9,"rt_min":3.5}]}"#;
    let l = Ladder::parse(hand).unwrap();
    assert_eq!((l.method, l.index_at(2.75)), (Method::Linear, Some(850.0)));
    for bad in [
        &b"x"[..],
        br#"{"schema":"spectrum/1"}"#,
        br#"{"schema":"ri-ladder/1","members":[{"carbons":8.5,"rt_min":2},{"carbons":9,"rt_min":3}]}"#,
        br#"{"schema":"ri-ladder/1","members":[{"rt_min":2},{"carbons":9,"rt_min":3}]}"#,
    ] {
        assert_eq!(Ladder::parse(bad).unwrap_err().key, "err.ri.ladder");
    }
}

#[test]
fn a_row_without_a_peak_gets_no_index() {
    let m = vec![member(10, 5.0), member(11, 7.0)];
    let l = Ladder::new(Method::Linear, None, m).unwrap();
    let csv = "apex_rt_min,area,origin\n6,120,applied\n6,0,applied\n6,35,no_peak\n";
    assert_eq!(
        l.column_text(csv).unwrap(),
        "apex_rt_min,area,origin,ri\n6,120,applied,1050\n6,0,applied,\n6,35,no_peak,\n"
    );
}
