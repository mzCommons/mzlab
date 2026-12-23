//! `trace chrom --n` on a long SRM channel: every trace is thinned with the analog route's own reduction (`reduce_minmax`), the kept points are the
//! route's tokens, the evidence and the standard error log what was kept and dropped, and the sizes of both answers are pinned.

use super::{b64, text};
use crate::extract::tests::{dir, doc_points, run};

/// An mzML with one SRM transition of `n` points (a slow ramp with a peak in the middle).
fn long_srm(n: usize) -> (std::path::PathBuf, String) {
    let d = dir("trace_thin");
    let t: Vec<f64> = (0..n).map(|i| i as f64 * 0.001).collect();
    let y: Vec<f64> = (0..n)
        .map(|i| {
            100.0 + (i % 7) as f64 + 5.0e4 * (-((i as f64 - n as f64 / 2.0) / 40.0).powi(2)).exp()
        })
        .collect();
    let arr = |acc: &str, v: &[f64]| {
        format!("<binaryDataArray encodedLength=\"1\"><cvParam accession=\"MS:1000523\" name=\"64-bit float\"/><cvParam accession=\"{acc}\" name=\"x\"/><binary>{}</binary></binaryDataArray>", b64(v))
    };
    let xml = format!(
        "<mzML><run><chromatogramList count=\"1\"><chromatogram index=\"0\" id=\"SRM SIC Q1=364.1 Q3=194.1 CE=20 sample=1\" defaultArrayLength=\"{n}\"><cvParam accession=\"MS:1001473\" name=\"x\"/><binaryDataArrayList count=\"2\">{}{}</binaryDataArrayList></chromatogram></chromatogramList></run></mzML>",
        arr("MS:1000595", &t),
        arr("MS:1000515", &y)
    );
    let f = d.join("long.mzML");
    std::fs::write(&f, xml).unwrap();
    (d, f.to_string_lossy().into_owned())
}

