//! A law that every result follows: the same run with all its intensities multiplied by one number has the same peaks, edges, states and rows, and areas and
//! heights multiplied by that number. A file scaled to 1 or written in volts has values far below one count: no digit, noise or threshold may be in counts there.
//! Invented runs with random peaks (fixed seeds).

use mzlab_core::idxread::Index;
use mzlab_core::json::{parse, Value};
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::routes::Routes;
use mzlab_core::upload::prepare;
use mzlab_feat::quant_targets::run;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::series::analyse_file;

/// The scales: a file scaled to about 1, one far below it.
const SCALES: [f64; 2] = [1e-5, 1e-9];
const SCANS: usize = 300;
const STEP: f64 = 0.02;

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Four ions (m/z, apex, height) of the seed: heights from 1e5 to 2e6, so the measured minimum height is under all of them.
fn ions(seed: u64) -> Vec<(f64, f64, f64)> {
    let mut r = Lcg(seed);
    let mut one = |k: i32| {
        let mz = 150.2 + 120.0 * f64::from(k) + (10.0 * r.next()).floor();
        (mz, 1.0 + 4.0 * r.next(), 1e5 * 20f64.powf(r.next()))
    };
    (0..4).map(&mut one).collect()
}

fn index(seed: u64, k: f64) -> Index<Vec<u8>> {
    let (ions, mut r) = (ions(seed), Lcg(seed + 1000));
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(SCANS).unwrap();
    for i in 0..SCANS {
        let rt = STEP * i as f64;
        let noise: Vec<(f64, f64)> = (0..30)
            .map(|_| (100.0 + 500.0 * r.next(), 200.0 * (1.0 + r.next())))
            .collect();
        let mut peaks: Vec<(f64, f32)> = noise
            .into_iter()
            .chain(ions.iter().map(|&(mz, at, h)| {
                let y = h * (-0.5 * ((rt - at) / 0.06).powi(2)).exp();
                (mz + 0.02 * r.next(), y + 150.0 * (1.0 + r.next()))
            }))
            .map(|(mz, y)| (mz, (y * k) as f32))
            .collect();
        peaks.sort_by(|a, b| a.0.total_cmp(&b.0));
        w.spectrum(&Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt,
            polarity: 1,
            profile: false,
            filter: String::new(),
            precursor: None,
            mz: peaks.iter().map(|p| p.0).collect(),
            intensity: peaks.iter().map(|p| p.1).collect(),
            wide: None,
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let mzml = w.finish().unwrap();
    let mut src = mzml.clone();
    let p = prepare(&mut src, mzml.len() as u64, "x.mzML").unwrap();
    let bytes = build_mzml_to_vec(&p.table, &mzml, 64 << 20).unwrap().0;
    let n = bytes.len() as u64;
    Index::open(bytes, n).unwrap()
}

fn near(a: f64, b: f64, part: f64) -> bool {
    (a - b).abs() <= part * a.abs().max(b.abs())
}

#[test]
fn a_trace_keeps_its_shape() {
    for seed in 1..=10 {
        let mz = ions(seed)[0].0;
        let y = |k: f64| {
            let t = Routes::new(index(seed, k)).xic(mz, 0.3, 1).unwrap();
            let v = parse(t.as_bytes()).unwrap();
            let y: Vec<f64> = v
                .get("y")
                .unwrap()
                .arr()
                .iter()
                .filter_map(Value::f64)
                .collect();
            y
        };
        let base = y(1.0);
        let top = base.iter().fold(0.0, |m: f64, v| v.max(m));
        for k in SCALES {
            let small = y(k);
            assert_eq!(small.len(), base.len());
            for (a, b) in base.iter().zip(&small) {
                assert!(
                    (a - b / k).abs() <= 1e-3 * top,
                    "seed {seed} x {k}: {a} {b}"
                );
            }
        }
    }
}

#[test]
fn the_targets_of_a_file_are_the_same() {
    for seed in 1..=10 {
        let mut targets = String::from("id,mz,rt_min,rt_max\n");
        for (i, (mz, at, _)) in ions(seed).iter().enumerate() {
            targets += &format!("t{i},{mz},{},{}\n", at - 0.5, at + 0.5);
        }
        let table = |k: f64| {
            let mut open = |_: usize| Ok(index(seed, k));
            let out = run(&mut open, &["a".to_string()], targets.as_bytes(), &[]).unwrap();
            let rows: Vec<Vec<String>> = out
                .csv
                .lines()
                .skip(1)
                .map(|l| l.split(',').map(str::to_string).collect())
                .collect();
            rows
        };
        let base = table(1.0);
        for k in SCALES {
            for (a, b) in base.iter().zip(&table(k)) {
                let n = |r: &[String], i: usize| r[i].parse::<f64>().unwrap();
                assert!(near(n(a, 2) * k, n(b, 2), 5e-3), "area x {k}: {a:?} {b:?}");
                assert!(
                    near(n(a, 3) * k, n(b, 3), 5e-3),
                    "height x {k}: {a:?} {b:?}"
                );
                assert_eq!(&a[5..8], &b[5..8], "seed {seed} x {k}");
                assert!((n(a, 10) - n(b, 10)).abs() <= 1.5 * STEP, "{a:?} {b:?}");
                assert!((n(a, 11) - n(b, 11)).abs() <= 1.5 * STEP, "{a:?} {b:?}");
            }
        }
    }
}

#[test]
fn the_features_of_a_unit_resolution_file_are_the_same() {
    for seed in 1..=10 {
        let rows = |k: f64| {
            let mut ix = index(seed, k);
            let r = Recipe::for_index_measured_in(&mut ix, None).unwrap();
            let f = analyse_file(&mut ix, &r).unwrap();
            let v: Vec<(f64, f64, f64)> = (0..f.len())
                .map(|i| (f.mz[i], f64::from(f.rt[i]), f64::from(f.height[i]) / k))
                .collect();
            v
        };
        let base = rows(1.0);
        assert!(base.len() >= 4, "seed {seed}: {base:?}");
        for k in SCALES {
            for ion in ions(seed) {
                let of = |v: &[(f64, f64, f64)]| {
                    v.iter()
                        .copied()
                        .find(|x| (x.0 - ion.0).abs() < 0.2 && (x.1 - ion.1).abs() < 0.1)
                };
                let (a, b) = (of(&base).unwrap(), of(&rows(k)).expect("the row is lost"));
                assert!(
                    near(a.0, b.0, 1e-6) && near(a.2, b.2, 1e-3),
                    "x {k}: {a:?} {b:?}"
                );
            }
        }
    }
}
