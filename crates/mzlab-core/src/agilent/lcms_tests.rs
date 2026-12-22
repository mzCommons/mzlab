use super::super::lccal::{Calibration, Miss, MASS_CAL_HEAD};
use super::super::lcprofile::{lzf, run_length};

/// The points a QqQ profile block gives: its axis, with the runs of zeros cut.
fn linear_points(
    raw: &[u8],
    n: usize,
    max_x: Option<f64>,
    step: Option<f64>,
) -> (Vec<f64>, Vec<f64>) {
    let (x, y) = super::linear_axis(raw, n, max_x, step);
    super::trim_zeros(&x, &y)
}

#[test]
fn run_length_skips_and_changes_width() {
    // header 4 bytes, −first = −2 (points 0 and 1 skipped), then width 4: 7; −(1<<2|1)−1: skip 1, width 2: 300
    let mut s = vec![0u8; 4];
    s.extend((-2i32).to_le_bytes());
    s.extend(7i32.to_le_bytes());
    s.extend((!(1i32 << 2 | 1)).to_le_bytes());
    s.extend(300i16.to_le_bytes());
    let y = run_length(&s, 6).unwrap();
    assert_eq!(y, vec![0, 0, 7, 0, 300, 0]);
}

#[test]
fn lzf_literal_and_back_reference() {
    // literal run of 3 bytes, then a back reference of length 4 at distance 3
    let s = [2u8, 1, 2, 3, 2 << 5, 2];
    assert_eq!(lzf(&s, 7).unwrap(), vec![1, 2, 3, 1, 2, 3, 1]);
    assert!(lzf(&s, 9).is_err());
}

#[test]
fn calibration_uses_the_scan_coefficients_and_never_others() {
    let xml = "<DefaultCalibration DefaultCalibrationID=\"1\"><Step Number=\"1\"><CalibrationFormula>Traditional</CalibrationFormula><ValueUseFlags>0</ValueUseFlags><Values><Value Number=\"1\">0.5</Value><Value Number=\"2\">2</Value></Values></Step><Step Number=\"2\"><CalibrationFormula>Polynomial</CalibrationFormula><ValueUseFlags>1</ValueUseFlags><Values><Value Number=\"1\">0</Value><Value Number=\"2\">100</Value><Value Number=\"3\">3</Value></Values></Step></DefaultCalibration>";
    // a scan without its own coefficients (MassCalOffset 0): the default, (0.5·(10−2))² − 3·10⁰ = 16 − 3
    let c = Calibration::parse(None, Some(xml.as_bytes()));
    assert_eq!(c.mz(Some(1), None, false, 10.0), Ok(13.0));
    assert_eq!(c.mz(None, None, false, 10.0), Ok(13.0));
    // one that has them and no MSMassCal.bin, or names a calibration that is not there: no m/z
    assert_eq!(c.mz(Some(1), Some(0), true, 10.0), Err(Miss::NoRecord));
    assert_eq!(c.mz(Some(2), None, false, 10.0), Err(Miss::NoDefault));
    let mut cal = vec![0u8; MASS_CAL_HEAD];
    cal.extend(10u32.to_le_bytes());
    for v in [1.0f64, 0.0, 0.0, 100.0, 1.0] {
        cal.extend(v.to_le_bytes());
    }
    cal.extend([0u8; 40]);
    // an emptied record (all zeros)
    cal.extend([0u8; 84]);
    let c = Calibration::parse(Some(&cal), Some(xml.as_bytes()));
    assert_eq!(c.mz(Some(1), Some(0), true, 10.0), Ok(99.0));
    assert_eq!(c.mz(Some(1), Some(1), true, 10.0), Err(Miss::NoRecord));
    assert_eq!(c.mz(Some(1), Some(5), true, 10.0), Err(Miss::NoRecord));
}

#[test]
fn a_profile_of_16_million_points_does_not_fit_the_site() {
    use crate::budget::{points_fit, NATIVE_BUDGET_MB, WASM_BUDGET_MB};
    // the largest block the header may claim: 16 + 4 n bytes under 64 MB, a stored stream of 24 bytes
    let n = ((1usize << 26) - 16) / 4;
    let (site, app) = (WASM_BUDGET_MB << 20, NATIVE_BUDGET_MB << 20);
    assert_eq!(
        points_fit(n, super::PROFILE_POINT, site).unwrap_err().key,
        "error.memoryBudget"
    );
    assert!(points_fit(n, super::PROFILE_POINT, app).is_ok());
    // a profile of the size real Q-TOF scans have reads on both
    assert!(points_fit(400_000, super::PROFILE_POINT, site).is_ok());
}

fn visit(q1: f64, polarity: i32, time_min: f64) -> crate::agilent::scan::ScanRec {
    crate::agilent::scan::ScanRec {
        ordinal: 0,
        id: 1,
        method_id: 1,
        segment: 0,
        time_min,
        level: 1,
        scan_type: 256,
        tic: 0.0,
        base_mz: 0.0,
        base_value: 0.0,
        cycle: 1,
        ion_mode: 0,
        polarity,
        fragmentor: 0.0,
        collision_energy: None,
        mz_of_interest: q1,
        format: 3,
        offset: 0,
        bytes: 0,
        uncompressed: None,
        points: 1,
        max_y: 0.0,
        extra: Vec::new(),
    }
}

