fn trace() -> (Vec<f64>, Vec<f64>) {
    let rt: Vec<f64> = (0..280).map(|i| f64::from(i) * 0.025).collect();
    let g = |t: f64, c: f64, h: f64| h * (-((t - c) / 0.06).powi(2) / 2.0).exp();
    let y = rt
        .iter()
        .enumerate()
        .map(|(i, &t)| {
            g(t, 2.0, 2.0e4) + g(t, 2.24, 1.2e4) + 200.0 + f64::from((i * 7919 % 13) as u32) * 9.0
        })
        .collect();
    (rt, y)
}

#[test]
fn lr_auto_integrate_is_the_core_text() {
    use mzlab_core::area_unit::{lr_auto_json_in, AreaUnit};
    use mzlab_core::peakq_lrauto::{lr_auto_integrate, LrAutoParams};
    let (rt, y) = trace();
    let p = LrAutoParams {
        half: 3,
        ..Default::default()
    };
    let r = lr_auto_integrate(&rt, &y, 0.0, 7.0, p);
    let want = lr_auto_json_in(&rt, &r, AreaUnit::Seconds);
    assert_eq!(super::lr_auto_integrate(&rt, &y, 0.0, 7.0, &[3.0]), want);
    assert!(want.contains("\"end1\":\"valley\""), "{want}");
    // slot 6 = 1 keeps the old unit (counts x min); the other slots keep their defaults when negative
    let old = lr_auto_json_in(&rt, &r, AreaUnit::Minutes);
    let p6 = [3.0, -1.0, -1.0, -1.0, -1.0, -1.0, 1.0];
    assert_eq!(super::lr_auto_integrate(&rt, &y, 0.0, 7.0, &p6), old);
    assert_ne!(old, want);
}

#[test]
fn window_end_is_the_core_text() {
    let rt = [0.0, 0.1, 0.2, 0.3, 0.4];
    assert_eq!(
        super::window_end(&rt, 0.0, 0.4, 0.18, 0, f64::NAN, f64::NAN),
        "{\"t\":0.2,\"i\":2}"
    );
    assert_eq!(
        super::window_end(&rt, 0.4, 0.0, f64::NAN, -1, f64::NAN, f64::NAN),
        "{\"t\":0.3,\"i\":3}"
    );
    assert_eq!(
        super::window_end(&rt, 0.3, 0.4, 0.0, 0, 0.1, f64::NAN),
        "{\"t\":0.1,\"i\":1}"
    );
    assert_eq!(
        super::window_end(&rt[..1], 0.0, 0.0, 0.0, 0, f64::NAN, f64::NAN),
        ""
    );
}

#[test]
fn peak_area_is_the_core_text() {
    use mzlab_core::baseline::{peak_area_json, Baseline};
    let (rt, y) = (vec![0.0, 0.5, 1.0, 1.5], vec![1.0, 9.0, 3.0, 1.0]);
    assert_eq!(
        super::peak_area(&rt, &y, 0.0, 1.5, 1, &[]),
        peak_area_json(&rt, &y, 0.0, 1.5, Baseline::Zero).unwrap()
    );
    let line = Baseline::Line {
        t0: 0.0,
        y0: 2.0,
        t1: 1.5,
        y1: 4.0,
    };
    assert_eq!(
        super::peak_area(&rt, &y, 0.0, 1.5, 2, &[0.0, 2.0, 1.5, 4.0]),
        peak_area_json(&rt, &y, 0.0, 1.5, line).unwrap()
    );
    // dragged past its second point the line is held at 0: the text carries `clamped` (the bytes are the core's, `baseline_test.rs`)
    let held = super::peak_area(&rt, &y, 0.0, 1.5, 2, &[0.0, 2.0, 0.5, 0.0]);
    assert!(held.contains("\"clamped\""), "{held}");
    assert_eq!(super::peak_area(&rt, &y, 0.0, 1.5, 0, &[]), "");
    assert_eq!(super::peak_area(&rt, &y, 0.0, 1.5, 2, &[1.0]), "");
}

#[test]
fn noise_floor_is_the_core_text() {
    use mzlab_core::ionstat::{floor_json, measure, FloorAsk, FloorParams};
    // ion counts of 2222 cps: zero but for one ion now and then, a peak of 2, 3, 2 ions at 1.0 min
    let rt: Vec<f64> = (0..100).map(|i| f64::from(i) * 0.02).collect();
    let mut y: Vec<f64> = (0..100)
        .map(|i| if i % 30 == 4 { 2222.0 } else { 0.0 })
        .collect();
    y[49..52].copy_from_slice(&[4444.0, 6666.0, 4444.0]);
    let ask = FloorAsk {
        peak: Some((0.95, 1.05)),
        ..FloorAsk::default()
    };
    let want = floor_json(&measure(&rt, &y, ask, FloorParams::default()).unwrap());
    let nan = f64::NAN;
    assert_eq!(
        super::noise_floor(&rt, &y, &[nan, nan, 0.95, 1.05], &[]),
        want
    );
    assert!(
        want.contains("\"one_ion\":2222,\"one_ion_source\":\"auto\""),
        "{want}"
    );
    assert_eq!(
        super::noise_floor(&rt, &y, &[nan, nan, -1.0, 5.0], &[]),
        "E{\"key\":\"err.noise.noBackground\"}"
    );
}

