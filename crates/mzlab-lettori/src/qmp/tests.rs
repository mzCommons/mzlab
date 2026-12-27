use super::*;

#[path = "fixture.rs"]
mod fixture;
use fixture::{database, record};

#[test]
fn independent_clocks_and_mass_summary() {
    let bytes = database(&[
        record(9, 1, Some(40.), 600000100, 2.),
        record(2, 7, None, 300000100, 4.),
        record(1, 1, None, 600000100, 2.),
        record(1, 1, None, 100, -1.),
    ]);
    let sample = decode(&bytes, &Limits::sito()).unwrap();
    assert_eq!(sample.lost, 0);
    assert_eq!(sample.traces.len(), 2);
    let current = &sample.traces[0];
    assert_eq!(current.q1, Some(40.));
    assert_eq!(current.time, [0., 1.]);
    assert_eq!(current.intensity, [-1., 2.]);
    assert_eq!(current.unit, "ampere");
    assert_eq!(sample.traces[1].unit, "volt");
    assert_eq!(sample.traces[1].time, [0.5]);
    assert!(jet::read(&bytes, 3).is_none());
}

#[test]
fn damaged_row_and_ambiguous_mass() {
    let mut bytes = database(&[
        record(9, 1, Some(40.), 100, 2.),
        record(1, 1, None, 100, 2.),
        record(2, 1, None, 100, 2.),
        record(3, 1, None, 100, f64::NAN),
    ]);
    let sample = decode(&bytes, &Limits::sito()).unwrap();
    assert_eq!(sample.lost, 1);
    assert_eq!(sample.traces.len(), 2);
    assert!(sample.traces.iter().all(|c| c.q1.is_none()));
    bytes[4096 + 16] = 6;
    assert_eq!(decode(&bytes, &Limits::sito()).unwrap().lost, 3);
    assert!(decode(&bytes[..8192], &Limits::sito()).is_err());
}
