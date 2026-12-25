//! The table of «Integrate peaks in all selected files»: a channel has the peak of the analyte in every sample (`auto`) and lone peaks of one sample at other
//! times (`unmatched`), which were a second peak of the analyte and stopped the whole line; two matched peaks in one sample stop only that sample; a dilution applied is in the log.

use super::{line, note_of, run};
use mzlab_core::json::Value;

const HEAD: &str = "channel,sample,label,area,height,snr,start_min,end_min,origin\n";
const STDS: &str =
    "sample,concentration,role\ns1,1,standard\ns2,2,standard\ns3,4,standard\nb,,blank\nu,,sample\n";

fn table(label: &str) -> String {
    format!(
        "{HEAD}200>100,s1,,100,9,9,1,2,auto\n200>100,s2,,200,9,9,1,2,auto\n200>100,s3,,400,9,9,1,2,auto\n200>100,b,,5,9,9,1,2,auto\n\
         200>100,b,,70,9,9,4,5,unmatched\n200>100,b,{label},80,9,9,6,7,unmatched\n200>100,u,,90,9,9,6,7,unmatched\n"
    )
}

fn rows(doc: &Value, reason: &str) -> Vec<(String, String)> {
    let text = |l: &Value, k: &str| l.get(k).and_then(Value::str).unwrap_or("").to_string();
    let log = doc.get("log").unwrap().arr().iter();
    log.filter(|l| l.get("reason").and_then(Value::str) == Some(reason))
        .map(|l| (text(l, "sample"), text(l, "note")))
        .collect()
}

#[test]
fn a_lone_peak_of_another_time_is_left_out_and_logged() {
    let (doc, csv, warn) = run(&[("weight", "1")], &table(""), STDS);
    let b: Vec<&str> = line(&csv, "200>100,b,").split(',').collect();
    assert!((b[7].parse::<f64>().unwrap() - 0.05).abs() < 1e-9, "{csv}");
    assert_eq!(note_of(line(&csv, "200>100,u,")), "no_response");
    let want = [("b", "line 6"), ("b", "line 7"), ("u", "line 8")];
    let want: Vec<_> = want.map(|(a, b)| (a.to_string(), b.to_string())).into();
    assert_eq!(rows(&doc, "unmatched_peak"), want);
    assert!(warn.contains(&"warn.flow.curve.unmatched".to_string()));
}

#[test]
fn a_lone_peak_the_user_named_is_an_analyte() {
    let (_, csv, _) = run(&[("weight", "1")], &table("other"), STDS);
    assert_eq!(note_of(line(&csv, "other,b,")), "no_curve");
}

#[test]
fn a_channel_with_only_lone_peaks_keeps_them() {
    let resp = format!(
        "{HEAD}200>100,s1,,100,9,9,1,2,unmatched\n200>100,s2,,200,9,9,3,4,unmatched\n200>100,s3,,400,9,9,5,6,unmatched\n"
    );
    let (doc, _, _) = run(&[("weight", "1")], &resp, STDS);
    let c = doc.get("curves").unwrap().at(0).unwrap();
    assert_eq!(c.get("n").and_then(Value::f64), Some(3.0));
    assert!(rows(&doc, "unmatched_peak").is_empty());
}

/// A total or a row without a sample is no peak of the channel: the lone peaks of the standards are then the only ones, and they stay.
#[test]
fn a_total_or_a_row_without_a_sample_does_not_drop_the_lone_peaks() {
    let lone = "200>100,s1,,100,9,9,1,2,unmatched\n200>100,s2,,200,9,9,3,4,unmatched\n200>100,s3,,400,9,9,5,6,unmatched\n";
    for extra in ["200>100,,,50,9,9,1,2,auto\n", "200>100,sum,,700,,,,,auto\n"] {
        let (doc, _, _) = run(&[("weight", "1")], &format!("{HEAD}{extra}{lone}"), STDS);
        let c = doc.get("curves").unwrap().at(0).unwrap();
        assert_eq!(c.get("n").and_then(Value::f64), Some(3.0), "{extra}");
        assert!(rows(&doc, "unmatched_peak").is_empty(), "{extra}");
    }
}

