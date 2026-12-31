use super::*;
use crate::rng::Pcg64;

const TIMES: [f64; 8] = [0., 1., 2., 3., 4., 6., 8., 10.];

/// A run of a matrix with `rmax` and `k`, its areas scattered by `noise` (relative to the start area).
fn run(matrix: usize, c: f64, rmax: f64, k: f64, noise: f64, rng: &mut Pcg64) -> Series {
    let decay = rmax / (c + k);
    let normal = |rng: &mut Pcg64| {
        let mut draw = || (rng.next64() >> 11) as f64 / (1u64 << 53) as f64;
        let (u, v) = (draw().max(1e-12), draw());
        libm::sqrt(-2. * libm::log(u)) * libm::cos(2. * std::f64::consts::PI * v)
    };
    Series {
        id: format!("{}-{c}", MATRICES[matrix]),
        matrix,
        concentration: c,
        times: TIMES.to_vec(),
        areas: TIMES
            .iter()
            .map(|t| (1000. * (libm::exp(-decay * t) + noise * normal(rng))).max(0.))
            .collect(),
    }
}

fn series(noise: f64, seed: u32) -> Vec<Series> {
    let mut rng = Pcg64::new(seed);
    let mut out = Vec::new();
    for (matrix, k) in [(0, 8.), (1, 20.)] {
        for c in [2., 5., 10., 20., 50.] {
            out.push(run(matrix, c, 3., k, noise, &mut rng));
        }
    }
    out
}

#[test]
fn exact_areas_give_the_constants_and_the_difference() {
    let c = chain(&series(0., 1), Maximum::Shared, Some((0.5, "invented")), 7);
    assert!(c.skipped.is_empty());
    let got = c.contrast.expect("both matrices curve");
    assert!(
        (got.scavenging[0] - 4.).abs() < 1e-2,
        "{:?}",
        got.scavenging
    );
    assert!(
        (got.scavenging[1] - 10.).abs() < 1e-2,
        "{:?}",
        got.scavenging
    );
    assert!((got.difference - 6.).abs() < 1e-2);
}

#[test]
fn noisy_areas_keep_the_truth_inside_the_interval() {
    let trials = 30u32;
    let mut inside = 0u32;
    let mut told = 0u32;
    for t in 0..trials {
        let c = chain(
            &series(0.01, 100 + t),
            Maximum::Shared,
            Some((0.5, "invented")),
            7,
        );
        if let Some(got) = c.contrast {
            told += 1;
            inside += u32::from(got.interval[0] <= 6. && 6. <= got.interval[1]);
        }
    }
    assert!(told >= trials * 9 / 10, "{told}");
    assert!(inside * 100 >= told * 85, "{inside} of {told}");
}

#[test]
fn a_table_is_read_into_runs_and_its_errors_name_row_and_column() {
    let text =
        "run;matrix;concentration;time;area\nb1;blank;5;0;10\nb1;blank;5;1;8\ns1;Sample;5;0;9\n";
    let got = read(text).unwrap();
    assert_eq!(got.len(), 2);
    assert_eq!((got[0].matrix, got[0].times.len()), (0, 2));
    assert_eq!(got[1].matrix, 1);
    for (text, row, column) in [
        ("run,matrix,concentration,time\n", "1", "area"),
        (
            "run,matrix,concentration,time,area\nb1,river,5,0,1",
            "2",
            "matrix",
        ),
        (
            "run,matrix,concentration,time,area\nb1,blank,0,0,1",
            "2",
            "concentration",
        ),
        (
            "run,matrix,concentration,time,area\nb1,blank,5,0,x",
            "2",
            "area",
        ),
        (
            "run,matrix,concentration,time,area\nb1,blank,5,0,1\nb1,blank,6,1,1",
            "3",
            "concentration",
        ),
    ] {
        let e = format!("{:?}", read(text).unwrap_err());
        assert!(
            e.contains(&format!("\"{row}\"")) && e.contains(column),
            "{text}: {e}"
        );
    }
}

#[test]
fn a_run_without_a_decay_is_left_out_by_name() {
    let mut s = series(0., 1);
    s[0].areas = vec![1.; TIMES.len()];
    let c = chain(&s, Maximum::Separate, None, 7);
    assert_eq!(c.skipped, ["blank-2"]);
    assert!(c.contrast.is_none());
    assert!(matches!(c.fits[1], Some(Fit::Saturation { .. })));
}
