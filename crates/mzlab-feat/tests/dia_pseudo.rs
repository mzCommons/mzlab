//! Pseudo MS2 spectra of `dia::pseudo_ms2` on a synthetic SWATH run made here (fixed-seed LCG, no file): 600 s, one MS1 and four MS2 windows per
//! second, 40 precursors with 3-8 fragments, co-eluting interferers, constant background ions and isolated spikes.

use mzlab_feat::dia::{pseudo_ms2, DiaParams, DiaScan, Prec, Pseudo};

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
    fn log_range(&mut self, a: f64, b: f64) -> f64 {
        (a.ln() + (b.ln() - a.ln()) * self.next()).exp()
    }
}

const WINDOWS: [(f64, f64); 4] = [
    (100.0, 200.0),
    (200.0, 300.0),
    (300.0, 400.0),
    (400.0, 500.0),
];
const NOISE: f64 = 1e3;

#[derive(Clone)]
struct Spec {
    win: usize,
    mz: f64,
    apex: f64,
    sigma: f64,
    h: f64,
    frags: Vec<(f64, f64)>,
}

type RawScan = (f64, u8, Option<(f64, f64)>, Vec<f64>, Vec<f64>);

struct Run {
    // (rt, level, window, mz, intensity)
    scans: Vec<RawScan>,
}

fn spec(r: &mut Lcg, win: usize, used: &mut Vec<f64>) -> Spec {
    let (lo, _) = WINDOWS[win];
    let mz = lo + r.range(10.0, 90.0);
    let mut frags = Vec::new();
    for _ in 0..(3 + (r.next() * 6.0) as usize) {
        let m = loop {
            let m = (r.range(50.0, mz - 1.0) * 1e4).round() / 1e4;
            if used.iter().all(|u| (u - m).abs() > 0.1) {
                break m;
            }
        };
        used.push(m);
        frags.push((m, r.range(0.05, 1.0)));
    }
    used.push(mz);
    Spec {
        win,
        mz,
        apex: r.range(60.0, 540.0),
        sigma: r.range(2.5, 4.0),
        h: r.log_range(1e4, 1e6),
        frags,
    }
}

fn gauss(s: &Spec, t: f64) -> f64 {
    (-0.5 * ((t - s.apex) / s.sigma).powi(2)).exp()
}

/// The run of the precursors `specs`, with `bg` constant ions and `spikes` single-cycle peaks per window.
fn build(r: &mut Lcg, specs: &[Spec], secs: usize, bg: usize, spikes: usize) -> Run {
    let bgs: Vec<Vec<(f64, f64)>> = (0..4)
        .map(|w| {
            (0..bg)
                .map(|_| (WINDOWS[w].0 + r.range(1.0, 99.0), r.range(1e3, 3e3)))
                .collect()
        })
        .collect();
    let spk: Vec<Vec<(f64, usize, f64)>> = (0..4)
        .map(|w| {
            (0..spikes)
                .map(|_| {
                    (
                        WINDOWS[w].0 + r.range(1.0, 99.0),
                        (r.next() * secs as f64) as usize,
                        r.range(1e4, 1e5),
                    )
                })
                .collect()
        })
        .collect();
    let mut scans = Vec::new();
    let noisy = |r: &mut Lcg, v: f64| v * (1.0 + 0.05 * (2.0 * r.next() - 1.0));
    for t in 0..secs {
        let t0 = t as f64;
        let mut ms1: Vec<(f64, f64)> = Vec::new();
        for s in specs {
            let v = noisy(r, s.h * gauss(s, t0));
            if v >= 1.0 {
                ms1.push((s.mz, v));
            }
        }
        ms1.sort_by(|a, b| a.0.total_cmp(&b.0));
        scans.push((
            t0,
            1,
            None,
            ms1.iter().map(|p| p.0).collect(),
            ms1.iter().map(|p| p.1).collect(),
        ));
        for (w, win) in WINDOWS.iter().enumerate() {
            let tw = t0 + 0.2 * (w + 1) as f64;
            let mut peaks: Vec<(f64, f64)> = Vec::new();
            for s in specs.iter().filter(|s| s.win == w) {
                for (m, rel) in &s.frags {
                    let v = noisy(r, s.h * rel * gauss(s, tw));
                    if v >= 1.0 {
                        peaks.push((*m, v));
                    }
                }
            }
            for (m, v) in &bgs[w] {
                peaks.push((*m, noisy(r, *v) * (1.0 + 0.1 * (2.0 * r.next() - 1.0))));
            }
            for (m, at, v) in &spk[w] {
                if *at == t {
                    peaks.push((*m, *v));
                }
            }
            peaks.sort_by(|a, b| a.0.total_cmp(&b.0));
            scans.push((
                tw,
                2,
                Some(*win),
                peaks.iter().map(|p| p.0).collect(),
                peaks.iter().map(|p| p.1).collect(),
            ));
        }
    }
    Run { scans }
}

