//! A transition a method repeats in more than one time segment (invented ions), as a Thermo file converted by msconvert has it: one id for all its traces.

use super::*;

/// A Thermo method with time segments gives two traces the same id in msconvert's mzML: each keeps its own points, and the sign of the id its polarity.
#[test]
fn two_traces_with_one_id_are_two_channels_with_their_own_points() {
    use mzlab_core::mzml::{ChromKind, Chromatogram};
    use mzlab_core::mzmlwrite::{Header, MzmlWriter};
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_chromatograms(2).unwrap();
    for (from, y) in [(0.0, 7.0), (5.0, 9.0)] {
        w.chromatogram(&Chromatogram {
            index: 0,
            id: "- SRM SIC 300.5,150.5".into(),
            kind: ChromKind::Srm,
            q1: Some(300.5),
            q3: Some(150.5),
            unit: String::new(),
            time: vec![from, from + 0.1],
            intensity: vec![1.0, y],
        })
        .unwrap();
    }
    let c = traces::channels(&w.finish().unwrap()).unwrap();
    let got: Vec<_> = c.iter().map(|c| (c.polarity, c.t[0], c.y[1])).collect();
    assert_eq!(got, [(Some(-1), 0.0, 7.0), (Some(-1), 5.0, 9.0)]);
}

/// The same transition in two time segments: a row is read in the segment that holds its RT, not in the first of the file.
#[test]
fn a_row_is_read_in_the_time_segment_of_its_rt() {
    let segment = |from: f64, height: f64| Channel {
        q1: 300.5,
        q3: Some(150.5),
        polarity: Some(-1),
        t: (0..200).map(|k| from + k as f64 * 0.01).collect(),
        y: (0..200)
            .map(|k| 10.0 + (k % 3) as f64 + height * (-((k as f64 - 100.0) / 8.0).powi(2)).exp())
            .collect(),
    };
    let s = vec![(
        "a".to_string(),
        vec![segment(0.0, 5000.0), segment(5.0, 9000.0)],
    )];
    let table = "name,q1,q3,polarity,rt,rt_window\nearly,300.5,150.5,-,1.0,0.5\nlate,300.5,150.5,-,6.0,0.5\n";
    let t = channels_text(
        &[(
            "output".to_string(),
            mzlab_core::json::Value::Str("peaks".into()),
        )],
        table,
        &s,
    )
    .unwrap();
    assert_eq!(t.lines().filter(|l| l.contains(",ok")).count(), 2, "{t}");
}
