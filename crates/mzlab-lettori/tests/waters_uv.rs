#![cfg(feature = "waters")]
//! A MassLynx folder of a Q-TOF with a diode array: MSe low and high energy, lock mass and the UV function. The UV spectra are the matrix of the detector, never
//! mass spectra nor damaged scans. Invented values; `tools/waters_sintetico.py` (`write_uv`) writes the same folder for the parity test.

mod common_waters;

use common_waters::{file_set, function_record, idx_row, word_int, word_mz};
use mzlab_core::readers::{Limits, Reader};

const SCANS: u32 = 4;
const UV_SCANS: u32 = 10;
const WAVELENGTHS: u32 = 5;

/// A UV record: the absorbance, then the wavelength with the power of 4 of the absorbance in the low nibble of its first byte.
fn uv_record(nm: f64, counts: i16, power: u8) -> [u8; 6] {
    let e = nm.log2().floor() as i32 + 1;
    let m = ((nm / 2f64.powi(e) * f64::from(1u32 << 24)).round() as u32).to_le_bytes();
    let c = counts.to_le_bytes();
    [c[0], c[1], (e as u8) << 4 | power, m[0], m[1], m[2]]
}

/// Counts and power of 4 of wavelength `j` in UV scan `k`: negative on the first ones, scaled on the last.
fn absorbance(k: u32, j: u32) -> (i16, u8) {
    match j {
        0 => (-120 - k as i16, 0),
        4 => (3000 + k as i16, 2),
        _ => (100 * j as i16 + k as i16, 0),
    }
}

fn counts(k: u32, j: u32) -> f64 {
    let (c, p) = absorbance(k, j);
    f64::from(c) * 4f64.powi(i32::from(p))
}

fn folder() -> Vec<(String, Vec<u8>)> {
    let mut functions = Vec::new();
    for below in [0x35, 0x35, 0xb5] {
        functions.extend(function_record(0x32, below, 0.3, &[(100.0, 1200.0, 0.0)]));
    }
    functions.extend(function_record(0x0C, 0x24, 0.0, &[(210.0, 214.0, 0.0)]));
    let mut files = vec![("_FUNCTNS.INF".to_string(), functions)];
    for f in 1..=3u32 {
        let (mut dat, mut idx) = (Vec::new(), Vec::new());
        for k in 0..SCANS {
            idx.extend(idx_row(
                dat.len() as u32,
                2,
                3000.0,
                0.1 * (k + 1) as f32 + 0.01 * f as f32,
            ));
            for (mz, i) in [(150.25 + f64::from(f), 1000), (300.5, 2000)] {
                dat.extend(word_int(i).to_le_bytes());
                dat.extend(word_mz(mz).to_le_bytes());
            }
        }
        files.push((format!("_FUNC{f:03}.DAT"), dat));
        files.push((format!("_FUNC{f:03}.IDX"), idx));
    }
    let (mut dat, mut idx) = (Vec::new(), Vec::new());
    for k in 0..UV_SCANS {
        let tic: f64 = (0..WAVELENGTHS).map(|j| counts(k, j)).sum();
        idx.extend(idx_row(
            dat.len() as u32,
            WAVELENGTHS,
            tic as f32,
            0.05 * k as f32,
        ));
        for j in 0..WAVELENGTHS {
            let (c, p) = absorbance(k, j);
            dat.extend(uv_record(210.0 + f64::from(j), c, p));
        }
    }
    files.push(("_FUNC004.DAT".into(), dat));
    files.push(("_FUNC004.IDX".into(), idx));
    let header = "$$ Acquired Name: UV_001\r\n$$ Instrument: XEVO-G2QTOF#SYN0002\r\n\
$$ Cal Function 1: 0,1,T1\r\n$$ Cal Function 2: 0,1,T1\r\n$$ Cal Function 3: 0,1,T1\r\n";
    files.push(("_HEADER.TXT".into(), header.into()));
    // one analog trace: the band at 212 nm, in millionths of AU
    let mut list = vec![0u8; 128 + 85];
    let text = b"(1) PDA Ch1 212nm@1.2nm\0$CC$,1000000.000000,3,0,1,AU";
    list[132..132 + text.len()].copy_from_slice(text);
    let mut trace = vec![0u8; 128];
    for k in 0..UV_SCANS {
        trace.extend((0.05 * k as f32).to_le_bytes());
        trace.extend((counts(k, 2) as f32).to_le_bytes());
    }
    files.push(("_CHROMS.INF".into(), list));
    files.push(("_CHRO001.DAT".into(), trace));
    files
}

fn open(files: Vec<(String, Vec<u8>)>) -> Box<dyn Reader> {
    mzlab_lettori::open_bare(file_set(files), &Limits::desktop()).unwrap()
}

fn without_uv() -> Vec<(String, Vec<u8>)> {
    let mut files = folder();
    files.retain(|(n, _)| !n.starts_with("_FUNC004"));
    files[0].1.truncate(3 * 416);
    files
}

