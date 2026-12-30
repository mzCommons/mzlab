//! Synthetic screen for repeatable low-resolution products. Keep the measured
//! table intact and score additions separately, including negative series.
#[path = "shared/lr_file.rs"]
mod lr_file;
use mzlab_core::idxread::Index;
use mzlab_feat::{
    recipe::Recipe,
    recipe_lr::{NOMINAL_FLOOR, NOMINAL_MIN_HEIGHT},
    series::analyse_file,
    table::{FileFeatures, FLAG_GOOD, FLAG_ISOTOPE},
};

type Peak = (f64, f32);
struct Run {
    strong: Vec<Peak>,
    weak: Vec<Peak>,
}

fn peaks(table: FileFeatures) -> Vec<Peak> {
    table.mz.into_iter().zip(table.rt).collect()
}
fn run(seed: u64, count: usize) -> Run {
    let ions = [
        (301.10, 6.0, 0.07, 3.0e5),
        (143.07, 4.0, 0.07, 9.0e3),
        (217.10, 8.0, 0.07, 1.2e4),
    ];
    let data = lr_file::file_with(&ions[..count], seed, 0.04, 0.04, 40);
    let size = data.len() as u64;
    let mut index = Index::open(data, size).unwrap();
    let recipe = Recipe::for_index_measured_in(&mut index, None).unwrap();
    let mut candidate = recipe.clone();
    candidate.detect.floor = NOMINAL_FLOOR;
    candidate.detect.min_height = NOMINAL_MIN_HEIGHT;
    let tier = analyse_file(&mut index, &candidate).unwrap();
    let weak = (0..tier.len())
        .filter(|&i| tier.flags[i] & FLAG_GOOD != 0 && tier.flags[i] & FLAG_ISOTOPE == 0)
        .map(|i| (tier.mz[i], tier.rt[i]))
        .collect();
    Run {
        strong: peaks(analyse_file(&mut index, &recipe).unwrap()),
        weak,
    }
}
fn near(a: Peak, b: Peak) -> bool {
    (a.0 - b.0).abs() <= 0.5 && (a.1 - b.1).abs() <= 0.10
}
fn contains(peaks: &[Peak], p: Peak) -> bool {
    peaks.iter().any(|&q| near(p, q))
}
fn any(run: &Run, p: Peak) -> bool {
    contains(&run.strong, p) || contains(&run.weak, p)
}
// Reject a control match before counting support. Each file votes once,
// and the measured table has priority over any repeatable candidate.
fn additions(samples: &[Run], controls: &[Run]) -> Vec<Peak> {
    let mut extra = Vec::new();
    for &p in samples.iter().flat_map(|s| &s.weak) {
        if !controls.iter().any(|s| any(s, p))
            && !samples.iter().any(|s| contains(&s.strong, p))
            && samples.iter().filter(|s| any(s, p)).count() >= 2
            && !contains(&extra, p)
        {
            extra.push(p);
        }
    }
    extra
}
// Matching within a tolerance is not transitive. Two observations may both
// cover a reference even if they do not match each other.
fn coverage(refs: &[Peak], samples: &[Run], extra: &[Peak]) -> (usize, usize) {
    // Assign each apex at most once. An overlapping match can move to another
    // reference, but a measured match must never be displaced by an addition.
    fn assign(p: Peak, refs: &[Peak], owners: &mut [Option<Peak>], seen: &mut [bool]) -> bool {
        for (i, &reference) in refs.iter().enumerate() {
            if seen[i] || !near(p, reference) {
                continue;
            }
            seen[i] = true;
            if owners[i].is_none_or(|other| assign(other, refs, owners, seen)) {
                owners[i] = Some(p);
                return true;
            }
        }
        false
    }
    let mut owners = vec![None; refs.len()];
    let mut seen = vec![false; refs.len()];
    let mut place = |&&p: &&Peak| {
        seen.fill(false);
        assign(p, refs, &mut owners, &mut seen)
    };
    let measured = samples
        .iter()
        .flat_map(|s| &s.strong)
        .filter(&mut place)
        .count();
    let recovered = extra.iter().filter(place).count();
    (measured, recovered)
}

#[test]
fn overlapping_windows_require_distinct_apices_in_either_order() {
    let shared = run(5, 1).strong[0];
    let left = (shared.0, shared.1 - 0.08);
    let right = (shared.0, shared.1 + 0.08);
    let unique = (shared.0, shared.1 - 0.16);
    for refs in [[left, right], [right, left]] {
        assert_eq!(coverage(&refs, &[], &[shared]), (0, 1));
        for peaks in [[shared, unique], [unique, shared]] {
            assert_eq!(coverage(&refs, &[], &peaks), (0, 2));
        }
        let sample = Run {
            strong: vec![shared],
            weak: vec![],
        };
        assert_eq!(coverage(&refs, &[sample], &[unique]), (1, 1));
    }
}

#[test]
fn two_apices_covering_one_reference_cannot_replace_a_missing_reference() {
    let refs = [(143.37, 4.0), (217.40, 8.0)];
    let run = Run {
        strong: vec![(refs[0].0, 3.92)],
        weak: vec![],
    };
    let extra = [(refs[0].0, 4.08)];
    assert!(!contains(&run.strong, extra[0]));
    assert!(contains(&extra, refs[0]));
    assert_eq!(coverage(&refs, &[run], &extra), (1, 0));
}

#[test]
fn repeated_weak_candidates() {
    let refs = [(143.37, 4.0), (217.40, 8.0)];
    let mut base = 0;
    let mut gain = 0;
    let mut false_extra = 0;
    let mut negatives = 0;
    for seed in [5, 105, 205, 305] {
        let controls = [run(seed, 0), run(seed + 1, 1)];
        let samples = [2, 3, 4].map(|i| run(seed + i, 3));
        let extra = additions(&samples, &controls);
        let (hits, added) = coverage(&refs, &samples, &extra);
        for &reference in &refs {
            assert!(
                samples.iter().any(|s| contains(&s.strong, reference))
                    || contains(&extra, reference),
                "uncovered reference in block {seed}"
            );
        }
        let blank = [5, 6, 7].map(|i| run(seed + i, 0));
        let parent = [8, 9, 10].map(|i| run(seed + i, 1));
        let b = additions(&blank, &controls).len();
        let c = additions(&parent, &controls).len();
        let blank_rows: usize = blank.iter().map(|r| r.strong.len()).sum();
        let parent_rows: usize = parent.iter().map(|r| r.strong.len()).sum();
        assert_eq!(blank_rows, 0, "unexpected blank detection in block {seed}");
        assert_eq!(
            parent_rows,
            parent.len(),
            "parent-only rows in block {seed}"
        );
        println!(
            "seed {seed}: references {hits} + {added}, extra {}, blanks {blank_rows} + {b}, parent-only {parent_rows} + {c}",
            extra.len()
        );
        assert_eq!(
            hits + added,
            refs.len(),
            "missing reference in block {seed}"
        );
        base += hits;
        gain += added;
        false_extra += extra.len() - added;
        negatives += b + c;
    }
    println!(
        "baseline {base}/8, recovered {gain}, false {false_extra}, negative additions {negatives}"
    );
    assert!(gain > 0);
    assert_eq!((false_extra, negatives), (0, 0));
}