fn view(run: &Run) -> Vec<DiaScan<'_>> {
    run.scans
        .iter()
        .map(|s| DiaScan {
            rt_s: s.0,
            level: s.1,
            pol: 0,
            iso: s.2,
            ce: None,
            mz: &s.3,
            int: &s.4,
        })
        .collect()
}

fn prec(id: usize, s: &Spec) -> Prec {
    Prec {
        id: id.to_string(),
        mz: s.mz,
        max_charge: 0,
        rt_lo_s: s.apex - 5.0 * s.sigma,
        rt_hi_s: s.apex + 5.0 * s.sigma,
        peak_s: None,
    }
}

fn hits(p: &Pseudo, s: &Spec) -> usize {
    let near = |a: f64, b: f64| (a - b).abs() <= b * 10e-6;
    p.peaks
        .iter()
        .filter(|k| s.frags.iter().any(|f| near(k.0, f.0)))
        .count()
}

#[test]
fn recall_and_precision_on_the_synthetic_run() {
    let mut r = Lcg(20240607);
    let mut used = Vec::new();
    let mut targets = Vec::new();
    let mut all = Vec::new();
    for w in 0..4 {
        for k in 0..10 {
            let t = spec(&mut r, w, &mut used);
            if k < 8 {
                // an interferer in the same window that elutes 6-12 s away
                let mut i = spec(&mut r, w, &mut used);
                let side = if r.next() < 0.5 { -1.0 } else { 1.0 };
                i.apex = (t.apex + side * r.range(6.0, 12.0)).clamp(30.0, 570.0);
                all.push((targets.len(), i, true));
            }
            targets.push((t.win, k < 8));
            all.push((targets.len() - 1, t, false));
        }
    }
    let specs: Vec<Spec> = all.iter().map(|a| a.1.clone()).collect();
    let run = build(&mut r, &specs, 600, 30, 10);
    let scans = view(&run);
    let tg: Vec<(usize, &Spec, bool)> = all
        .iter()
        .filter(|a| !a.2)
        .map(|a| (a.0, &a.1, targets[a.0].1))
        .collect();
    let precs: Vec<Prec> = tg.iter().map(|t| prec(t.0, t.1)).collect();
    let out = pseudo_ms2(&scans, &precs, &DiaParams::default());
    let (mut strong, mut found, mut reported, mut good) = (0, 0, 0, 0);
    let (mut c_rep, mut c_good) = (0, 0);
    for (id, s, paired) in &tg {
        let p = out.iter().find(|p| p.id == id.to_string());
        let near = |a: f64, b: f64| (a - b).abs() <= b * 10e-6;
        for f in s.frags.iter().filter(|f| s.h * f.1 >= 3.0 * NOISE) {
            strong += 1;
            if p.is_some_and(|p| p.peaks.iter().any(|k| near(k.0, f.0))) {
                found += 1;
            }
        }
        if let Some(p) = p {
            reported += p.peaks.len();
            good += hits(p, s);
            if *paired {
                c_rep += p.peaks.len();
                c_good += hits(p, s);
            }
        }
    }
    let (recall, precision, coel) = (
        found as f64 / strong as f64,
        good as f64 / reported as f64,
        c_good as f64 / c_rep as f64,
    );
    println!("recall={recall:.3} precision={precision:.3} coelute_precision={coel:.3}");
    assert!(recall >= 0.90, "recall {recall}");
    assert!(precision >= 0.95, "precision {precision}");
    assert!(coel >= 0.85, "coelute precision {coel}");
}