#[test]
fn n_thins_an_srm_trace_and_logs_the_points_kept_and_dropped() {
    let (d, p) = long_srm(20_000);
    let id = "srm:364.1>194.1";
    let whole = run(&["trace", "chrom", &p, "--id", id, "--whole"]);
    assert_eq!(whole.stderr, "");
    let whole = text(whole);
    assert!(!whole.contains("\"thinning\""));
    let all = doc_points(&whole);
    assert_eq!(all.len(), 20_000);
    assert!(whole.len() > 240_000, "{}", whole.len());

    let o = run(&["trace", "chrom", &p, "--id", id, "--n", "500"]);
    assert!(
        o.stderr
            .contains("--n 500 kept 1000 of 20000 points (19000 dropped)"),
        "{}",
        o.stderr
    );
    let thin = text(o);
    assert!(
        thin.contains("\"thinning\":{\"max_points_per_extreme\":500,\"points_before\":20000,\"points_kept\":1000,\"points_dropped\":19000}"),
        "{}",
        &thin[thin.len().saturating_sub(400)..]
    );
    assert!(thin.len() < 20_000, "{}", thin.len());
    let kept = doc_points(&thin);
    assert_eq!(kept.len(), 1000);
    // the kept points are tokens of the whole answer, in time order, and the apex survives
    let mut at = 0;
    for k in &kept {
        at += all[at..]
            .iter()
            .position(|a| a == k)
            .expect("a kept point of the whole trace")
            + 1;
    }
    let top = |v: &[(String, String)]| {
        v.iter()
            .map(|x| x.1.parse::<f64>().unwrap())
            .fold(f64::MIN, f64::max)
    };
    assert_eq!(top(&kept), top(&all));

    // --rt first, then --n over the window; a window smaller than 2N is kept whole and says so
    let w = text(run(&[
        "trace", "chrom", &p, "--id", id, "--rt", "5,6", "--n", "2000",
    ]));
    assert!(
        w.contains("\"points_before\":1001,\"points_kept\":1001,\"points_dropped\":0"),
        "{}",
        &w[w.len() - 300..]
    );
    // the CSV is thinned the same way (the log is on the standard error)
    let csv = run(&[
        "trace", "chrom", &p, "--id", id, "--n", "500", "--format", "csv",
    ]);
    assert_eq!(String::from_utf8(csv.stdout).unwrap().lines().count(), 1001);
    assert_eq!(run(&["trace", "chrom", &p, "--id", id, "--n", "0"]).code, 2);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_trace_under_the_default_cap_keeps_its_bytes() {
    let (d, p) = long_srm(3000);
    let id = "srm:364.1>194.1";
    let dflt = run(&["trace", "chrom", &p, "--id", id]);
    assert_eq!(dflt.stderr, "");
    let dflt = text(dflt);
    assert!(!dflt.contains("\"thinning\""));
    assert_eq!(
        dflt,
        text(run(&["trace", "chrom", &p, "--id", id, "--whole"]))
    );
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_default_cap_thins_logs_and_gives_way_to_whole() {
    let (d, p) = long_srm(20_000);
    let id = "srm:364.1>194.1";
    // no flag: the default cap thins, logs it in the evidence and on the standard error, and names the way out
    let dflt = run(&["trace", "chrom", &p, "--id", id]);
    assert!(
        dflt.stderr.contains(
            "trace chrom: default cap 2000 kept 4000 of 20000 points (16000 dropped); --whole keeps every point"
        ),
        "{}",
        dflt.stderr
    );
    let dflt = text(dflt);
    assert!(
        dflt.contains("\"thinning\":{\"max_points_per_extreme\":2000,\"points_before\":20000,\"points_kept\":4000,\"points_dropped\":16000,\"cap\":\"default\"}"),
        "{}",
        &dflt[dflt.len().saturating_sub(400)..]
    );
    assert_eq!(doc_points(&dflt).len(), 4000);
    let whole = run(&["trace", "chrom", &p, "--id", id, "--whole"]);
    assert_eq!(whole.stderr, "");
    assert_eq!(doc_points(&text(whole)).len(), 20_000);
    // --n and --whole exclude each other
    assert_eq!(
        run(&["trace", "chrom", &p, "--id", id, "--whole", "--n", "5"]).code,
        2
    );
    let _ = std::fs::remove_dir_all(d);
}

/// The cap is for the JSON an agent reads: the CSV, the input of every `peak` command, keeps every point without a flag.
#[test]
fn the_csv_and_the_peak_commands_see_every_point_without_whole() {
    let (d, p) = long_srm(20_000);
    let id = "srm:364.1>194.1";
    let csv = run(&["trace", "chrom", &p, "--id", id, "--format", "csv"]);
    assert_eq!(csv.stderr, "");
    let csv = text(csv);
    assert_eq!(csv.lines().count(), 20_001);
    assert_eq!(
        csv,
        text(run(&[
            "trace", "chrom", &p, "--id", id, "--format", "csv", "--whole"
        ]))
    );
    // the peak found on the piped CSV is the peak of the whole trace: the same bytes as with --whole, and not the one of a thinned CSV
    let file = |name: &str, body: &str| {
        let f = d.join(name);
        std::fs::write(&f, body).unwrap();
        f.to_string_lossy().into_owned()
    };
    let peak = |f: &str| text(run(&["peak", "auto-lr", f, "--json"]));
    let all = peak(&file("all.csv", &csv));
    let thin = text(run(&[
        "trace", "chrom", &p, "--id", id, "--format", "csv", "--n", "100",
    ]));
    assert_eq!(thin.lines().count(), 201);
    assert_ne!(
        all,
        peak(&file("thin.csv", &thin)),
        "the cap would change the peak"
    );
    let _ = std::fs::remove_dir_all(d);
}

/// A thinned JSON has lost points: `peak table --traces` refuses it instead of integrating less than the trace has.
#[test]
fn peak_table_refuses_a_thinned_trace_and_takes_the_whole_one() {
    let (d, p) = long_srm(20_000);
    let id = "srm:364.1>194.1";
    let win = d.join("w.json");
    std::fs::write(
        &win,
        "[{\"file\":0,\"tr\":0,\"a\":9.0,\"b\":11.0,\"corr\":\"drift\"}]",
    )
    .unwrap();
    let table = |name: &str, extra: &[&str]| {
        let args: Vec<&str> = ["trace", "chrom", &p, "--id", id]
            .iter()
            .chain(extra)
            .copied()
            .collect();
        let f = d.join(name);
        std::fs::write(&f, text(run(&args))).unwrap();
        run(&[
            "peak",
            "table",
            "--traces",
            &f.to_string_lossy(),
            "--windows",
            &win.to_string_lossy(),
        ])
    };
    let thin = table("thin.json", &[]);
    assert_eq!(thin.code, 2, "{}", thin.stderr);
    assert!(
        thin.stderr.contains("was thinned") && thin.stderr.contains("--whole"),
        "{}",
        thin.stderr
    );
    let whole = table("whole.json", &["--whole"]);
    assert_eq!(whole.code, 0, "{}", whole.stderr);
    let _ = std::fs::remove_dir_all(d);
}

/// A pump or detector channel was thinned over the whole run before `--rt`: a window lost points, and `--whole` stopped at 40 000.
#[test]
fn an_analog_channel_is_cut_to_the_window_before_it_is_thinned() {
    let (d, p) = long_srm(50_000);
    let xml = std::fs::read_to_string(&p).unwrap();
    let pump = xml
        .replace("SRM SIC Q1=364.1 Q3=194.1 CE=20 sample=1", "Pump_Pressure")
        .replace("MS:1001473", "MS:1003019");
    std::fs::write(&p, pump).unwrap();
    let ask = |more: &[&str]| {
        let args = [&["trace", "chrom", p.as_str(), "--id", "an:0"], more].concat();
        text(run(&args))
    };
    assert_eq!(doc_points(&ask(&["--whole"])).len(), 50_000);
    let w = ask(&["--rt", "5,6"]);
    assert_eq!(doc_points(&w).len(), 1001);
    assert!(w.contains("\"points_in_source\":50000"));
    let csv = ask(&["--rt", "5,6", "--format", "csv"]);
    assert_eq!(csv.lines().count(), 1002);
    assert_eq!(doc_points(&ask(&["--n", "50"])).len(), 100);
    let _ = std::fs::remove_dir_all(d);
}
