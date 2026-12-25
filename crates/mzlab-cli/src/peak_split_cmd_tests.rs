//! `mzlab-cli peak split` on the SIM `.wiff` of `tools/wiff_sim.py` (skipped without python3): one window over the isomer pair of ionC in
//! sample B finds one valley between the two apexes the writer put; cut there it gives two `drop` rows whose areas add up to the whole window,
//! the bytes of `peak table` for the same window with `splits`; bad settings fail.

use std::path::Path;

use mzlab_core::json::parse;

use crate::execute;

/// `set` items are `name=value`, passed as `--name value`.
fn run(file: &Path, set: &[&str]) -> crate::Outcome {
    let mut a = vec![
        "peak".to_string(),
        "split".to_string(),
        file.to_string_lossy().into_owned(),
    ];
    for s in set {
        let (k, v) = s.split_once('=').unwrap_or((s, ""));
        a.push(format!("--{k}"));
        a.push(v.to_string());
    }
    execute(&a)
}

fn text(o: &crate::Outcome) -> String {
    assert_eq!(o.code, 0, "{}", o.stderr);
    String::from_utf8(o.stdout.clone()).unwrap()
}

// from zero the valley keeps the counts the Hp/Hv is made of; over the edges it is on the baseline and there is none
const PAIR: [&str; 5] = ["file=2", "tr=2", "a=6.33", "b=7.05", "baseline=zero"];

/// The SIM `.wiff` in a fresh folder, or None (SKIP) without python3.
fn sim(tag: &str) -> Option<std::path::PathBuf> {
    let d = std::env::temp_dir().join(format!("mzlab_cli_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/wiff_sim.py");
    let made = std::process::Command::new("python3")
        .arg(script)
        .arg(&d)
        .output()
        .ok()
        .filter(|o| o.status.success());
    if made.is_none() {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 not available"
        );
        eprintln!("SKIP peak split: python3 not available");
        return None;
    }
    Some(d)
}

/// `peak table` of one windows JSON on the `.wiff`.
fn table(d: &Path, windows: &str) -> String {
    let w = d.join("w.json");
    std::fs::write(&w, windows).unwrap();
    text(&execute(&[
        "peak".into(),
        "table".into(),
        d.join("sim3.wiff").to_string_lossy().into_owned(),
        "--windows".into(),
        w.display().to_string(),
    ]))
}

#[test]
fn the_isomer_pair_splits_once_and_its_parts_add_up() {
    let Some(d) = sim("valley") else { return };
    let wiff = d.join("sim3.wiff");
    let truth = parse(&std::fs::read(d.join("sim3.json")).unwrap()).unwrap();
    let apex = |k: usize| {
        truth.get("picchi").unwrap().arr()[2].arr()[2].arr()[k]
            .f64()
            .unwrap()
    };
    let v = text(&run(&wiff, &PAIR));
    let at: Vec<f64> = parse(v.as_bytes())
        .unwrap()
        .get("splits")
        .unwrap()
        .arr()
        .iter()
        .map(|x| x.f64().unwrap())
        .collect();
    assert_eq!(at.len(), 1, "{v}");
    assert!(
        at[0] > apex(0).min(apex(1)) && at[0] < apex(0).max(apex(1)),
        "{v}"
    );
    let cut = format!("split={}", at[0]);
    let parts = text(&run(&wiff, &[&PAIR[..], &[cut.as_str()]].concat()));
    assert_eq!(
        parts,
        text(&run(&wiff, &[&PAIR[..], &["split=auto"]].concat())),
        "auto cuts at the valleys found"
    );
    let rows: Vec<Vec<&str>> = parts
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect())
        .collect();
    assert_eq!(rows.len(), 2, "{parts}");
    assert!(
        rows.iter()
            .all(|r| r[11] == "drop" && r[12].parse::<f64>().unwrap() > 1.0),
        "{parts}"
    );
    let whole = table(
        &d,
        r#"[{"file":2,"tr":2,"a":6.33,"b":7.05,"baseline":"zero"}]"#,
    );
    let area = |r: &Vec<&str>| r[5].parse::<f64>().unwrap();
    let total: f64 = whole
        .lines()
        .nth(1)
        .map(|l| area(&l.split(',').collect()))
        .unwrap();
    let sum: f64 = rows.iter().map(area).sum();
    assert!((sum - total).abs() <= 1e-4 * total, "{sum} vs {total}");
    let split = format!(
        r#"[{{"file":2,"tr":2,"a":6.33,"b":7.05,"baseline":"zero","splits":[{}]}}]"#,
        at[0]
    );
    assert_eq!(
        parts,
        table(&d, &split),
        "the bytes of peak table for the same window"
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn full_depth_finds_no_valley_and_bad_settings_fail() {
    let Some(d) = sim("valley_bad") else { return };
    let wiff = d.join("sim3.wiff");
    assert_eq!(
        text(&run(&wiff, &[&PAIR[..], &["depth=1"]].concat())),
        "{\"splits\":[]}\n"
    );
    for bad in [
        &["tr=2", "a=6.33"][..],
        &[&PAIR[..], &["depth=2"]].concat(),
        &[&PAIR[..], &["baseline=valley"]].concat(),
        &[&PAIR[..], &["line=1,2"]].concat(),
        &["file=9", "tr=0", "a=1", "b=2"],
        // a place in a list is a whole number: 0.5 is not the first sample
        &["file=0.5", "tr=0", "a=1", "b=2"],
        &["file=0", "tr=-1", "a=1", "b=2"],
    ] {
        assert_ne!(run(&wiff, bad).code, 0, "{bad:?}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// The help says `label` is column 4, as in the header of the table.
#[test]
fn help_names_label_as_column_four() {
    let index = mzlab_core::manint::HEAD
        .trim_end()
        .split(',')
        .position(|c| c == "label")
        .unwrap();
    let h = String::from_utf8(run(Path::new("--help"), &[]).stdout).unwrap();
    assert!(h.contains(&format!("column {}, label", index + 1)), "{h}");
}