/// Isomers with the same apex cannot be told apart by their traces: the fragments of each end in the spectrum of both.
#[test]
fn perfectly_coeluting_precursors_share_their_fragments() {
    let mut r = Lcg(7);
    let mut used = Vec::new();
    let a = spec(&mut r, 1, &mut used);
    let mut b = spec(&mut r, 1, &mut used);
    b.apex = a.apex;
    b.sigma = a.sigma;
    b.h = a.h;
    let run = build(&mut r, &[a.clone(), b.clone()], 300, 0, 0);
    let scans = view(&run);
    let pa = prec(0, &a);
    let pseudo = pseudo_ms2(&scans, &[pa], &DiaParams::default());
    assert_eq!(pseudo.len(), 1);
    assert_eq!(hits(&pseudo[0], &a), a.frags.len());
    assert_eq!(
        hits(&pseudo[0], &b),
        b.frags.len(),
        "the isomer's fragments are in too"
    );
}

#[test]
fn no_cycles_gives_nothing() {
    let none: Vec<DiaScan> = Vec::new();
    let p = Prec {
        id: "x".into(),
        mz: 150.0,
        max_charge: 0,
        rt_lo_s: 0.0,
        rt_hi_s: 10.0,
        peak_s: None,
    };
    assert!(pseudo_ms2(&none, &[p], &DiaParams::default()).is_empty());
}

/// A run that switches polarity: the same window in each polarity, a positive ion and a weaker negative ion of the same m/z at the same time,
/// and a negative ion of its own. Each precursor keeps the fragments of its polarity only.
#[test]
fn windows_are_grouped_per_polarity() {
    let mut r = Lcg(11);
    let mut used = Vec::new();
    let a = spec(&mut r, 2, &mut used);
    let mut b = spec(&mut r, 2, &mut used);
    (b.mz, b.apex, b.sigma, b.h) = (a.mz, a.apex, a.sigma, a.h / 10.0);
    let mut c = spec(&mut r, 1, &mut used);
    c.apex = if a.apex > 300.0 {
        a.apex - 30.0
    } else {
        a.apex + 30.0
    };
    let pos = build(&mut r, std::slice::from_ref(&a), 600, 0, 0);
    let neg = build(&mut r, &[b.clone(), c.clone()], 600, 0, 0);
    let mut scans: Vec<DiaScan> = Vec::new();
    for (x, y) in pos.scans.iter().zip(&neg.scans) {
        scans.push(DiaScan {
            rt_s: x.0,
            level: x.1,
            pol: 1,
            iso: x.2,
            ce: None,
            mz: &x.3,
            int: &x.4,
        });
        scans.push(DiaScan {
            rt_s: y.0 + 0.1,
            level: y.1,
            pol: -1,
            iso: y.2,
            ce: None,
            mz: &y.3,
            int: &y.4,
        });
    }
    let out = pseudo_ms2(&scans, &[prec(0, &a), prec(1, &c)], &DiaParams::default());
    assert_eq!(out.len(), 2, "{out:?}");
    assert_eq!(hits(&out[0], &a), a.frags.len());
    assert_eq!(hits(&out[0], &b), 0, "no fragment of the negative ion");
    assert_eq!(hits(&out[1], &c), c.frags.len());
    assert_eq!(hits(&out[1], &a), 0);
}

/// An all-ion run with a heavy ion at the time of a light one: a fragment heavier than the precursor, or than its mass on one charge, is not its own.
#[test]
fn no_fragment_is_heavier_than_the_precursor() {
    let mut r = Lcg(5);
    let light = Spec {
        win: 1,
        mz: 240.0,
        apex: 100.0,
        sigma: 3.0,
        h: 1e5,
        frags: vec![(120.0, 0.5), (241.0034, 0.1), (300.0, 0.4), (520.0, 1.0)],
    };
    let mut run = build(&mut r, std::slice::from_ref(&light), 200, 0, 0);
    run.scans.retain(|s| s.1 == 1 || s.2 == Some(WINDOWS[1]));
    for s in &mut run.scans {
        s.2 = None;
    }
    let scans = view(&run);
    let kept = |max_charge: u32| {
        let p = Prec {
            max_charge,
            ..prec(0, &light)
        };
        let out = pseudo_ms2(&scans, &[p], &DiaParams::default());
        out[0].peaks.iter().map(|k| k.0).collect::<Vec<_>>()
    };
    assert_eq!(kept(1), [120.0, 241.0034]);
    assert_eq!(kept(2), [120.0, 241.0034, 300.0]);
    assert_eq!(kept(3), [120.0, 241.0034, 300.0, 520.0]);
    assert_eq!(kept(0), kept(3), "nothing says the charge: no limit");
}

