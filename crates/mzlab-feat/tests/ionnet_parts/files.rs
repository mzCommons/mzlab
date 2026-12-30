//! `features.group@1` with fewer files than `min_corr_samples` (no correlation is tested, so no correlation edge and a warning) and past the memory
//! budget (the refusal `error.memoryBudget` of phase `group`, with the estimate counted in full and never held).

use super::{crowded, defaults, series, site};
use mzlab_core::budget::MemBudget;
use mzlab_core::json::{parse, Value};
use mzlab_feat::ionnet::{
    group, group_text, group_within, Edge, EdgeKind, Grouped, WARN_CORR_FILES,
};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::Aligned;

/// The first `k` files of `t`.
fn first_files(t: &Aligned, k: usize) -> Aligned {
    let mut o = Aligned::with_capacity(k, t.len());
    for r in 0..t.len() {
        o.mz.push(t.mz[r]);
        o.rt.push(t.rt[r]);
        for c in r * t.n_files..r * t.n_files + k {
            o.area.push(t.area[c]);
            o.height.push(t.height[c]);
            o.apex_rt.push(t.apex_rt[c]);
            o.width.push(t.width[c]);
            o.state.push(t.state[c]);
        }
    }
    o
}

fn run(t: &Aligned, budget: &MemBudget) -> mzlab_core::error::Result<Grouped> {
    group_text(
        &[],
        &write_table(t, &Recipe::default(), &Origin::default()),
        budget,
    )
}

fn param<'a>(e: &'a mzlab_core::error::Error, k: &str) -> &'a str {
    e.params
        .iter()
        .find(|p| p.0 == k)
        .map_or("", |p| p.1.as_str())
}

#[test]
fn below_min_corr_samples_no_correlation_edge_is_written() {
    let (t, _) = series(7, 40);
    for k in [1, 2] {
        let few = first_files(&t, k);
        let g = run(&few, &site()).unwrap();
        assert_eq!(g.warnings, vec![WARN_CORR_FILES], "{k} files");
        let v = parse(g.text.as_bytes()).unwrap();
        let kinds: Vec<&str> = v
            .get("edges")
            .unwrap()
            .arr()
            .iter()
            .filter_map(|e| e.get("EdgeType").and_then(Value::str))
            .collect();
        assert!(!kinds.contains(&"MS1 correlation"), "{k} files");
        assert!(kinds.contains(&"MS1 isotope"), "{k} files");
        // the pairs still lead `corr_group`: co-eluting rows share one
        let whole = group(&few, &defaults());
        assert!(whole.edges.iter().all(|e| e.kind != EdgeKind::Corr));
        let cg: Vec<u32> = v
            .get("corr_group")
            .unwrap()
            .arr()
            .iter()
            .map(|x| x.f64().unwrap() as u32)
            .collect();
        assert_eq!(cg, whole.corr_group);
        assert!(cg.iter().any(|g| cg.iter().filter(|h| *h == g).count() > 1));
    }
    // from min_corr_samples files on, nothing changes and nothing is said
    let three = run(&first_files(&t, 3), &site()).unwrap();
    assert!(three.warnings.is_empty());
    assert!(three.text.contains("\"MS1 correlation\""));
}

#[test]
fn past_the_budget_the_step_is_refused_with_its_whole_estimate() {
    let t = crowded(2026, 900);
    let (a, b) = (
        run(&t, &MemBudget::mb(0.05)).unwrap_err(),
        run(&t, &MemBudget::mb(0.2)).unwrap_err(),
    );
    for e in [&a, &b] {
        assert_eq!(e.key, "error.memoryBudget");
        assert_eq!(param(e, "fase"), "group");
    }
    // the pairs past the cap are counted, not dropped: the estimate does not depend on the budget
    assert_eq!(param(&a, "stima_mb"), param(&b, "stima_mb"));
    let est: f64 = param(&a, "stima_mb").parse().unwrap();
    assert!(est >= 1.0, "{est}");
    // a budget that holds the estimate writes the text
    assert!(run(&t, &MemBudget::mb(est + 1.0)).is_ok());
}

/// Past the most pairs a report holds, every column and every isotope and ion edge stays the same: only the edges that say "correlated" go, counted.
#[test]
fn too_many_pairs_lose_only_the_correlation_edges() {
    let p = defaults();
    for (name, t) in [
        ("series", series(7, 60).0),
        ("other seed", series(11, 90).0),
        ("crowded", crowded(3, 200)),
    ] {
        let whole = group_within(&t, &p, usize::MAX, usize::MAX).unwrap();
        let plain = |e: &&Edge| e.kind == EdgeKind::Corr && e.note.is_empty();
        let corr = whole.edges.iter().filter(plain).count();
        assert!(corr > 20 && whole.left_out == 0, "{name}: {corr}");
        for most in [0, 1, corr / 2] {
            let cut = group_within(&t, &p, usize::MAX, most).unwrap();
            assert_eq!(cut.left_out, corr, "{name} {most}");
            assert_eq!(cut.group, whole.group, "{name} {most}");
            assert_eq!(cut.corr_group, whole.corr_group, "{name} {most}");
            assert_eq!((&cut.ion, &cut.charge), (&whole.ion, &whole.charge));
            assert_eq!(cut.iso, whole.iso, "{name} {most}");
            assert_eq!(format!("{:?}", cut.neutral), format!("{:?}", whole.neutral));
            let kept: Vec<&Edge> = whole.edges.iter().filter(|e| !plain(e)).collect();
            assert_eq!(format!("{:?}", cut.edges), format!("{kept:?}"), "{name}");
        }
    }
}

/// Memory never decides which edges are written: a table under the most pairs is refused with its size, one past it needs only the pairs with a mass
/// relation.
#[test]
fn a_small_memory_refuses_and_never_cuts_the_report() {
    let (t, p) = (crowded(3, 200), defaults());
    let pairs = group_within(&t, &p, 0, usize::MAX).unwrap_err();
    assert_eq!(group_within(&t, &p, pairs - 1, pairs).unwrap_err(), pairs);
    assert_eq!(group_within(&t, &p, pairs, pairs).unwrap().left_out, 0);
    let fits = group_within(&t, &p, 0, pairs - 1).unwrap_err();
    assert!(fits > 0 && 2 * fits < pairs, "{fits} of {pairs}");
    assert!(group_within(&t, &p, fits, pairs - 1).unwrap().left_out > 0);
    assert_eq!(group_within(&t, &p, fits - 1, pairs - 1).unwrap_err(), fits);
}

#[test]
fn six_files_keep_the_full_report_without_materializing_correlation_edges() {
    let t = first_files(&crowded(2026, 900), 6);
    let bytes = write_table(&t, &Recipe::default(), &Origin::default());
    let (table, _) = mzlab_feat::store::read_table(&bytes).unwrap();
    let p = defaults();
    let pairs = group_within(&table, &p, 0, usize::MAX).unwrap_err();
    let mb = (128 * table.len() + 210 * pairs) as f64 / 1048576.0;
    let report = group_text(&[], &bytes, &MemBudget::mb(mb)).unwrap();
    let reference = group(&table, &p);
    assert!(report.warnings.is_empty());
    assert_eq!(
        report.text,
        mzlab_feat::ionnet::to_json(&table, &p, true, &reference)
    );
}
