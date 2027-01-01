//! `peak table --rt-ref`: the windows of a late sample move by its reference's shift, the last column and the `rt_ref` member say it, one stderr line
//! per sample, a bad spec and `--auto` are usage errors (exit 2), and without the flag the table keeps every byte.

use crate::execute;

/// A channel of Q1 `q1` with a Gaussian peak at `apex` (min), 0.01 min per point from 0 to 8 min.
fn channel(q1: f64, apex: f64) -> String {
    let (mut t, mut y) = (Vec::new(), Vec::new());
    for i in 0..800 {
        let x = i as f64 * 0.01;
        t.push(format!("{x:.2}"));
        let ripple = ((i * 7919) % 13) as f64;
        y.push(format!(
            "{:.1}",
            100.0 + ripple + 5000.0 * (-((x - apex) / 0.06).powi(2)).exp()
        ));
    }
    format!(
        "{{\"q1\":{q1},\"rt\":[{}],\"y\":[{}]}}",
        t.join(","),
        y.join(",")
    )
}

fn setup(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let d = std::env::temp_dir().join(format!("mzlab_cli_rtref_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let s = |n: &str, d: f64| {
        format!(
            "{{\"name\":\"{n}.mzML\",\"transitions\":[{},{}]}}",
            channel(200.1, 3.0 + d),
            channel(300.2, 5.0 + d)
        )
    };
    let (tp, wp) = (d.join("traces.json"), d.join("windows.json"));
    std::fs::write(&tp, format!("[{},{}]", s("a", 0.0), s("b", 0.3))).unwrap();
    std::fs::write(
        &wp,
        r#"[{"file":0,"tr":0,"a":2.8,"b":3.2},{"file":1,"tr":0,"a":2.8,"b":3.2}]"#,
    )
    .unwrap();
    (tp, wp)
}

fn run(args: &[&str]) -> crate::Outcome {
    let mut a = vec!["peak".to_string(), "table".to_string()];
    a.extend(args.iter().map(|s| s.to_string()));
    execute(&a)
}

#[test]
fn the_late_sample_window_moves_by_its_reference_shift() {
    let (tp, wp) = setup("csv");
    let (t, w) = (tp.to_str().unwrap(), wp.to_str().unwrap());
    let o = run(&["--traces", t, "--windows", w, "--rt-ref", "300.2@5"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let csv = String::from_utf8(o.stdout).unwrap();
    let rows: Vec<Vec<&str>> = csv.lines().map(|l| l.split(',').collect()).collect();
    assert_eq!(rows[0].last(), Some(&"rt_shift_min"));
    // the late sample: apex 3.3 inside its moved window 3.1..3.5
    assert_eq!(
        (rows[2][4], rows[2][6], rows[2][7]),
        ("3.300", "3.1", "3.5")
    );
    assert_eq!(rows[2].last(), Some(&"0.3"));
    assert!(
        o.stderr.contains(
            "rt reference b.mzML: +0.3 min (m/z 300.2 expected at 5 min, apex 5.3 min, ok)"
        ),
        "{}",
        o.stderr
    );
    let plain = run(&["--traces", t, "--windows", w]);
    let plain = String::from_utf8(plain.stdout).unwrap();
    assert!(!plain.contains("rt_shift_min"));
    // without the reference the late sample's window stays where it was written, and the rows are the same columns minus the last one
    assert!(plain.lines().nth(2).unwrap().contains(",2.8,3.2,"));
    assert_eq!(
        plain.lines().nth(1),
        csv.lines().nth(1).map(|l| l.rsplit_once(',').unwrap().0)
    );
}

#[test]
fn json_carries_the_evidence_of_each_sample() {
    let (tp, wp) = setup("json");
    let (t, w) = (tp.to_str().unwrap(), wp.to_str().unwrap());
    let o = run(&[
        "--traces",
        t,
        "--windows",
        w,
        "--rt-ref",
        "300.2@5:0.5",
        "--json",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let j = String::from_utf8(o.stdout).unwrap();
    assert!(j.contains(",\"rt_ref\":[{\"sample_id\":0,\"file\":\"a.mzML\",\"channel\":300.2,\"match_da\":0.5,\"rt_shift_min\":0,\"rt_ref\":{\"ion_mz\":300.2,\"expected_rt\":5,\"span_min\":0.5,"), "{j}");
    assert!(j.contains("\"rt_shift_min\":\"0.3\""), "{j}");
    let v = mzlab_core::json::parse(j.as_bytes()).unwrap();
    assert_eq!(v.get("rt_ref").unwrap().arr().len(), 2);
}

#[test]
fn a_reference_that_is_no_channel_moves_nothing_and_names_where_it_must_be() {
    let (tp, wp) = setup("none");
    let (t, w) = (tp.to_str().unwrap(), wp.to_str().unwrap());
    let o = run(&["--traces", t, "--windows", w, "--rt-ref", "450@5"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stderr.contains("warn.rt.ref.notFound"), "{}", o.stderr);
    assert!(
        o.stderr
            .contains("the reference must be one of the channels"),
        "{}",
        o.stderr
    );
    let csv = String::from_utf8(o.stdout).unwrap();
    let late = csv.lines().nth(2).unwrap();
    assert!(
        late.contains(",2.8,3.2,") && late.ends_with(",b.mzML,,0"),
        "{late}"
    );
}

#[test]
fn a_bad_spec_or_auto_is_a_usage_error() {
    let (tp, wp) = setup("bad");
    let (t, w) = (tp.to_str().unwrap(), wp.to_str().unwrap());
    let o = run(&["--traces", t, "--windows", w, "--rt-ref", "300.2"]);
    assert_eq!(o.code, 2);
    assert!(o.stderr.contains("err.rt.ref.spec"), "{}", o.stderr);
    assert_eq!(
        run(&["--traces", t, "--windows", w, "--rt-ref", "300.2@5:9"]).code,
        2
    );
    assert_eq!(
        run(&["--traces", t, "--auto", "--rt-ref", "300.2@5"]).code,
        2
    );
}

#[test]
fn the_app_op_is_the_cli_table_byte_for_byte() {
    let (tp, wp) = setup("app");
    let (t, w) = (tp.to_str().unwrap(), wp.to_str().unwrap());
    let cli = run(&[
        "--traces",
        t,
        "--windows",
        w,
        "--rt-ref",
        "300.2@5",
        "--sums",
    ]);
    let files = std::fs::read_to_string(&tp).unwrap();
    let windows = std::fs::read_to_string(&wp).unwrap();
    let app =
        mzlab_core::manint_rtref::table_any(&files, &windows, true, "", "300.2@5", "").unwrap();
    assert_eq!(String::from_utf8(cli.stdout).unwrap(), app);
    let plain = mzlab_core::manint_rtref::table_any(&files, &windows, true, "", "", "").unwrap();
    assert_eq!(
        plain,
        mzlab_core::manint::table_text(&files, &windows, true).unwrap()
    );
}

#[test]
fn with_the_ion_scale_the_shift_is_the_last_column_and_follows_ion_scale() {
    let (tp, wp) = setup("ions");
    let (t, w) = (tp.to_str().unwrap(), wp.to_str().unwrap());
    let ions = ["--ions", "--scan-type", "sim", "--set", "dwell_ms=50"];
    let o = run(&[
        &["--traces", t, "--windows", w, "--rt-ref", "300.2@5"][..],
        &ions,
    ]
    .concat());
    assert_eq!(o.code, 0, "{}", o.stderr);
    let csv = String::from_utf8(o.stdout).unwrap();
    assert!(
        csv.lines()
            .next()
            .unwrap()
            .ends_with(",ion_scan_type,rt_shift_min"),
        "{csv}"
    );
    let j = run(&[
        &[
            "--traces",
            t,
            "--windows",
            w,
            "--rt-ref",
            "300.2@5",
            "--json",
        ][..],
        &ions,
    ]
    .concat());
    let j = String::from_utf8(j.stdout).unwrap();
    assert!(
        j.find("\"ion_scale\":").unwrap() < j.find(",\"rt_ref\":[").unwrap(),
        "{j}"
    );
}

#[test]
fn a_follow_window_starts_from_each_sample_reference_and_shifts_agrees() {
    let (tp, _) = setup("follow");
    let wp = tp.with_file_name("follow.json");
    std::fs::write(&wp, r#"[{"file":0,"tr":0,"a":2.8,"b":3.2,"follow":true}]"#).unwrap();
    let (t, w) = (tp.to_str().unwrap(), wp.to_str().unwrap());
    let args = ["--traces", t, "--windows", w, "--max-shift", "0.1"];
    let o = run(&[&args[..], &["--rt-ref", "300.2@5"]].concat());
    assert_eq!(o.code, 0, "{}", o.stderr);
    let csv = String::from_utf8(o.stdout).unwrap();
    let late: Vec<&str> = csv.lines().nth(2).unwrap().split(',').collect();
    // start, end, origin, shift_min, shape, rt_shift_min: the reference explains the whole drift, the apex search adds nothing, the peak is the same
    assert_eq!(
        (late[6], late[7], late[13], late[16], late[18], late[20]),
        ("3.1", "3.5", "applied", "0.000", "1.000", "0.3")
    );
    let s = run(&[&args[..], &["--rt-ref", "300.2@5", "--shifts"]].concat());
    let s = String::from_utf8(s.stdout).unwrap();
    assert!(
        s.contains(r#""a":3.1,"b":3.5,"shift":0.3,"found_shift":0,"origin":"applied""#),
        "{s}"
    );
    // the app's op is the same bytes (the flag is the document's max_shift there); without the reference the move is refused
    let files = std::fs::read_to_string(&tp).unwrap();
    let doc = r#"{"windows":[{"file":0,"tr":0,"a":2.8,"b":3.2,"follow":true}],"max_shift":0.1}"#;
    let app = mzlab_core::manint_rtref::table_any(&files, doc, false, "", "300.2@5", "").unwrap();
    assert_eq!(app, csv);
    let plain = String::from_utf8(run(&args).stdout).unwrap();
    assert!(plain.lines().nth(2).unwrap().contains(",2.8,3.2,"));
    assert!(plain.contains(",too_far,"), "{plain}");
}
