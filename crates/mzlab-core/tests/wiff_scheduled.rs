//! Several MRM experiments in one sample, one of them scheduled (sMRM): one TIC for the sample, the target RT and window in the ids of the scheduled
//! transitions, and their traces cut at the window (`programmati*` of `tools/wiff_riferimento.py`). Skipped without python3 (`MZLAB_GOLDEN_STRICT=1`
//! fails instead).

#![cfg(feature = "sciex")]

use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_core::mzml::{ChromKind, Chromatogram};
use mzlab_core::wiff::{container, samples, Wiff};

/// The fixtures, in a folder of this call only: the tests run in parallel and must not rewrite each other's files.
fn fixtures(tag: &str) -> Option<PathBuf> {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let out = std::env::temp_dir().join(format!("mzlab_wiff_{tag}_{}_{k}", std::process::id()));
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/wiff_riferimento.py");
    let ok = Command::new("python3")
        .arg(script)
        .arg(&out)
        .output()
        .ok()
        .filter(|o| o.status.success());
    if ok.is_none() {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 not available"
        );
        eprintln!("SKIP wiff_scheduled: python3 not available");
        return None;
    }
    Some(out)
}

/// The chromatograms of the fixture `name`, whose scheduled experiment has the window `window` (s).
fn chromatograms(name: &str, window: u32) -> Option<Vec<Chromatogram>> {
    let out = fixtures(name)?;
    let ole = container(
        std::fs::read(out.join(format!("{name}.wiff"))).unwrap(),
        name,
    )
    .unwrap();
    let mut scan = std::fs::read(out.join(format!("{name}.wiff.scan"))).unwrap();
    let w = Wiff::open(&ole, name, Some(scan.len() as u64), samples(&ole)[0]).unwrap();
    assert_eq!(w.experiments[1].window_s, Some(window));
    assert_eq!(w.experiments[0].window_s, None);
    Some(w.run(&mut scan).unwrap().chromatograms)
}

fn find<'a>(c: &'a [Chromatogram], part: &str) -> &'a Chromatogram {
    c.iter()
        .find(|c| c.id.contains(part))
        .unwrap_or_else(|| panic!("{part}"))
}

/// Times (min) and cps of the trace whose id holds `part`.
fn points(c: &[Chromatogram], part: &str) -> Vec<(f64, f64)> {
    let c = find(c, part);
    c.time
        .iter()
        .copied()
        .zip(c.intensity.iter().copied())
        .collect()
}

#[test]
fn the_sample_has_one_tic_and_a_scheduled_transition_its_target_and_window() {
    let Some(c) = chromatograms("programmati", 60) else {
        return;
    };
    // one TIC and one BPC for the whole sample: a point for each of the 8 blocks, in file order
    let tics: Vec<_> = c.iter().filter(|c| c.kind == ChromKind::Tic).collect();
    assert_eq!(tics.len(), 1);
    assert_eq!(tics[0].id, "TIC");
    assert_eq!(
        tics[0].intensity,
        vec![300.0, 10.0, 302.0, 20.0, 304.0, 30.0, 306.0, 40.0]
    );
    let s0 = find(&c, "experiment=2 transition=0");
    assert!(
        s0.id.contains(" rt=0.5 window=60 ") && !s0.id.contains("dwell="),
        "{}",
        s0.id
    );
    assert!(find(&c, "experiment=1 transition=0")
        .id
        .contains("dwell=50"));
}

#[test]
fn a_scheduled_trace_covers_its_window_and_every_cycle_with_counts() {
    let Some(c) = chromatograms("programmati", 60) else {
        return;
    };
    // window 0-1 min, but the cycle at 3 min has counts: the trace goes on to it, with the zero of the cycle between
    assert_eq!(
        points(&c, "experiment=2 transition=0"),
        [(0.0, 10.0), (1.0, 20.0), (2.0, 0.0), (3.0, 5.0)]
    );
    // windows 1-2 and 2-3 min: the zeros of the cycles before them were never measured
    assert_eq!(
        points(&c, "experiment=2 transition=1"),
        [(1.0, 30.0), (2.0, 40.0)]
    );
    assert_eq!(
        points(&c, "experiment=2 transition=2"),
        [(2.0, 50.0), (3.0, 60.0)]
    );
    // the experiment that is not scheduled keeps every cycle
    assert_eq!(points(&c, "experiment=1 transition=0").len(), 4);
}

#[test]
fn each_transition_can_have_a_window_of_its_own() {
    let Some(c) = chromatograms("programmati_finestre", 40) else {
        return;
    };
    // the target keeps the decimals of the file, and the window is the one of the transition, not the one of the experiment
    assert!(find(&c, "experiment=2 transition=0")
        .id
        .contains(" rt=0.5468 window=40 "));
    assert!(find(&c, "experiment=2 transition=1")
        .id
        .contains(" rt=1.5312 window=130 "));
    // 0.4479-2.6145 min: the nearest cycles are the first and the last
    assert_eq!(
        points(&c, "experiment=2 transition=1"),
        [(0.0, 0.0), (1.0, 30.0), (2.0, 40.0), (3.0, 0.0)]
    );
    // a window after the end of the run: the measured cycles stay
    assert_eq!(
        points(&c, "experiment=2 transition=2"),
        [(2.0, 50.0), (3.0, 60.0)]
    );
}

#[test]
fn the_times_the_instrument_kept_replace_the_window_of_the_method() {
    let Some(c) = chromatograms("programmati_prolungati", 40) else {
        return;
    };
    // the window of the method is 0.45-2.61 min, which takes all the cycles: the sample says 0.97-1.97 min
    assert_eq!(
        points(&c, "experiment=2 transition=1"),
        [(1.0, 30.0), (2.0, 40.0)]
    );
    // acquired until 2.92 min: the cycle at 3 min is in, the counts at 0 min stay
    assert_eq!(points(&c, "experiment=2 transition=0").len(), 4);
    assert_eq!(
        points(&c, "experiment=2 transition=2"),
        [(2.0, 50.0), (3.0, 60.0)]
    );
}

#[test]
fn a_scheduled_transition_has_the_dwell_the_acquisition_computed() {
    let Some(out) = fixtures("dwells") else {
        return;
    };
    let document = |name: &str| {
        let ole = container(
            std::fs::read(out.join(format!("{name}.wiff"))).unwrap(),
            name,
        );
        let source = mzlab_core::method::Source::default();
        mzlab_core::method_wiff::from_wiff(&ole.unwrap(), 1, &source)
    };
    let doc = document("programmati_prolungati");
    let count = |d: &str, what: &str| d.matches(what).count();
    assert_eq!(count(&doc, "\"rt_min\":"), 3, "{doc}");
    for ms in ["4.25", "3", "12.346"] {
        assert_eq!(
            count(&doc, &format!("\"dwell_ms\":{ms}}}")),
            1,
            "{ms}: {doc}"
        );
    }
    // without the stream a scheduled transition has a target, and no dwell is made up: the two are those of the other experiment
    let doc = document("programmati_finestre");
    assert_eq!(
        (count(&doc, "\"rt_min\":"), count(&doc, "\"dwell_ms\":")),
        (3, 2),
        "{doc}"
    );
}
