#![cfg(feature = "waters")]
//! The temperature correction a scan asks for in `_FUNCnnn.STS`: the m/z are scaled by the expansion of the flight tube since the calibration, never
//! together with the lock mass, and a run that asks without giving what it needs says so.
mod common_waters;
use common_waters::*;
use mzlab_core::readers::{Limits, Reader};

const CAL: f32 = 30.0;
const WARM: f32 = 34.0;
const COEF: f32 = 25.0;

/// `_FUNC001.STS` with the three columns, one row (asks, temperature, coefficient) per scan.
fn sts(rows: &[(u8, f32, f32)]) -> Vec<u8> {
    let columns = [
        (0x67_u16, 0_u16, 0_u16, "Use temp correction"),
        (0x68, 3, 1, "Temperature correction"),
        (0x69, 3, 5, "Temperature coefficient"),
    ];
    let mut b = vec![0u8; 32];
    b[..2].copy_from_slice(&176u16.to_le_bytes());
    b[4..6].copy_from_slice(&9u16.to_le_bytes());
    b[6..8].copy_from_slice(&3u16.to_le_bytes());
    for (code, kind, offset, name) in columns {
        let mut d = [0u8; 48];
        d[..2].copy_from_slice(&code.to_le_bytes());
        d[2..4].copy_from_slice(&kind.to_le_bytes());
        d[4..6].copy_from_slice(&offset.to_le_bytes());
        d[6..6 + name.len()].copy_from_slice(name.as_bytes());
        b.extend(d);
    }
    for &(ask, t, c) in rows {
        b.push(ask);
        b.extend(t.to_le_bytes());
        b.extend(c.to_le_bytes());
    }
    b
}

/// One function of three scans with one point at 300, 301, 302 (`mark` on its index rows); a second one, the lock spray reference 50 ppm high, if `lock`.
fn folder(mark: u8, rows: &[(u8, f32, f32)], cal: Option<f32>, lock: bool) -> Box<dyn Reader> {
    let mut inf = function_record(0x12, 0x25, 1.0, &[(100.0, 1000.0, 0.0)]);
    let (mut dat, mut idx, mut dat2, mut idx2) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (k, rt) in RT.iter().enumerate() {
        let word = (u32::from(mark) << 24) | 1;
        idx.extend(idx_row_word(dat.len() as u32, word, 900.0, *rt));
        dat.extend(word_int(900).to_le_bytes());
        dat.extend(word_mz(300.0 + k as f64).to_le_bytes());
        idx2.extend(idx_row_word(dat2.len() as u32, 0x1800_0001, 4000.0, *rt));
        dat2.extend(word_int(4000).to_le_bytes());
        dat2.extend(word_mz(556.2766 * (1.0 + 50e-6)).to_le_bytes());
    }
    let cal = cal.map_or(String::new(), |t| format!("$$ Cal Temperature: {t}\r\n"));
    let header = format!("$$ Acquired Name: WARM_001\r\n$$ Cal Function 1: 0,1,T1\r\n$$ Cal Function 2: 0,1,T1\r\n{cal}");
    let mut files = vec![
        ("_FUNC001.DAT".to_string(), dat),
        ("_FUNC001.IDX".to_string(), idx),
        ("_FUNC001.STS".to_string(), sts(rows)),
        ("_HEADER.TXT".to_string(), header.into_bytes()),
    ];
    if lock {
        inf.extend(function_record(0x12, 0xA5, 1.0, &[(100.0, 1000.0, 0.0)]));
        files.push(("_FUNC002.DAT".to_string(), dat2));
        files.push(("_FUNC002.IDX".to_string(), idx2));
    }
    files.push(("_FUNCTNS.INF".to_string(), inf));
    mzlab_lettori::open_bare(file_set(files), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key))
}

/// The m/z of the point of each scan of function 1.
fn mz(l: &mut dyn Reader) -> Vec<f64> {
    let of: Vec<usize> = l
        .index(0)
        .unwrap()
        .iter()
        .enumerate()
        .filter(|(_, v)| v.id.starts_with("function=1 "))
        .map(|(k, _)| k)
        .collect();
    of.into_iter()
        .map(|k| l.scan(0, k).unwrap().mz[0])
        .collect()
}

fn run_param(l: &mut dyn Reader) -> Option<String> {
    let h = l.mzml_header(0).unwrap().unwrap();
    h.run_params
        .into_iter()
        .find(|p| p.0 == "temperature correction")
        .map(|p| p.1)
}

