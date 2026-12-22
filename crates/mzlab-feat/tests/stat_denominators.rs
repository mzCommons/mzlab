//! A comparison row says how many files each condition has and how many gave an area, and its fold change on the detected areas only; the heat map
//! says how its orders were made. All numbers are invented.

use mzlab_feat::stat::{compare, Layout, StatsOpts};

fn layout(sizes: &[usize]) -> Layout {
    let group_of: Vec<Option<usize>> = sizes
        .iter()
        .enumerate()
        .flat_map(|(g, &n)| std::iter::repeat_n(Some(g), n))
        .collect();
    Layout {
        names: (0..sizes.len()).map(|g| format!("g{g}")).collect(),
        blank: vec![false; group_of.len()],
        group_of,
        reference: Some(0),
        left_out: Vec::new(),
    }
}

fn given(p: f64) -> StatsOpts {
    StatsOpts {
        pseudo: Some(p),
        ..StatsOpts::default()
    }
}

#[test]
fn a_missing_cell_moves_the_fold_change_but_not_the_detected_one() {
    let none = 0.0;
    let m = vec![
        vec![100.0, 100.0, none, 100.0, 100.0, 100.0],
        vec![none, none, none, 50.0, 80.0, 60.0],
    ];
    let out = compare(&m, &layout(&[3, 3]), &[(0, 1)], &given(1.0)).unwrap();
    let rows = &out.comparisons[0].rows;
    let r = &rows[0];
    assert_eq!((r.n_a, r.n_b, r.det_a, r.det_b), (3, 3, 2, 3));
    assert!((r.log2fc - 0.58).abs() < 0.01, "{}", r.log2fc);
    assert_eq!(r.log2fc_detected, Some(0.0));
    // nothing detected in A: no fold change on detected values
    let r = &rows[1];
    assert_eq!((r.det_a, r.det_b), (0, 3));
    assert_eq!(r.log2fc_detected, None);
}

#[test]
fn the_json_has_the_new_keys() {
    let m = vec![vec![100.0, 100.0, 100.0, 200.0, 200.0, 200.0]];
    let lay = layout(&[3, 3]);
    let out = compare(&m, &lay, &[(0, 1)], &given(1.0)).unwrap();
    let j = mzlab_feat::stat::write_stats(&out, &lay);
    for k in [
        "\"nA\":3",
        "\"nB\":3",
        "\"detA\":3",
        "\"detB\":3",
        "\"log2fcDetected\":1",
        "\"order\":\"upgma\"",
        "\"colOrderMethod\":\"upgma\"",
    ] {
        assert!(j.contains(k), "{k} in {j}");
    }
}

fn heat_method(features: usize) -> &'static str {
    let m: Vec<Vec<f64>> = (0..features)
        .map(|r| {
            (0..6)
                .map(|f| 1000.0 + (r * 7 + f * (r % 5 + 1)) as f64 * 13.0)
                .collect()
        })
        .collect();
    compare(&m, &layout(&[3, 3]), &[(0, 1)], &given(1.0))
        .unwrap()
        .heat_row_method
}

#[test]
fn the_heat_map_names_the_order_method_by_size() {
    assert_eq!(heat_method(256), "upgma");
    assert_eq!(heat_method(257), "contrast");
}
