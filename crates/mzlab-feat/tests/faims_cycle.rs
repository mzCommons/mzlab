//! A FAIMS run that switches between two voltages: an ion that passes at one of them gives one row with its whole area. Invented values.

use mzlab_core::idxread::Index;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::upload::prepare;
use mzlab_feat::ms2::Ms2Params;
use mzlab_feat::pipeline::{analyse, Steps};
use mzlab_feat::table::FileFeatures;
use mzlab_feat::trace::Params;

const CYCLES: usize = 240;
const VOLTS: [&str; 2] = ["-45.00", "-65.00"];
/// m/z, apex (cycle), height and share of the signal at each voltage.
const IONS: [(f64, f64, f64, [f64; 2]); 4] = [
    (210.1234, 50.0, 4e5, [1.0, 0.0]),
    (310.2345, 100.0, 9e5, [0.0, 1.0]),
    (410.3456, 150.0, 2e6, [0.7, 0.3]),
    (510.4567, 200.0, 6e5, [1.0, 0.0]),
];
/// Beside the first ion, in the window of its MS2, at the other voltage only.
const OTHER: f64 = 210.4;

fn index(volts: &[usize], ms2: bool) -> Index<Vec<u8>> {
    let mut scans = Vec::new();
    for k in 0..CYCLES {
        for &v in volts {
            let mut peaks: Vec<(f64, f64)> = IONS
                .iter()
                .filter(|i| i.3[v] > 0.0)
                .map(|&(mz, apex, top, share)| {
                    let d = (k as f64 - apex) / 5.0;
                    (mz, 50.0 + share[v] * top * (-0.5 * d * d).exp())
                })
                .collect();
            if v == 1 {
                peaks.insert(0, (OTHER, 9e5));
            }
            let rt = (k as f64 * 2.0 + v as f64) / 60.0;
            let filter = |what: &str| format!("FTMS + p NSI cv={} {what}", VOLTS[v]);
            scans.push(Spectrum {
                level: 1,
                rt,
                polarity: 1,
                filter: filter("Full ms [150.0000-900.0000]"),
                mz: peaks.iter().map(|p| p.0).collect(),
                intensity: peaks.iter().map(|p| p.1 as f32).collect(),
                ..Default::default()
            });
            if ms2 && v == 0 && k == 50 {
                scans.push(Spectrum {
                    level: 2,
                    rt: rt + 0.005,
                    polarity: 1,
                    filter: filter("Full ms2 210.1234@hcd30.00 [50.0000-220.0000]"),
                    precursor: Some(210.1234),
                    mz: vec![100.0],
                    intensity: vec![1e4],
                    ..Default::default()
                });
            }
        }
    }
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(scans.len()).unwrap();
    for (i, s) in scans.iter_mut().enumerate() {
        s.index = i;
        s.id = format!("controllerType=0 controllerNumber=1 scan={}", i + 1);
        w.spectrum(s).unwrap();
    }
    w.close_spectra().unwrap();
    let bytes = w.finish().unwrap();
    let p = prepare(&mut bytes.clone(), bytes.len() as u64, "run").unwrap();
    let idx = build_mzml_to_vec(&p.table, &bytes, 64 << 20).unwrap().0;
    let n = idx.len() as u64;
    Index::open(idx, n).unwrap()
}

fn params() -> Params {
    Params {
        polarity: Some(1),
        ..Params::default()
    }
}

fn features(index: &mut Index<Vec<u8>>) -> FileFeatures {
    analyse(index, &params(), &Steps::default()).unwrap().0
}

/// The rows at `mz`: (rt, area, height).
fn at(f: &FileFeatures, mz: f64) -> Vec<(f64, f64, f64)> {
    (0..f.len())
        .filter(|&i| (f.mz[i] - mz).abs() < 0.003)
        .map(|i| (f64::from(f.rt[i]), f.area[i], f64::from(f.height[i])))
        .collect()
}

#[test]
fn an_ion_of_one_voltage_has_the_row_of_that_voltage_alone() {
    let both = features(&mut index(&[0, 1], false));
    for (mz, _, _, share) in IONS {
        let got = at(&both, mz);
        assert_eq!(got.len(), 1, "{mz}: {got:?}");
        let alone: f64 = (0..2)
            .filter(|&v| share[v] > 0.0)
            .map(|v| at(&features(&mut index(&[v], false)), mz)[0].1)
            .sum();
        let ratio = got[0].1 / alone;
        assert!((ratio - 1.0).abs() < 0.02, "{mz}: area ratio {ratio}");
    }
}

#[test]
fn the_purity_of_an_ms2_is_that_of_its_own_voltage() {
    let mut ix = index(&[0, 1], true);
    let mut f = features(&mut ix);
    let links = mzlab_feat::ms2::link(&mut ix, &mut f, &params(), &Ms2Params::default()).unwrap();
    let i = (0..f.len())
        .find(|&i| (f.mz[i] - IONS[0].0).abs() < 0.003)
        .unwrap();
    assert_eq!(links.start[i + 1] - links.start[i], 1);
    assert!(f.purity[i] > 0.99, "purity {}", f.purity[i]);
}