#[test]
fn lr_click_is_the_core_text() {
    use mzlab_core::peakq_click::{lr_click, ClickGuard};
    use mzlab_core::peakq_lr::LrParams;
    let (rt, y) = trace();
    let want = lr_click(
        &rt,
        &y,
        2.02,
        true,
        &LrParams::default(),
        &ClickGuard::default(),
    )
    .to_json();
    let d = LrParams::default();
    let params = [d.win, d.edge_frac, d.sn_min, d.multi, d.tail];
    assert_eq!(
        super::lr_click(&rt, &y, 2.02, true, &params, &[5.0, 3.0, 0.25, 0.0]),
        want
    );
    assert!(want.starts_with("{\"ok\":true,\"edges\":["), "{want}");
    assert_eq!(super::lr_click(&rt, &y, 2.02, true, &params, &[5.0]), "");
}

/// The golden of `mzlab-core` (tests/data/click_golden.*): the page engine gives its exact bytes for every case, kept, refused and forced.
#[test]
fn lr_click_matches_the_golden_bytes() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../mzlab-core/tests/data");
    let csv = std::fs::read_to_string(format!("{dir}/click_golden.csv")).unwrap();
    let golden = std::fs::read_to_string(format!("{dir}/click_golden.txt")).unwrap();
    let (rt, y): (Vec<f64>, Vec<f64>) = csv
        .lines()
        .skip(1)
        .map(|l| {
            let (a, b) = l.split_once(',').unwrap();
            (a.parse::<f64>().unwrap(), b.parse::<f64>().unwrap())
        })
        .unzip();
    let d = mzlab_core::peakq_lr::LrParams::default();
    let params = [d.win, d.edge_frac, d.sn_min, d.multi, d.tail];
    let mut lines = golden.lines();
    let mut cases = 0;
    while let (Some(head), Some(want)) = (lines.next(), lines.next()) {
        let f: Vec<&str> = head.split(' ').collect();
        let at: f64 = f[0].trim_start_matches("at=").parse().unwrap();
        let (mrm, force) = (f[1] == "mrm=1", f[2] == "force=1");
        let g = [5.0, 3.0, 0.25, if force { 1.0 } else { 0.0 }];
        assert_eq!(
            super::lr_click(&rt, &y, at, mrm, &params, &g),
            want,
            "{head}"
        );
        cases += 1;
    }
    assert_eq!(cases, 5);
}

#[test]
fn peak_area_mode_3_is_the_edges_text_of_the_cli_on_a_negative_and_a_positive_trace() {
    for offset in [50.0, -50.0] {
        let rt: Vec<f64> = (0..300).map(|i| f64::from(i) * 0.01).collect();
        let y: Vec<f64> = rt
            .iter()
            .map(|t| 1000.0 * (-((t - 1.3) / 0.03).powi(2) / 2.0).exp() + offset)
            .collect();
        let want = mzlab_core::manint::edges_json(&rt, &y, 1.1, 1.5).unwrap();
        assert_eq!(super::peak_area(&rt, &y, 1.1, 1.5, 3, &[]), want);
        assert!(
            want.starts_with("{\"baseline\":\"edges\",\"area\":"),
            "{want}"
        );
        let m = mzlab_core::manint::edges_measure(&rt, &y, 1.1, 1.5).unwrap();
        if offset < 0.0 {
            // a trace recorded 50 lower keeps the whole peak: its line follows the trace below zero
            assert!((m.area - 4511.93).abs() < 0.5, "{want}");
            assert!((m.height - 1000.0).abs() < 1.0, "{want}");
        }
    }
    assert_eq!(super::peak_area(&[], &[], 0.0, 1.0, 3, &[]), "");
}

// the shape gates in slots 7-9 (min_half, max_fwhm, max_asym; NaN or missing = off) are the core's gated bytes, the ones `mzlab-cli peak auto-lr
// --set min_half=...` prints; a value out of range is "E" + err.peak.shapeGate
#[test]
fn lr_auto_integrate_takes_the_shape_gates() {
    use mzlab_core::area_unit::{lr_auto_json_gated_in, lr_auto_json_in, AreaUnit};
    use mzlab_core::peakq_lrauto::{lr_auto_integrate, LrAutoParams};
    use mzlab_core::shape_gates::ShapeGates;
    let (rt, y) = trace();
    let r = lr_auto_integrate(&rt, &y, 0.0, 7.0, LrAutoParams::default());
    let off = [
        -1.0,
        -1.0,
        -1.0,
        -1.0,
        -1.0,
        -1.0,
        0.0,
        f64::NAN,
        0.0,
        f64::NAN,
    ];
    let plain = lr_auto_json_in(&rt, &r, AreaUnit::Seconds);
    assert_eq!(super::lr_auto_integrate(&rt, &y, 0.0, 7.0, &off), plain);
    let g = ShapeGates {
        min_half: 500,
        max_fwhm: 0.0,
        max_asym: 1.5,
    };
    let cs = g.lr_checks(&rt, &y, &r);
    let want = lr_auto_json_gated_in(&rt, &r, AreaUnit::Seconds, Some((&g, &cs)));
    let on = [-1.0, -1.0, -1.0, -1.0, -1.0, -1.0, 0.0, 500.0, 0.0, 1.5];
    let got = super::lr_auto_integrate(&rt, &y, 0.0, 7.0, &on);
    assert_eq!(got, want);
    assert!(
        got.contains("\"state\":\"forced\"") && got.contains("\"shape_checks\""),
        "{got}"
    );
    let bad = [-1.0, -1.0, -1.0, -1.0, -1.0, -1.0, 0.0, 1.5];
    let e = super::lr_auto_integrate(&rt, &y, 0.0, 7.0, &bad);
    assert_eq!(e, "E{\"error_key\":\"err.peak.shapeGate\",\"params\":{\"name\":\"min_half\",\"value\":\"1.5\"}}");
}