#[test]
fn a_diode_array_is_neither_ms1_nor_ms2_nor_damage() {
    let mut l = open(folder());
    let rows = l.index(0).unwrap().to_vec();
    assert_eq!(rows.len(), 3 * SCANS as usize);
    assert!(rows.iter().all(|r| !r.id.starts_with("function=4")));
    let levels = |f: &str| -> Vec<u8> {
        let own = rows.iter().filter(|r| r.id.starts_with(f));
        own.map(|r| r.livello).collect()
    };
    assert_eq!(levels("function=1"), [1; SCANS as usize]);
    assert_eq!(levels("function=2"), [2; SCANS as usize]);
    assert_eq!(l.missing(0), 0);
    // the mass spectra are those of the folder without the detector
    let bare = open(without_uv()).index(0).unwrap().to_vec();
    let key = |v: &[mzlab_core::readers::ScanEntry]| -> Vec<_> {
        v.iter()
            .map(|r| (r.id.clone(), r.livello, r.filtro.clone()))
            .collect()
    };
    assert_eq!(key(&rows), key(&bare));
    let tic = l.chromatogram(0, "TIC").unwrap();
    assert_eq!(tic.time.len(), 2 * SCANS as usize);
    assert!(tic.intensity.iter().all(|&y| y == 3000.0));
}

#[test]
fn the_matrix_has_the_wavelengths_and_the_absorbances_in_mau() {
    let mut l = open(folder());
    let d = l.dad_data(0).unwrap().unwrap();
    assert_eq!(
        (d.points(), d.channels()),
        (UV_SCANS as usize, WAVELENGTHS as usize)
    );
    for (j, nm) in d.wavelengths_nm.iter().enumerate() {
        assert!((nm - 210.0 - j as f64).abs() < 1e-4);
    }
    for k in 0..UV_SCANS {
        for (j, y) in d.spectrum_at(k as usize).unwrap().iter().enumerate() {
            assert!((f64::from(*y) - counts(k, j as u32) / 1000.0).abs() < 1e-4);
        }
    }
    let total = l.chromatogram(0, "DAD TWC").unwrap();
    assert_eq!((total.unit.as_str(), &total.intensity), ("mAU", &d.twc_mau));
    for view in [
        l.dad_map(0),
        l.dad_spectrum(0, 0.1, 0.1),
        l.dad_wavelength(0, 211.0, 213.0),
    ] {
        assert!(view.unwrap().is_some());
    }
    // the trace the instrument wrote of one band is the matrix at that wavelength, in AU
    let t = l.chromatogram(0, "(1) PDA Ch1 212nm@1.2nm").unwrap();
    assert_eq!(t.unit, "AU");
    for (k, y) in t.intensity.iter().enumerate() {
        let mau = f64::from(d.spectrum_at(k).unwrap()[2]);
        assert!((y * 1000.0 - mau).abs() < 1e-4, "{y} AU, {mau} mAU");
    }
    assert!(open(without_uv()).dad_data(0).unwrap().is_none());
}

#[test]
fn a_damaged_or_unknown_uv_function_is_counted_and_the_rest_is_read() {
    // a wavelength out of its place in scan 3
    let mut files = folder();
    let dat = &mut files
        .iter_mut()
        .find(|(n, _)| n == "_FUNC004.DAT")
        .unwrap()
        .1;
    let at = (3 * WAVELENGTHS * 6 + 6) as usize;
    dat[at..at + 6].copy_from_slice(&uv_record(400.0, 1, 0));
    let mut l = open(files);
    assert_eq!(l.missing(0), 1);
    assert_eq!(
        l.dad_data(0).unwrap().unwrap().points(),
        UV_SCANS as usize - 1
    );
    assert_eq!(l.index(0).unwrap().len(), 3 * SCANS as usize);
    // records of a width not decoded: named and counted, never read as masses
    let mut files = folder();
    let dat = &mut files
        .iter_mut()
        .find(|(n, _)| n == "_FUNC004.DAT")
        .unwrap()
        .1;
    *dat = vec![0; (UV_SCANS * WAVELENGTHS * 8) as usize];
    let idx = &mut files
        .iter_mut()
        .find(|(n, _)| n == "_FUNC004.IDX")
        .unwrap()
        .1;
    for k in 0..UV_SCANS {
        let at = (k * 22) as usize;
        idx[at..at + 4].copy_from_slice(&(k * WAVELENGTHS * 8).to_le_bytes());
    }
    let mut l = open(files);
    assert_eq!(l.missing(0), UV_SCANS as usize);
    assert!(l.dad_data(0).unwrap().is_none());
    assert!(l.method(0).unwrap().contains("function 4: record width"));
}

