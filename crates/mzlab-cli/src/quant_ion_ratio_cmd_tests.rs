//! `quant ion-ratio` on invented MRM files: two standards with a qualifier at half the quantifier, a sample on the same ratio and one far off.

use super::run;

fn b64(v: &[f64]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    let mut s = String::new();
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() {
                A[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    s
}

fn peak(h: f64) -> Vec<f64> {
    (0..60)
        .map(|i| 50.0 + h * (-((i as f64 * 0.05 - 1.5) / 0.15).powi(2)).exp())
        .collect()
}

fn mzml(dir: &std::path::Path, name: &str, quant: f64, qual: f64) -> String {
    let t: Vec<f64> = (0..60).map(|i| i as f64 * 0.05).collect();
    let arr = |acc: &str, v: &[f64]| {
        format!("<binaryDataArray encodedLength=\"1\"><cvParam accession=\"MS:1000523\" name=\"64-bit float\"/><cvParam accession=\"{acc}\" name=\"x\"/><binary>{}</binary></binaryDataArray>", b64(v))
    };
    let chrom = |i: usize, id: &str, y: &[f64]| {
        format!("<chromatogram index=\"{i}\" id=\"{id}\" defaultArrayLength=\"60\"><cvParam accession=\"MS:1001473\" name=\"x\"/><binaryDataArrayList count=\"2\">{}{}</binaryDataArrayList></chromatogram>", arr("MS:1000595", &t), arr("MS:1000515", y))
    };
    let xml = format!(
        "<mzML><run><chromatogramList count=\"2\">{}{}</chromatogramList></run></mzML>",
        chrom(0, "SRM SIC Q1=300.1 Q3=100.1 CE=20 sample=1", &peak(quant)),
        chrom(1, "SRM SIC Q1=300.1 Q3=200.1 CE=20 sample=1", &peak(qual))
    );
    let f = dir.join(name);
    std::fs::write(&f, xml).unwrap();
    f.display().to_string()
}

fn files(tag: &str) -> Vec<String> {
    let d = std::env::temp_dir().join(format!("mzlab_ionratio_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    vec![
        mzml(&d, "s1.mzML", 1.0e4, 5.0e3),
        mzml(&d, "s2.mzML", 2.0e4, 1.0e4),
        mzml(&d, "ok.mzML", 1.5e4, 7.5e3),
        mzml(&d, "off.mzML", 1.5e4, 1.2e4),
    ]
}

fn go(f: &[String], extra: &[&str]) -> crate::Outcome {
    let mut a = f.to_vec();
    a.extend(["--standards", "s1.mzML,s2.mzML"].map(String::from));
    a.extend(extra.iter().map(|s| s.to_string()));
    run(a)
}

#[test]
fn a_sample_on_the_standards_ratio_passes_and_one_far_off_fails() {
    let o = go(&files("csv"), &[]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let t = String::from_utf8(o.stdout).unwrap();
    let row = |n: &str| t.lines().find(|l| l.starts_with(n)).unwrap().to_string();
    assert!(row("ok.mzML").ends_with(",pass,pass,pass"), "{t}");
    assert!(row("off.mzML").ends_with(",fail,fail,fail"), "{t}");
    assert!(row("s1.mzML").starts_with("s1.mzML,standard,"), "{t}");
}

#[test]
fn json_names_its_schema_and_without_standards_it_is_a_usage_error() {
    let f = files("json");
    let o = go(&f, &["--json"]);
    let t = String::from_utf8(o.stdout).unwrap();
    assert!(
        t.contains("\"schema\":\"ion-ratio/1\"")
            && t.contains("\"ratio_tol_eu\"")
            && t.contains("\"ratio_ok_40\""),
        "{t}"
    );
    assert_eq!(run(f).code, 2);
}

#[test]
fn the_csv_prints_the_verdict_the_engine_decided_not_one_from_rounded_numbers() {
    // rounded 0.5224 against 0.4018 is outside ±30 %, but the engine decided on the unrounded ratio and said pass
    let doc = mzlab_core::json::parse(
        br#"{"rows":[{"file":"x.mzML","type":"sample","ratios":{"300>200":0.5224},"ratio_ok_each":{"300>200":{"fixed":true,"eu":false,"eu40":null}}}],"ratio_ref":{"300>200":0.4018},"ratio_tol_eu":{"300>200":0.25}}"#,
    )
    .unwrap();
    let t = super::csv(&doc);
    assert!(t.lines().nth(1).unwrap().ends_with(",pass,fail,n/a"), "{t}");
}

#[test]
fn two_files_with_one_name_in_two_folders_are_told_apart() {
    let d = std::env::temp_dir().join(format!("mzlab_ionratio_dup_{}", std::process::id()));
    let (a, b) = (d.join("standard"), d.join("sample"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    let std = mzml(&a, "run.mzML", 1.0e4, 5.0e3);
    let smp = mzml(&b, "run.mzML", 1.5e4, 1.2e4);
    let args = |s: &str| vec![std.clone(), smp.clone(), "--standards".into(), s.into()];
    // the bare name would make both files standards: refused with a clear error
    let o = run(args("run.mzML"));
    assert_eq!(o.code, 2, "{}", o.stderr);
    assert!(o.stderr.contains("more than one file"), "{}", o.stderr);
    // the end of the path is enough, whatever folder stands in front
    let o = run(args("standard/run.mzML"));
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(String::from_utf8(o.stdout)
        .unwrap()
        .contains(&format!("{std},standard,")));
    // the full path picks one of them; the rows carry the paths
    let o = run(args(&std));
    assert_eq!(o.code, 0, "{}", o.stderr);
    let t = String::from_utf8(o.stdout).unwrap();
    assert!(t.contains(&format!("{std},standard,")), "{t}");
    assert!(t.contains(&format!("{smp},sample,")), "{t}");
}

#[test]
fn a_standard_that_is_none_of_the_files_is_refused_with_the_names() {
    let mut a = files("typo").to_vec();
    a.extend(["--standards", "s1.mzML,s3.mzML"].map(String::from));
    let o = run(a);
    assert_eq!(o.code, 5, "{}", o.stderr);
    assert!(o.stdout.is_empty());
    assert!(
        o.stderr.contains("s3.mzML is none of the files"),
        "{}",
        o.stderr
    );
    assert!(o.stderr.contains("off.mzML"), "{}", o.stderr);
}

#[test]
fn an_empty_list_or_an_endless_window_is_refused_and_a_name_may_hold_commas() {
    let f = files("list");
    for list in ["", " , "] {
        let mut a = f.clone();
        a.extend(["--standards", list].map(String::from));
        let o = run(a);
        assert_eq!(o.code, 2, "{list:?}: {}", o.stderr);
        assert!(o.stdout.is_empty());
    }
    assert_eq!(go(&f, &["--rt-tol", "inf"]).code, 2);
    let d = std::env::temp_dir().join(format!("mzlab_ionratio_comma_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let a = vec![
        mzml(&d, "S1, day 2.mzML", 1.0e4, 5.0e3),
        mzml(&d, "s2.mzML", 2.0e4, 1.0e4),
        mzml(&d, "x.mzML", 1.5e4, 7.5e3),
        "--standards".into(),
        "s2.mzML, S1, day 2.mzML".into(),
    ];
    let o = run(a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let t = String::from_utf8(o.stdout).unwrap();
    assert_eq!(t.matches(",standard,").count(), 2, "{t}");
    assert!(t.contains("\n\"S1, day 2.mzML\",standard,"), "{t}");
}

/// `2,4-D`: a name with a comma stays one cell, so every row has the columns of the header.
#[test]
fn a_transition_with_a_comma_is_one_cell() {
    let doc = mzlab_core::json::parse(
        br#"{"ratio_ref":{"2,4-X qual":0.5},"rows":[{"file":"a,b.mzML","type":"sample","ratios":{"2,4-X qual":0.51}}]}"#,
    )
    .unwrap();
    let row = "\"a,b.mzML\",sample,\"2,4-X qual\",0.51,0.5,,n/a,n/a,n/a\n";
    assert_eq!(super::csv(&doc).lines().nth(1), Some(row.trim_end()));
}

#[path = "../../mzlab-lettori/tests/common/ole.rs"]
mod ole;
#[path = "../../mzlab-lettori/tests/common/shimadzu.rs"]
mod shimadzu;

/// The file of a maker is read as it is, with the compounds of its method; before, only an mzML was.
#[test]
fn the_file_of_a_maker_is_read_without_a_conversion() {
    let d = tempfile::tempdir().unwrap();
    let two: &[(u32, i32)] = &[(1_502_000, -18_000), (1_502_000, -27_000)];
    let run_ = shimadzu::lcd_tlm_method(
        9,
        &[("Alfa", two), ("Beta", &two[..1]), ("Gamma", &two[..1])],
    );
    let f: Vec<String> = ["s1.lcd", "s2.lcd"]
        .iter()
        .map(|n| {
            let p = d.path().join(n);
            std::fs::write(&p, &run_).unwrap();
            p.display().to_string()
        })
        .collect();
    let mut a = f.clone();
    a.extend(["--standards", "s1.lcd", "--json"].map(String::from));
    let o = run(a);
    let text = String::from_utf8(o.stdout).unwrap();
    assert_eq!(o.code, 0, "{text} {}", o.stderr);
    assert!(
        text.contains("s2.lcd") && text.contains("300.1>150.2 #4"),
        "{text}"
    );
}
