//! `features.ms2_link` and the edges of the peak: a scan inside them belongs to the row however far the apex is, and of two rows with one m/z the peak that
//! holds the scan wins. Invented values.

use mzlab_core::error::Result;
use mzlab_core::idxread::ReadAt;
use mzlab_core::json::{parse, Value};
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::upload::prepare;
use mzlab_feat::ms2links::link_text;
use mzlab_feat::store::{write_table_like, Origin};
use mzlab_feat::table::{Aligned, RowQ, CELL_DETECTED};

const MZ: f64 = 300.1;

/// A survey scan at 1 min and an MS2 of `pick` at each time (scans 2, 3, ...).
fn index(filter: &str, pick: f64, times: &[f64]) -> Vec<u8> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(times.len() + 1).unwrap();
    for (k, rt) in std::iter::once(&1.0).chain(times).enumerate() {
        let s = Spectrum {
            index: k,
            id: format!("scan={}", k + 1),
            level: if k == 0 { 1 } else { 2 },
            rt: *rt,
            polarity: 1,
            filter: filter.into(),
            precursor: (k > 0).then_some(pick),
            mz: vec![150.0, MZ],
            intensity: vec![1e5, 1e6],
            ..Default::default()
        };
        w.spectrum(&s).unwrap();
    }
    w.close_spectra().unwrap();
    let bytes = w.finish().unwrap();
    let p = prepare(&mut bytes.clone(), bytes.len() as u64, "dda").unwrap();
    build_mzml_to_vec(&p.table, &bytes, 64 << 20).unwrap().0
}

/// Rows of (m/z, RT, first and last minute of the peak).
fn table(rows: &[(f64, f64, f32, f32)]) -> Vec<u8> {
    let mut t = Aligned::with_capacity(rows.len(), 1);
    for &(mz, rt, rt_lo, rt_hi) in rows {
        t.mz.push(mz);
        t.rt.push(rt);
        t.area.push(1e5);
        t.height.push(1e4);
        t.apex_rt.push(rt as f32);
        t.width.push(rt_hi - rt_lo);
        t.state.push(CELL_DETECTED);
        t.meta.push(&RowQ {
            rt_lo,
            rt_hi,
            ..RowQ::NONE
        });
    }
    let o = Origin {
        inputs: vec![("dda.mzML".into(), "00".repeat(32))],
        ..Origin::default()
    };
    write_table_like(&t, "detect: polarity: None", &o)
}

/// (row, scans) of every link.
fn links(
    times: &[f64],
    rows: &[(f64, f64, f32, f32)],
    decisions: Option<&str>,
) -> Vec<(i64, Vec<i64>)> {
    links_of(index("", MZ, times), rows, decisions, "{}").0
}

/// `links` of an index with the parameters `params`, and the window of the file with its unit.
fn links_of(
    bytes: Vec<u8>,
    rows: &[(f64, f64, f32, f32)],
    decisions: Option<&str>,
    params: &str,
) -> (Vec<(i64, Vec<i64>)>, String) {
    let size = bytes.len() as u64;
    let mut open =
        |_: usize| -> Result<(Box<dyn ReadAt>, u64)> { Ok((Box::new(bytes.clone()), size)) };
    let names = ["dda.mzML".to_string()];
    let params = parse(params.as_bytes()).unwrap();
    let text = link_text(
        &names,
        &mut open,
        &table(rows),
        decisions.map(str::as_bytes),
        &params,
    )
    .unwrap();
    let v = parse(text.as_bytes()).unwrap();
    let int = |x: &Value| x.f64().unwrap() as i64;
    let of = |l: &Value| {
        let scans = l.get("scans").unwrap().arr().iter().map(int).collect();
        (int(l.get("row").unwrap()), scans)
    };
    let f = &v.get("files").unwrap().arr()[0];
    let window = format!(
        "{} {}",
        f.get("tol").unwrap().f64().unwrap(),
        f.get("tol_unit").unwrap().str().unwrap()
    );
    (
        v.get("links").unwrap().arr().iter().map(of).collect(),
        window,
    )
}

/// A time-of-flight instrument writes the ion it picked before the last calibration.
#[test]
fn a_time_of_flight_file_links_a_pick_that_is_off() {
    let rows = [(MZ, 5.0, 4.9, 5.1), (MZ + 0.05, 5.0, 4.9, 5.1)];
    let run = |filter: &str, params: &str| {
        links_of(index(filter, MZ - 0.012, &[5.0]), &rows, None, params)
    };
    let tof = "TOFMS + p ESI Full ms";
    assert_eq!(run(tof, "{}"), (vec![(1, vec![2])], "0.02 Da".into()));
    assert_eq!(run(tof, r#"{"tol_ppm":10}"#), (vec![], "10 ppm".into()));
    assert_eq!(run("FTMS + p ESI Full ms", "{}"), (vec![], "6 ppm".into()));
}

#[test]
fn a_wide_peak_takes_the_scans_far_from_its_apex() {
    let wide = [(MZ, 5.0, 4.8, 6.0)];
    // 5.1 is near the apex, 5.7 on the tail; 4.85 is inside too, 4.7 and 6.1 are out of the peak and 0.2 min from the apex is passed
    assert_eq!(
        links(&[4.7, 4.85, 5.1, 5.7, 6.1], &wide, None),
        [(1, vec![3, 4, 5])]
    );
    // a narrow peak keeps the window around its apex
    assert_eq!(
        links(&[5.15, 5.3], &[(MZ, 5.0, 4.95, 5.05)], None),
        [(1, vec![2])]
    );
}

#[test]
fn of_two_isomers_the_peak_that_holds_the_scan_wins() {
    // the first row is nearer in m/z by 1 ppm, the scan is at the apex of the second
    let rows = [(MZ, 5.0, 4.95, 5.05), (MZ + 0.0003, 5.15, 5.1, 5.2)];
    assert_eq!(
        links(&[5.0, 5.15], &rows, None),
        [(1, vec![2]), (2, vec![3])]
    );
}

#[test]
fn of_two_isomers_with_overlapping_peaks_the_nearest_apex_wins() {
    for (a, b) in [(MZ, MZ + 0.0001), (MZ + 0.0001, MZ)] {
        let rows = [(a, 5.0, 4.8, 5.3), (b, 5.15, 4.9, 5.5)];
        assert_eq!(
            links(&[5.0, 5.05, 5.12, 5.2], &rows, None),
            [(1, vec![2, 3]), (2, vec![4, 5])]
        );
    }
    // another ion 5 ppm away is not an isomer: the closest m/z wins
    let rows = [(MZ, 5.0, 4.8, 5.3), (MZ + 0.0015, 5.15, 4.9, 5.5)];
    let bytes = index("FTMS + p ESI Full ms", MZ, &[5.2]);
    assert_eq!(links_of(bytes, &rows, None, "{}").0, [(1, vec![2])]);
}

#[test]
fn a_link_of_the_user_without_a_time_reaches_the_same_scans() {
    let d = |rt: &str| {
        format!(
            r#"{{"decisions":[{{"op":"link","row":1,"file":"dda.mzML","precursor":{MZ},"ce":null,"rt":{rt},"actor":"user","note":""}}]}}"#
        )
    };
    let wide = [(MZ, 5.0, 4.8, 6.0)];
    assert_eq!(
        links(&[5.1, 5.7], &wide, Some(&d("null"))),
        [(1, vec![2, 3])]
    );
    // with a time the user takes the scan there; the other one stays an automatic link
    let near = links(&[5.1, 5.7], &wide, Some(&d("5.7")));
    assert_eq!(near, [(1, vec![2]), (1, vec![3])]);
}