#[test]
fn a_quadrupole_tof_says_its_analyzer() {
    let h = open(folder()).mzml_header(0).unwrap().unwrap();
    assert!(h.components.iter().any(|c| c.1 == "MS:1000084"));
    let mut files = folder();
    let text = &mut files
        .iter_mut()
        .find(|(n, _)| n == "_HEADER.TXT")
        .unwrap()
        .1;
    *text = String::from_utf8_lossy(text)
        .replace("XEVO-G2QTOF", "XEVO-TQXS")
        .into();
    assert!(open(files)
        .mzml_header(0)
        .unwrap()
        .unwrap()
        .components
        .is_empty());
}

/// A run with no title and no telling model (an LCT, a UNIFI export) says it by the type of its functions; an LCT has no quadrupole.
#[test]
fn a_time_of_flight_without_a_name_says_its_analyzer() {
    for (model, want) in [
        ("LCT Premier", &["MS:1000084"][..]),
        ("", &["MS:1000081", "MS:1000084"]),
    ] {
        let mut files = folder();
        files.retain(|(n, _)| n != "_extern.inf");
        let text = files.iter_mut().find(|(n, _)| n == "_HEADER.TXT").unwrap();
        text.1 = String::from_utf8_lossy(&text.1)
            .replace("XEVO-G2QTOF#SYN0002", model)
            .into();
        let h = open(files).mzml_header(0).unwrap().unwrap();
        let got: Vec<&str> = h.components.iter().map(|c| c.1.as_str()).collect();
        assert_eq!(got, want, "{model}");
    }
}

/// The energy of the high-energy function is in the scan table, the same from the folder (app, CLI) and from the mzML it writes (site), and in no
/// scan of the low one or of the lock mass; the scan has no precursor and no window, because none was isolated.
#[test]
fn an_mse_scan_carries_its_energy_and_no_precursor() {
    use mzlab_core::idxread::Index;
    use mzlab_core::{mzidx, readers_mzml, upload};
    let mut files = folder();
    let method = (1..=3)
        .map(|f| {
            let ev = [6.0, 25.0, 6.0][f - 1];
            format!("Function Parameters - Function {f} - TOF PARENT FUNCTION\r\nCollision Energy (eV)\t\t\t{ev:.1}\r\n")
        })
        .collect::<String>();
    files.push(("_extern.inf".into(), method.into_bytes()));
    let mut set = file_set(files);
    let members = upload::impronte(&mut set).unwrap();
    let mut l = mzlab_lettori::open(set, &Limits::desktop()).unwrap();
    let mzml = readers_mzml::write(&mut *l, 0, Vec::new(), &mut |_, _| {}).unwrap();
    let text = String::from_utf8_lossy(&mzml);
    assert_eq!(
        text.matches("<precursor><activation>").count(),
        SCANS as usize
    );
    assert!(!text.contains("<isolationWindow>") && !text.contains("<selectedIon>"));
    let pa = upload::prepare(&mut mzml.clone(), mzml.len() as u64, "mse.mzML").unwrap();
    let (a, _) = mzidx::build_mzml_to_vec(&pa.table, &mzml, mzidx::DEFAULT_BUDGET).unwrap();
    let pb = upload::prepare_reader(&mut *l, 0, &members, "mse.mzML").unwrap();
    let mut b = std::io::Cursor::new(Vec::new());
    mzidx::build_reader(&pb.table, &mut *l, 0, &mut b, mzidx::DEFAULT_BUDGET).unwrap();
    for bytes in [a, b.into_inner()] {
        let n = bytes.len() as u64;
        let idx = Index::open(bytes, n).unwrap();
        let of = |level: u8| idx.scans.iter().filter(move |s| s.level == level);
        assert_eq!(of(2).count(), SCANS as usize);
        assert!(of(2).all(|s| s.collision_energy == Some(25.0) && s.precursor.is_none()));
        assert!(of(1).all(|s| s.collision_energy.is_none()));
        assert_eq!(
            idx.scans
                .iter()
                .filter(|s| s.wide_window().is_some())
                .count(),
            0
        );
    }
}

/// A function that scans is a segment with its kind and its range: no transition is read from its channel records, and the UV range is no m/z.
#[test]
fn a_scanning_function_is_no_transition_in_the_method() {
    let mut l = open(folder());
    let method = l.method(0).unwrap();
    common_waters::check_schema(&method, "UV folder");
    let items = r#"{"schema":"items/1","items":[]}"#;
    let text = mzlab_core::filemethod::document(None, Some(&method), items).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    let rows: Vec<_> = doc["segments"].as_array().unwrap().iter().collect();
    let of = |k: &str| rows.iter().map(|r| r[k].clone()).collect::<Vec<_>>();
    assert_eq!(of("scan"), ["MS", "MS2", "lock mass", "DAD"]);
    assert_eq!(
        of("ms_level"),
        [1.into(), 2.into(), 1.into(), serde_json::Value::Null]
    );
    assert!(rows
        .iter()
        .all(|r| r["precursor_mz"].is_null() && r["q3_mz"].is_null()));
    assert_eq!(rows[0]["mz_range"], serde_json::json!([100, 1200]));
    assert!(rows[3]["mz_range"].is_null());
}