/// The notices of the method document, one line each.
fn notices(l: &mut dyn Reader) -> String {
    let h = l.mzml_header(0).unwrap().unwrap();
    let doc = &h
        .run_params
        .iter()
        .find(|p| p.0 == "mzLab method/1")
        .unwrap()
        .1;
    let v: serde_json::Value = serde_json::from_str(doc).unwrap();
    let places = v["warnings"].as_array().into_iter().flatten();
    places
        .filter_map(|w| w["place"].as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn corrected(m: f64) -> f64 {
    m / (1.0 + f64::from(WARM - CAL) * f64::from(COEF) * 1e-6)
}

fn close(got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len());
    for (a, b) in got.iter().zip(want) {
        assert!((a - b).abs() < 1e-5, "{got:?} {want:?}");
    }
}

const ASKS: [(u8, f32, f32); 3] = [(1, WARM, COEF), (0, WARM, COEF), (1, WARM, COEF)];

#[test]
fn the_scans_that_ask_are_corrected_and_the_others_are_not() {
    let mut l = folder(0x18, &ASKS, Some(CAL), false);
    close(&mz(&mut *l), &[corrected(300.0), 301.0, corrected(302.0)]);
    assert_eq!(run_param(&mut *l).as_deref(), Some("applied"));
    assert!(!notices(&mut *l).contains("temperature"));
    let said = |k| {
        let mut l = folder(0x18, &ASKS, Some(CAL), false);
        let h = l.scan_header(0, k).unwrap();
        h.into_iter()
            .find(|f| f.name == "temperature correction (ppm)")
            .map(|f| f.valore.parse::<f64>().unwrap())
    };
    assert!((said(0).unwrap() + 100.0).abs() < 0.05);
    assert_eq!(said(1), None);
}

#[test]
fn a_run_that_asks_for_nothing_says_nothing() {
    let mut l = folder(0x18, &[(0, WARM, COEF); 3], None, false);
    close(&mz(&mut *l), &[300.0, 301.0, 302.0]);
    assert_eq!(run_param(&mut *l), None);
    assert!(!notices(&mut *l).contains("temperature"));
}

#[test]
fn scans_stored_calibrated_are_left_as_stored() {
    let mut l = folder(0x4C, &ASKS, Some(CAL), false);
    close(&mz(&mut *l), &[300.0, 301.0, 302.0]);
    assert_eq!(run_param(&mut *l), None);
}

#[test]
fn without_a_calibration_temperature_the_run_says_so() {
    let mut l = folder(0x18, &ASKS, None, false);
    close(&mz(&mut *l), &[300.0, 301.0, 302.0]);
    let n = notices(&mut *l);
    assert!(
        n.contains("not applied to 2 scans (no calibration temperature"),
        "{n}"
    );
    // nothing was corrected: the run must not say so
    assert_eq!(run_param(&mut *l), None);
}

#[test]
fn a_cut_or_impossible_temperature_is_counted() {
    for rows in [
        // the table ends after the first scan
        vec![(1, WARM, COEF)],
        // a temperature and a coefficient no instrument writes
        vec![(1, WARM, COEF), (1, 5000.0, COEF), (1, WARM, -3.0)],
        // a record never written
        vec![(1, WARM, COEF), (0, 0.0, 0.0), (0, 0.0, 0.0)],
    ] {
        let mut l = folder(0x18, &rows, Some(CAL), false);
        close(&mz(&mut *l), &[corrected(300.0), 301.0, 302.0]);
        let n = notices(&mut *l);
        assert!(
            n.contains("not applied to 2 scans (no usable temperature"),
            "{n}"
        );
        assert_eq!(run_param(&mut *l).as_deref(), Some("applied"));
    }
}

#[test]
fn a_run_in_which_every_request_fails_does_not_say_applied() {
    let mut l = folder(0x18, &[(1, f32::NAN, COEF); 3], Some(CAL), false);
    close(&mz(&mut *l), &[300.0, 301.0, 302.0]);
    assert!(notices(&mut *l).contains("not applied to 3 scans (no usable temperature"));
    assert_eq!(run_param(&mut *l), None);
}

#[test]
fn the_lock_mass_takes_the_expansion_out_by_itself() {
    let mut l = folder(0x18, &ASKS, Some(CAL), true);
    close(
        &mz(&mut *l),
        &[300.0, 301.0, 302.0].map(|m| m / (1.0 + 50e-6)),
    );
    assert_eq!(run_param(&mut *l), None);
    // left out on request: the temperature correction of the run stays
    let mut l = folder(0x18, &ASKS, Some(CAL), true);
    assert!(l.leave_lock_mass(0).unwrap());
    close(&mz(&mut *l), &[corrected(300.0), 301.0, corrected(302.0)]);
    assert_eq!(run_param(&mut *l).as_deref(), Some("applied"));
}