/// A file that lists the bins beside a peak as peaks of their own: the fragment is written once, at its highest bin. One farther than `frag_ppm` stays.
#[test]
fn a_fragment_split_over_neighbour_bins_is_written_once() {
    let mut r = Lcg(6);
    let ion = Spec {
        win: 1,
        mz: 240.0,
        apex: 100.0,
        sigma: 3.0,
        h: 1e5,
        frags: vec![
            (119.9992, 0.3),
            (120.0, 0.9),
            (120.0008, 0.9),
            (120.0040, 0.4),
            (180.0, 1.0),
        ],
    };
    let run = build(&mut r, std::slice::from_ref(&ion), 200, 0, 0);
    // The same heights in the bins of one fragment, without the noise of the run.
    let mut scans = run.scans.clone();
    for s in &mut scans {
        if s.1 == 2 && s.2 == Some(WINDOWS[1]) {
            let y = 1e4 + ion.h * gauss(&ion, s.0);
            s.3 = ion.frags.iter().map(|f| f.0).collect();
            s.4 = ion.frags.iter().map(|f| y * f.1).collect();
        }
    }
    let run = Run { scans };
    let out = pseudo_ms2(&view(&run), &[prec(0, &ion)], &DiaParams::default());
    let mz: Vec<f64> = out[0].peaks.iter().map(|k| k.0).collect();
    assert_eq!(mz, [120.0, 120.0040, 180.0]);
}

/// A strong fragment that saturates the detector is written up to 30 ppm too heavy at the top of the peak: it stays in the spectrum. The same drift on a weak
/// peak is no saturation, and an ion that is higher below the fragment is another one.
#[test]
fn a_saturated_fragment_is_kept() {
    let ion = Spec {
        win: 1,
        mz: 240.0,
        apex: 100.0,
        sigma: 3.0,
        h: 1e5,
        frags: vec![(120.0, 1.0), (150.0, 0.05), (180.0, 0.3)],
    };
    let run = |other: f64| {
        let mut scans: Vec<RawScan> = Vec::new();
        for t in 0..200 {
            let t = f64::from(t);
            let y = gauss(&ion, t);
            scans.push((t, 1, None, vec![ion.mz], vec![1e3 + ion.h * y]));
            let y = gauss(&ion, t + 0.5);
            let drift = 1.0 + 28e-6 * y.powi(3);
            // an ion with a trace of its own, 20 ppm under the third fragment at the top
            let (mut mz, mut int) = (vec![120.0 * drift, 150.0 * drift], vec![0.0; 2]);
            for (i, f) in int.iter_mut().zip(&ion.frags) {
                *i = 1e2 + ion.h * f.1 * y;
            }
            if other > 0.0 {
                mz.push(180.0 * (1.0 + 8e-6 * y.powi(3)));
                int.push(other);
            }
            mz.push(180.0 * drift);
            int.push(1e2 + ion.h * 0.3 * y);
            scans.push((t + 0.5, 2, Some(WINDOWS[1]), mz, int));
        }
        let out = pseudo_ms2(
            &view(&Run { scans }),
            &[prec(0, &ion)],
            &DiaParams::default(),
        );
        out[0].peaks.iter().map(|k| k.0.round()).collect::<Vec<_>>()
    };
    assert_eq!(run(0.0), [120.0, 180.0]);
    assert_eq!(run(6e4), [120.0]);
}

