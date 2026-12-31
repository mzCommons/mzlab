//! SIC per SIM ion: built from the SIM scans of a synthetic `.D`; the mzML of the registry writes the TIC and the scans.

#![allow(clippy::disallowed_methods)] // tests compare against the standard sorts

mod agilent_synth;
mod conv_help;

use agilent_synth::*;
use mzlab_core::agilent::{AgilentD, Files};
use mzlab_core::mzml;
use mzlab_core::readers::FileSet;

#[test]
fn sim_scans_give_one_sic_per_ion_and_it_is_written() {
    let sim = |t: f64, k: f64| {
        Scan {
            kind: 2,
            pts: vec![(57.0, 10.0 * k), (71.001, 20.0 * k)],
            ..sample().remove(0)
        }
        .at(t)
    };
    let scans: Vec<Scan> = vec![sim(1.0, 1.0), sim(1.1, 2.0), sim(1.2, 3.0)];
    let (idx, peak) = encode(&scans);
    let files = Files {
        ms_scan: &idx,
        ms_peak_len: peak.len() as u64,
        ..Default::default()
    };
    let d = AgilentD::open("x.D", &files).unwrap();
    let run = d.run(&mut peak.clone()).unwrap();
    let sic: Vec<_> = run
        .chromatograms
        .iter()
        .filter(|c| c.kind == mzml::ChromKind::Sic)
        .collect();
    assert_eq!(
        sic.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        ["SIC 57.00", "SIC 71.00"]
    );
    assert_eq!(
        (sic[0].intensity.clone(), sic[1].time.len()),
        (vec![10.0, 20.0, 30.0], 3)
    );
    let out = conv_help::mzml(FileSet {
        members: vec![
            conv_help::member("x.D/AcqData/MSScan.bin", &idx),
            conv_help::member("x.D/AcqData/MSPeak.bin", &peak),
        ],
    });
    // through the registry the SICs are the ones of the SIM groups of the method: this folder has none, the TIC and the scans are written
    let back = mzml::read(&out[..]).unwrap();
    assert_eq!(back.spectra.len(), 3);
    assert!(back
        .chromatograms
        .iter()
        .any(|c| c.kind == mzml::ChromKind::Tic));
}

#[test]
fn a_triple_quad_sim_run_writes_one_trace_per_set_ion() {
    // one point per scan at a moving m/z; the set ion of the records (300) names the trace
    let (mut records, mut peak) = (Vec::new(), vec![0u8; 68]);
    for k in 0..3 {
        records.push(lc::record(k + 1, 2, 3, peak.len() as i64, 8, 1, 8));
        peak.extend((299.96f32 + k as f32 * 0.02).to_le_bytes());
        peak.extend((100 * (k + 1)).to_le_bytes());
    }
    let (idx, xsd) = (lc::index(&records), lc::xsd("DataDependentScanParamType"));
    let out = conv_help::mzml(FileSet {
        members: vec![
            conv_help::member("x.D/AcqData/MSScan.bin", &idx),
            conv_help::member("x.D/AcqData/MSScan.xsd", &xsd),
            conv_help::member("x.D/AcqData/MSPeak.bin", &peak),
        ],
    });
    let back = mzml::read(&out[..]).unwrap();
    let sim: Vec<_> = back
        .chromatograms
        .iter()
        .filter(|c| c.kind == mzml::ChromKind::Sic)
        .collect();
    assert_eq!(sim.len(), 1);
    assert_eq!(
        (sim[0].id.as_str(), sim[0].q1),
        ("SIM SIC Q1=300 polarity=positive", Some(300.0))
    );
    assert_eq!(sim[0].intensity, vec![100.0, 200.0, 300.0]);
    assert_eq!(back.spectra.len(), 3);
}

impl Scan {
    fn at(self, time: f64) -> Scan {
        Scan { time, ..self }
    }
}