#[test]
fn an_srm_trace_carries_the_polarity_of_its_visits_and_two_polarities_stay_apart() {
    use super::Srm;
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
        srm.add(&r, pol, &[100.0], &[5.0]);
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
fn a_qqq_profile_runs_on_the_measured_range_and_keeps_one_zero_beside_a_peak() {
    // 11 points, the step stored with a cut mantissa; intensities 0 0 3 0 0 0 0 5 6 0 0
    let mut raw = Vec::new();
    raw.extend(100.0f32.to_le_bytes());
    raw.extend(f32::from_bits(0.1f32.to_bits() & !0xff).to_le_bytes());
    for y in [0i32, 0, 3, 0, 0, 0, 0, 5, 6, 0, 0] {
        raw.extend(y.to_le_bytes());
    }
    let (x, y) = linear_points(&raw, 11, Some(101.0), None);
    assert_eq!(y, [0.0, 3.0, 0.0, 0.0, 5.0, 6.0, 0.0]);
    let at = |i: f64| f64::from((100.0 + i * 0.1) as f32);
    assert_eq!(
        x,
        [
            at(1.0),
            at(2.0),
            at(3.0),
            at(6.0),
            at(7.0),
            at(8.0),
            at(9.0)
        ]
    );
    // no measured range: the sampling period when it is the stored step before the cut, else the stored step
    let (z, _) = linear_points(&raw, 11, None, Some(0.1));
    assert_eq!(z, x);
    for step in [None, Some(0.25), Some(f64::NAN)] {
        let (z, _) = linear_points(&raw, 11, None, step);
        assert!(z[6] < x[6] && (z[6] - 100.9).abs() < 1e-3, "{step:?}");
    }
}

/// A centroid block of 8 bytes per point: every m/z, then every intensity.
fn split_block(mz: [f32; 3], y: [[u8; 4]; 3]) -> Vec<u8> {
    mz.iter()
        .map(|v| v.to_le_bytes())
        .chain(y)
        .flatten()
        .collect()
}

#[test]
fn a_qqq_centroid_block_is_every_mz_then_every_intensity() {
    let mz = [109.25f32, 150.25, 609.5];
    let x = vec![109.25, 150.25, 609.5];
    let ints = split_block(mz, [1630i32, 7, 20].map(i32::to_le_bytes));
    let real = split_block(mz, [1630.5f32, 7.25, 0.0].map(f32::to_le_bytes));
    let (whole, part) = (vec![1630.0, 7.0, 20.0], vec![1630.5, 7.25, 0.0]);
    // the largest intensity of the record says which number the intensities are, whatever the format suggests
    for hint in [true, false] {
        assert_eq!(
            super::split_points(&ints, 3, 1630.0, hint),
            (x.clone(), whole.clone())
        );
        assert_eq!(
            super::split_points(&real, 3, 1630.5, hint),
            (x.clone(), part.clone())
        );
    }
    // a record with no largest intensity: the format decides
    assert_eq!(super::split_points(&ints, 3, 0.0, true), (x.clone(), whole));
    assert_eq!(super::split_points(&real, 3, 0.0, false), (x, part));
}

#[test]
fn a_damaged_qqq_axis_is_not_trimmed_into_an_empty_scan() {
    let mut raw = Vec::new();
    raw.extend(f32::NAN.to_le_bytes());
    raw.extend(1.0f32.to_le_bytes());
    raw.extend([0u8; 12]);
    let (x, _) = super::linear_axis(&raw, 3, None, None);
    assert!(x.iter().any(|v| !v.is_finite()));
}

#[test]
fn a_qqq_profile_block_is_a_profile_but_one_point_keeps_the_q_tof_centroid_reading() {
    use crate::agilent::AgilentD;
    let mut r = visit(0.0, 1, 1.0);
    r.format = 2;
    (r.points, r.bytes) = (5, 8 + 4 * 5);
    assert!(AgilentD::is_linear_profile(&r));
    // 12 bytes is one point of a Q-TOF centroid (f64 flight time, f32 intensity), not a one-point profile
    (r.points, r.bytes) = (1, 12);
    assert!(!AgilentD::is_linear_profile(&r));
    (r.points, r.bytes) = (5, 5 * 12);
    assert!(!AgilentD::is_linear_profile(&r));
}

#[test]
fn a_transition_whose_stored_q3_moves_a_little_stays_one_trace() {
    let mut s = super::Srm::default();
    // the second transition is stored as 250.348, then as 250.35; the third lies 4 thousandths from it in every visit
    for (k, q3) in [250.348, 250.348, 250.35].into_iter().enumerate() {
        let r = visit(400.0, 1, k as f64);
        s.add(&r, 1, &[100.2, q3, q3 + 0.004], &[1.0, 2.0, 3.0]);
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
    let mut s = super::Srm::default();
    for (k, q3) in [1e300, -1e300, 1e300].into_iter().enumerate() {
        s.add(&visit(400.0, 1, k as f64), 1, &[q3], &[1.0]);
    }
    assert_eq!(s.finish(0).len(), 2);
}