/// A quoted name of the header may hold a `;`: the file is still cut at its commas.
#[test]
fn a_quoted_semicolon_in_the_header_is_no_delimiter() {
    let stds = "sample,concentration,role,\"note; free text\"\ns1,1,standard,\ns2,2,standard,\ns3,4,standard,x\n";
    let resp = "sample,name,area,\"id;\t\"\ns1,A,100,\ns2,A,200,\ns3,A,400,1\n";
    let (doc, _, _) = run(&[("weight", "1")], resp, stds);
    let c = doc.get("curves").unwrap().at(0).unwrap();
    assert_eq!(c.get("n").and_then(Value::f64), Some(3.0));
}

#[test]
fn a_dilution_is_in_the_log() {
    let stds = "sample,concentration,role,dilution\ns1,1,standard,\ns2,2,standard,1\ns3,4,standard,\nb,,blank,\nu,,sample,10\n";
    let resp = table("").replace(
        "200>100,u,,90,9,9,6,7,unmatched",
        "200>100,u,,90,9,9,1,2,auto",
    );
    let (doc, csv, _) = run(&[("weight", "1")], &resp, stds);
    let u: Vec<&str> = line(&csv, "200>100,u,").split(',').collect();
    assert!((u[7].parse::<f64>().unwrap() - 9.0).abs() < 1e-9, "{csv}");
    assert_eq!(
        rows(&doc, "dilution"),
        [("u".to_string(), "10".to_string())]
    );
}

/// An isomer beside the analyte in s2 and u: the two samples have no number, the line of the others and the other channel stand.
#[test]
fn several_peaks_in_one_sample_stop_that_sample_only() {
    let resp = format!(
        "{HEAD}200>100,s1,,100,9,9,1,2,auto\n200>100,s2,,200,9,9,1,2,auto\n200>100,s2,,55,9,9,3,4,auto\n200>100,s3,,400,9,9,1,2,auto\n\
         200>100,u,,90,9,9,1,2,auto\n200>100,u,,91,9,9,3,4,auto\n200>100,u,,92,9,9,5,6,auto\n\
         300>100,s1,,10,9,9,1,2,auto\n300>100,s2,,20,9,9,1,2,auto\n300>100,s3,,40,9,9,1,2,auto\n300>100,u,,30,9,9,1,2,auto\n"
    );
    let (doc, csv, warn) = run(&[("weight", "1")], &resp, STDS);
    let c = doc.get("curves").unwrap().at(0).unwrap();
    assert_eq!(c.get("n").and_then(Value::f64), Some(2.0));
    assert_eq!(note_of(line(&csv, "200>100,s2,")), "several_peaks");
    let u: Vec<&str> = line(&csv, "200>100,u,").split(',').collect();
    assert!(u[4].is_empty() && u[7].is_empty(), "{csv}");
    assert_eq!((u[10], u[11]), ("several_peaks", "detected"));
    let other: Vec<&str> = line(&csv, "300>100,u,").split(',').collect();
    assert!((other[7].parse::<f64>().unwrap() - 3.0).abs() < 1e-9);
    let want = [("s2", "2"), ("u", "3")].map(|(a, b)| (a.to_string(), b.to_string()));
    assert_eq!(rows(&doc, "several_peaks")[..2], want);
    assert!(warn.contains(&"warn.flow.curve.several".to_string()));
    // no standard left: the note still says what to correct
    let all = resp
        .replace("200>100,s3,", "200>100,s2,")
        .replace("200>100,s1,", "200>100,s2,");
    let (_, csv, _) = run(&[("weight", "1")], &all, STDS);
    assert_eq!(note_of(line(&csv, "200>100,s2,")), "several_peaks");
    assert_eq!(note_of(line(&csv, "200>100,u,")), "several_peaks");
    // as the internal standard: no ratio in those samples
    let (_, csv, _) = run(&[("weight", "1"), ("istd", "200>100")], &resp, STDS);
    assert_eq!(note_of(line(&csv, "300>100,s2,")), "several_peaks");
    assert_ne!(note_of(line(&csv, "300>100,s1,")), "several_peaks");
    // the same rows in a table without bounds, written by hand, are a mistake
    let hand = "analyte,sample,area\nA,s1,1\nA,s1,2\n";
    let e = super::super::curve_text(&[], hand.as_bytes(), STDS.as_bytes()).unwrap_err();
    assert_eq!(e.key, "err.flow.curve.duplicate");
}
