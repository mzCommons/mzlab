//! The calibration line from the sample table (`curve_route`) on `tests/data/quan_curve`: the same bytes as the line from a standards CSV written by
//! hand, and the answer kept as a golden file that the app and the site are compared with (`MZLAB_UPDATE_GOLDEN=1` rewrites it).

use mzlab_core::json::{Out, Value};

use super::curve_route::{answer, route};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/data/quan_curve/");

fn read(n: &str) -> String {
    std::fs::read_to_string(format!("{DIR}{n}"))
        .unwrap()
        .replace("\r\n", "\n")
}

fn body(params: &str) -> String {
    let mut o = Out::default();
    o.raw("{\"params\":").raw(params);
    o.raw(",\"responses\":").str(&read("peaks.csv"));
    o.raw(",\"standards\":").str(&read("samples.json"));
    o.raw("}");
    o.0
}

const PARAMS: &str = r#"{"istd":"IS","weight":"1/x","exclude":"A|std5|tip clogged"}"#;

#[test]
fn the_sample_table_gives_the_line_of_the_same_standards_written_by_hand() {
    let by_hand = "sample,concentration,unit,role\nstd1,1,ng/mL,standard\nstd2,2,ng/mL,standard\nstd3,5,ng/mL,standard\n\
                   std4,10,ng/mL,standard\nstd5,20,ng/mL,standard\nblank1,,,blank\nqc1,8,ng/mL,qc\nu1,,,sample\nu2,,,sample\nu3,,,sample\nstd6,,,sample\n";
    let params = match mzlab_core::json::parse(PARAMS.as_bytes()).unwrap() {
        Value::Obj(o) => o,
        _ => unreachable!(),
    };
    let want = answer(&params, read("peaks.csv").as_bytes(), by_hand.as_bytes()).unwrap();
    let got = route(&body(PARAMS)).unwrap();
    let csv = |text: &str| {
        let doc = mzlab_core::json::parse(text.as_bytes()).unwrap();
        doc.get("concentrations")
            .and_then(Value::str)
            .unwrap()
            .to_string()
    };
    assert_eq!(csv(&got), csv(&want));
    assert!(got.contains("missing_concentration"));
    assert!(got.contains("warn.flow.curve.missingConcentration"));
    assert!(!want.contains("missing_concentration"));
}

#[test]
fn the_answer_is_the_golden_file() {
    let got = route(&body(PARAMS)).unwrap();
    let path = format!("{DIR}answer.json");
    if std::env::var_os("MZLAB_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &got).unwrap();
    }
    assert_eq!(got, read("answer.json"));
    assert!(
        got.contains("warn.flow.curve.unlisted"),
        "the name no file matches is said"
    );
}

#[test]
fn a_body_without_standards_is_refused_with_its_key() {
    let e = route(r#"{"responses":"sample,label,area\n"}"#).unwrap_err();
    assert_eq!(e.key, "err.flow.curve.standards");
}

#[test]
fn hash_standards_and_sum_sample_survive_the_round_trip() {
    let samples = read("samples.json")
        .replace("std1.mzML", "#s1.raw")
        .replace("std2.mzML", "#s2.raw")
        .replace("u1.mzML", "sum.mzML");
    let peaks = b"channel,sample,area,start_min,end_min\nA,#s1.raw,10,1,2\nA,#s2.raw,20,1,2\nA,sum,15,0,2\nA,sum,45,,\n";
    let standards = b"sample,concentration,unit,role\n# comment\n\"#s1.raw\",1,ng/mL,standard\n\"#s2.raw\",2,ng/mL,standard\nsum,,,sample\n";
    let got = answer(&[], peaks, samples.as_bytes()).unwrap();
    assert_eq!(got, answer(&[], peaks, standards).unwrap());
    let doc = mzlab_core::json::parse(got.as_bytes()).unwrap();
    let csv = doc.get("concentrations").and_then(Value::str).unwrap();
    let rows: Vec<_> = csv.lines().filter(|r| r.starts_with("A,sum,")).collect();
    assert_eq!(rows.len(), 1);
    let value = rows[0].split(',').nth(7).unwrap().parse::<f64>().unwrap();
    assert!((value - 1.5).abs() < 1e-9);
}

#[test]
fn whitespace_distinguishes_standard_names() {
    let samples = read("samples.json")
        .replace("std1.mzML", " std.mzML")
        .replace("std2.mzML", "std.mzML");
    let peaks = b"channel,sample,area\nA, std.mzML,10\nA,std.mzML,20\n";
    let standards =
        b"sample,concentration,unit,role\n std.mzML,1,ng/mL,standard\nstd.mzML,2,ng/mL,standard\n";
    let got = answer(&[], peaks, samples.as_bytes()).unwrap();
    assert_eq!(got, answer(&[], peaks, standards).unwrap());
    assert!(!got.contains("not_in_standards"));
    for (key, value) in [
        ("exclude", "A| std.mzML|test"),
        ("exclude_json", r#"[["A"," std.mzML","test"]]"#),
    ] {
        let params = [(key.into(), Value::Str(value.into()))];
        let result = answer(&params, peaks, samples.as_bytes()).unwrap();
        assert!(result.contains(r#"\"sample\":\" std.mzML\",\"choice\":\"excluded\""#));
        assert!(!result.contains(r#"\"sample\":\"std.mzML\",\"choice\":\"excluded\""#));
    }
    let padded = [("exclude".into(), Value::Str("A| std.mzML |tip".into()))];
    let exact = [("exclude".into(), Value::Str("A|std.mzML|tip".into()))];
    assert_eq!(
        answer(&padded, peaks, standards).unwrap(),
        answer(&exact, peaks, standards).unwrap()
    );
    let json = [(
        "exclude_json".into(),
        Value::Str(r#"[["A"," std.mzML ","tip"]]"#.into()),
    )];
    assert!(answer(&json, peaks, standards).is_err());
}

#[test]
fn standards_that_match_no_response_sample_keep_every_sample_as_an_unknown() {
    let peaks = b"channel,sample,area\nA,s1,10\nA,s2,20\n";
    let standards = b"sample,concentration,unit,role\nz1,1,ng/mL,standard\nz2,2,ng/mL,standard\n";
    let got = answer(&[], peaks, standards).unwrap();
    for s in ["s1", "s2"] {
        assert!(
            got.contains(&format!(
                r#"\"sample\":\"{s}\",\"choice\":\"treated_as_sample\",\"reason\":\"not_in_standards\""#
            )),
            "{got}"
        );
    }
    assert!(got.contains("warn.flow.curve.unlisted"), "{got}");
}