/// The golden of `mzlab-core` (tests/data/hr_click_golden.*): the page engine gives its exact bytes for the default guard, a refusing one and the same forced.
#[test]
fn hr_click_matches_the_golden_bytes() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../mzlab-core/tests/data");
    let csv = std::fs::read_to_string(format!("{dir}/hr_click_golden.csv")).unwrap();
    let golden = std::fs::read_to_string(format!("{dir}/hr_click_golden.txt")).unwrap();
    let (rt, y): (Vec<f64>, Vec<f64>) = csv
        .lines()
        .skip(1)
        .map(|l| {
            let (a, b) = l.split_once(',').unwrap();
            (a.parse::<f64>().unwrap(), b.parse::<f64>().unwrap())
        })
        .unzip();
    let guards = [
        [5.0, 3.0, 0.25, 0.0],
        [200.0, 1e9, 0.25, 0.0],
        [200.0, 1e9, 0.25, 1.0],
    ];
    let lines: Vec<&str> = golden.lines().collect();
    assert_eq!(lines.len(), guards.len());
    for (g, want) in guards.iter().zip(lines) {
        assert_eq!(super::hr_click(&rt, &y, 0.0, 6.0, &[5.0, 5.0], g), want);
    }
    assert_eq!(super::hr_click(&rt, &y, 0.0, 6.0, &[5.0], &guards[0]), "");
}

#[test]
fn clamped_area_overflow_uses_the_unavailable_result() {
    let rt = [0.0, 1.0, 2.0];
    let y = [0.0, 1.0, 0.0];
    let area = |h| super::peak_area(&rt, &y, 0.0, 2.0, 2, &[0.0, h, 2.0, h]);
    assert_eq!(area(-1e307), "");
    assert!(area(-2.0).contains("\"clamped\":240}"));
}

#[test]
fn zero_baseline_distinguishes_unavailable_from_signed_measurements() {
    let area = |rt: &[f64], y: &[f64]| super::peak_area(rt, y, 0.0, 2.0, 1, &[]);
    let rt = [0.0, 1.0, 2.0];
    let zero = [0.0; 3];
    assert_eq!(area(&[], &[]), "");
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(area(&rt, &[0.0, bad, 0.0]), "");
        assert_eq!(area(&[0.0, bad, 2.0], &zero), "");
    }
    assert!(area(&rt, &zero).contains(r#""area":0,"#));
    // Triangle of height -2 over two minutes, expressed in intensity seconds.
    assert!(area(&rt, &[0.0, -2.0, 0.0]).contains(r#""area":-120,"#));
}

#[test]
fn blank_ratio_is_the_core_text_and_refuses_lengths_that_do_not_add_up() {
    let (rt, y) = (vec![0.0, 0.5, 1.0, 1.5], vec![1.0, 9.0, 3.0, 1.0]);
    let (brt, by) = (
        vec![0.0, 0.5, 1.0, 1.5, 0.0, 1.0],
        vec![1.0, 1.0, 1.0, 1.0, 0.0, 0.0],
    );
    let names = "s\u{1f}b1\u{1f}b2";
    let got = super::blank_ratio(&rt, &y, &[0.0, 1.5, 1.0], &brt, &by, &[4.0, 2.0], names);
    assert!(got.contains("\"ratio\""), "{got}");
    assert!(got.contains("blank area is zero or below"), "{got}");
    assert_eq!(
        got,
        mzlab_core::peakq::page_kernels_text::blank_ratio(
            &rt,
            &y,
            &[0.0, 1.5, 1.0],
            &brt,
            &by,
            &[4.0, 2.0],
            names
        )
    );
    assert!(
        super::blank_ratio(&rt, &y, &[0.0, 1.5, 1.0], &brt, &by, &[4.0, 3.0], names).is_empty()
    );
    assert!(
        super::blank_ratio(&rt, &y, &[0.0, 1.5, 3.0], &brt, &by, &[4.0, 2.0], names).is_empty()
    );
    assert!(super::blank_ratio(&rt, &y, &[0.0, 1.5, 1.0], &brt, &by, &[4.0, 2.0], "s").is_empty());
}
