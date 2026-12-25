//! What the LC measured beside a Bruker run (`chromatography-data.sqlite`): traces with their units, the diode array, and a damaged file that never
//! stops the mass data. Every value is invented.
#![cfg(feature = "bruker")]

use common_sqlite::lc;
use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};

mod common_baf;
mod common_sqlite;

fn member(name: &str, b: Vec<u8>) -> Member {
    Member {
        name: format!("x.d/{name}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    }
}

/// The folder of a timsTOF and that of a BAF run, each with `lc` beside the mass data.
fn runs(lc: &[u8]) -> [Box<dyn Reader>; 2] {
    let baf = common_baf::every_kind().bytes();
    let tims = [
        member("analysis.tdf", common_sqlite::minimal_tdf(3)),
        member("analysis.tdf_bin", common_sqlite::block2()),
    ];
    [Vec::from(tims), vec![member("analysis.baf", baf)]].map(|mut members| {
        members.push(member("chromatography-data.sqlite", lc.to_vec()));
        mzlab_lettori::open(FileSet { members }, &Limits::desktop()).unwrap()
    })
}

#[test]
fn the_traces_of_the_lc_follow_those_of_the_mass_spectrometer() {
    for mut r in runs(&lc::file()) {
        let list = r.chromatograms(0).unwrap();
        let list: Vec<_> = list
            .iter()
            .map(|c| (c.id.as_str(), c.tipo, c.unita.as_str()))
            .collect();
        assert_eq!(
            list[2..],
            [
                ("UV 254 nm", ChromKind::Pda, "mAU"),
                ("Pressure", ChromKind::Pressure, "pascal"),
                ("Pressure #4", ChromKind::Pressure, "pascal"),
                ("Flow", ChromKind::Analog, "µL/min"),
                ("Oven", ChromKind::Analog, "°C"),
                ("Cut", ChromKind::Analog, "%"),
                ("DAD: Signal A, 250 nm", ChromKind::Pda, ""),
                ("DAD TWC", ChromKind::Pda, "mAU"),
            ]
        );
        // chunks out of turn come in the order of their times, in minutes
        let uv = r.chromatogram(0, "UV 254 nm").unwrap();
        assert_eq!(uv.index, 2);
        assert_eq!(uv.time, [0.0, 0.5, 1.0, 1.5]);
        assert_eq!(uv.intensity, [1.0, 2.0, 3.0, 4.0]);
        let second = r.chromatogram(0, "Pressure #4").unwrap();
        assert_eq!(second.intensity, [300_000.0, 400_000.0]);
        assert_eq!(r.chromatogram(0, "Flow").unwrap().time, [0.0, 0.5]);
        assert!(r.chromatogram(0, "BPC,+MS").is_err());
        // the cut chunk and the short spectrum are told, each of them once
        let l = r.losses(0).unwrap();
        assert_eq!((l.lost(), l.detectors), (0, 2));
        assert_eq!(l.cause, "warn.raw.detectorLost");
    }
}

#[test]
fn the_diode_array_is_the_optical_matrix_of_the_run() {
    for mut r in runs(&lc::file()) {
        let d = r.dad_data(0).unwrap().unwrap();
        assert_eq!(d.time_min, [0.5, 1.0]);
        assert_eq!(d.wavelengths_nm, [200.0, 201.0, 203.0]);
        assert_eq!(d.matrix_mau, [1.0, 2.0, 3.0, 4.0, 5.0, 6.5]);
        assert_eq!(d.twc_mau, [6.0, 15.5]);
        let mut out = Vec::new();
        mzlab_core::readers_mzml::write(&mut *r, 0, &mut out, &mut |_, _| {}).unwrap();
        mzlab_core::mzml_validate::check_written(&out[..]).unwrap();
        let text = String::from_utf8(out).unwrap();
        for part in ["chromatography-data.sqlite", "UV 254 nm", "Pressure #4"] {
            assert!(text.contains(part), "{part}");
        }
    }
}

#[test]
fn a_damaged_file_of_the_lc_never_stops_the_mass_data() {
    let whole = lc::file();
    let mut cut = whole.clone();
    cut.truncate(whole.len() / 2);
    for (bytes, traces) in [
        (b"no database".to_vec(), Some(2)),
        (Vec::new(), Some(2)),
        (cut, None),
    ] {
        for mut r in runs(&bytes) {
            assert!(!r.index(0).unwrap().is_empty());
            let n = r.chromatograms(0).unwrap().len();
            assert!(traces.is_none_or(|t| t == n), "{n}");
            assert!(r.losses(0).unwrap().detectors > 0);
        }
    }
}