/// All Ions at three energies in turn: each fragment is strongest at one of them, and the ion itself loses to them. The three scans are one cycle. Energies
/// that change once in the run are no turn.
#[test]
fn the_energies_of_a_window_are_one_cycle() {
    let ion = Spec {
        win: 1,
        mz: 240.0,
        apex: 100.0,
        sigma: 4.0,
        h: 1e5,
        frags: vec![(80.0, 1.0), (120.0, 1.0), (180.0, 1.0)],
    };
    let share = [[0.05, 0.3, 1.0], [0.2, 1.0, 0.3], [1.0, 0.4, 0.05]];
    let mut scans: Vec<RawScan> = Vec::new();
    for t in 0..200 {
        let t = f64::from(t);
        scans.push((t, 1, None, vec![ion.mz], vec![1e3 + ion.h * gauss(&ion, t)]));
        for (k, part) in share.iter().enumerate() {
            let rt = t + 0.25 * (k + 1) as f64;
            let y = ion.h * gauss(&ion, rt);
            // the calibration of each scan is a little off
            let mz = ion.frags.iter().map(|f| f.0 * (1.0 + 1e-6 * k as f64));
            let int = part.iter().map(|p| 50.0 + p * y);
            scans.push((rt, 2, Some((50.0, 1200.0)), mz.collect(), int.collect()));
        }
    }
    let run = Run { scans };
    let with = |ce: &dyn Fn(f64) -> f64| {
        let mut v = view(&run);
        for s in v.iter_mut().filter(|s| s.level == 2) {
            s.ce = Some(ce(s.rt_s));
        }
        let out = pseudo_ms2(&v, &[prec(0, &ion)], &DiaParams::default());
        out.first().map_or(Vec::new(), |p| p.peaks.clone())
    };
    let got = with(&|t| 40.0 - 40.0 * t.fract());
    let mz: Vec<f64> = got.iter().map(|k| k.0.round()).collect();
    assert_eq!(mz, [80.0, 120.0, 180.0]);
    assert!(got.iter().all(|k| k.1 > 0.9 * ion.h), "{got:?}");
    let once = with(&|t| if t < 100.0 { 10.0 } else { 20.0 });
    assert_ne!(once, got);
}

/// Windows that slide with the mobility (Synchro-PASEF): two frames a cycle, 60 mobility scans each, windows 25 wide that move by 1. The precursor lies in 26 windows
/// of each frame, but its fragments are only in four mobility scans of the second one, a quarter of the ions in each.
#[test]
fn sliding_windows_are_summed() {
    let ion = Spec {
        win: 1,
        mz: 240.0,
        apex: 100.0,
        sigma: 3.0,
        h: 1e5,
        frags: vec![(120.0, 0.5), (180.0, 1.0)],
    };
    let mut scans: Vec<RawScan> = Vec::new();
    for t in 0..200 {
        let t = f64::from(t);
        let y = ion.h * gauss(&ion, t);
        scans.push((t, 1, None, vec![ion.mz], vec![1e3 + y]));
        for frame in 0..2 {
            let rt = t + 0.3 * f64::from(frame + 1);
            let y = ion.h * gauss(&ion, rt);
            for k in 0..60 {
                let lo = 200.0 + 25.0 * f64::from(frame) + f64::from(k);
                // a constant ion in every scan, so that no scan is empty
                let (mut mz, mut int) = (vec![90.0], vec![500.0]);
                if frame == 1 && (3..7).contains(&k) {
                    mz.extend(ion.frags.iter().map(|f| f.0));
                    int.extend(ion.frags.iter().map(|f| f.1 * y / 4.0));
                }
                scans.push((rt, 2, Some((lo, lo + 25.0)), mz, int));
            }
        }
    }
    let run = Run { scans };
    let scans = view(&run);
    let out = pseudo_ms2(&scans, &[prec(0, &ion)], &DiaParams::default());
    let mz: Vec<f64> = out[0].peaks.iter().map(|k| k.0).collect();
    assert_eq!(mz, [120.0, 180.0]);
    assert!(out[0].peaks[1].1 > 0.9 * ion.h, "the four scans are summed");
    assert!(
        scans.iter().any(|s| s.rt_s == out[0].apex_rt_s),
        "the time of a scan of the file"
    );
}
