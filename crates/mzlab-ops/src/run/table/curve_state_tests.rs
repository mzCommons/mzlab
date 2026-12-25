//! The value state and the S/N of every concentration row of `quant.curve@1` (AU-3): `detected`, `below_loq`, `absent` and `na`, and the S/N of the peak.

use super::tests::{exact, line, note_of, run};
use super::*;

/// The `state` and `sn` of a row, before the five ratio fields.
fn state_sn(line: &str) -> (&str, &str) {
    let mut f = line.rsplit(',').skip(5);
    let sn = f.next().unwrap_or("");
    (f.next().unwrap_or(""), sn)
}

#[test]
fn every_row_has_a_state_and_the_s_n_of_its_peak() {
    let (r, s) = exact();
    let (doc, csv, _) = run(&[], &r, &s);
    assert!(CSV_HEAD.contains(",note,state,sn,ion_ratio,"));
    for pt in doc
        .get("curves")
        .unwrap()
        .at(0)
        .unwrap()
        .get("points")
        .unwrap()
        .arr()
    {
        assert_eq!(pt.get("state").and_then(Value::str), Some("detected"));
        let (x, sn) = (
            pt.get("x").and_then(Value::f64).unwrap(),
            pt.get("sn").and_then(Value::f64).unwrap(),
        );
        assert_eq!(sn, 6.0 * x);
    }
    // a number under the range is `below_loq`; the others were measured, and a peak without a value in the S/N column leaves it empty
    assert_eq!(state_sn(line(&csv, "A,b,blank,")), ("below_loq", ""));
    assert_eq!(state_sn(line(&csv, "A,u2,")), ("detected", ""));
    assert_eq!(state_sn(line(&csv, "A,s2,")), ("detected", "12"));
}

#[test]
fn a_sample_without_a_peak_or_without_a_row_has_its_own_state() {
    let (r, mut s) = exact();
    // u3: the integration found no peak (flag no_peak, S/N kept as evidence); u4 is in the standards table but not in the responses
    let mut r: String = r
        .lines()
        .enumerate()
        .map(|(i, l)| {
            if i == 0 {
                format!("{l},peak\n")
            } else {
                format!("{l},ok\n")
            }
        })
        .collect();
    r += "u3,A,,,2.5,no_peak\n";
    s += "u3;;;;sample\nu4;;;;sample\n";
    let (_, csv, _) = run(&[], &r, &s);
    assert_eq!(state_sn(line(&csv, "A,u3,")), ("absent", "2.5"));
    assert_eq!(note_of(line(&csv, "A,u3,")), "no_response");
    assert_eq!(state_sn(line(&csv, "A,u4,")), ("na", ""));
    assert_eq!(note_of(line(&csv, "A,u4,")), "no_response");
}

/// The table of the integrations has no `peak` column: a window carried to a sample without a peak there has `origin` `no_peak`, and the area of the
/// noise in it is neither an amount nor an internal standard.
#[test]
fn a_window_without_a_peak_gives_no_amount_and_no_internal_standard() {
    let table = "sample,channel,area,height,snr,start_min,end_min,origin\n\
        s1,A,100,10,50,1,2,manual\ns1,IS,1000,100,90,1,2,manual\n\
        s2,A,200,20,60,1,2,applied\ns2,IS,1000,100,90,1,2,shifted\n\
        s3,A,400,40,70,1,2,applied\ns3,IS,1000,100,90,1,2,applied\n\
        empty,A,30,3,0.6,1,2,no_peak\nempty,IS,2,1,0.4,1,2,no_peak\n\
        noIs,A,30,3,40,1,2,applied\nnoIs,IS,2,1,0.4,1,2,no_peak\n";
    let stds = "sample;concentration;unit;role\ns1;1;mg/L;std\ns2;2;mg/L;std\ns3;4;mg/L;std\n";
    let (_, csv, _) = run(&[], table, stds);
    let empty = line(&csv, "A,empty,");
    assert_eq!(
        (note_of(empty), state_sn(empty)),
        ("no_response", ("absent", "0.6"))
    );
    let (_, csv, _) = run(&[("istd", "IS")], table, stds);
    assert_eq!(note_of(line(&csv, "A,noIs,")), "no_istd");
    assert_eq!(state_sn(line(&csv, "A,empty,")).0, "absent");
    assert_eq!(note_of(line(&csv, "A,s2,")), "ok");
}

/// The table of `quant targets` (`file`, `id`, `sn`, `state`) is read as it is: a peak under the thresholds is not a response unless the user accepts it,
/// and its row says `forced`.
#[test]
fn the_table_of_the_targets_is_read_with_its_states() {
    let table = "file,id,area,height,sn,rt,flag,state\n\
        s1,A,100,10,50,2,ok,detected\ns2,A,200,20,60,2,ok,detected\ns3,A,400,40,70,2,ok,detected\n\
        s4,A,9000,40,1.5,2,below_threshold,forced\nu,A,300,30,65,2,ok,detected\ne,A,,,,,no_peak,absent\n";
    let stds = "sample;concentration;unit;role\ns1;1;mg/L;std\ns2;2;mg/L;std\ns3;4;mg/L;std\ns4;8;mg/L;std\n";
    let (doc, csv, _) = run(&[], table, stds);
    let u: Vec<&str> = line(&csv, "A,u,").split(',').collect();
    assert!((u[7].parse::<f64>().unwrap() - 3.0).abs() < 1e-9, "{csv}");
    let s4 = line(&csv, "A,s4,");
    assert_eq!(
        (note_of(s4), state_sn(s4)),
        ("no_response", ("forced", "1.5"))
    );
    assert_eq!(state_sn(line(&csv, "A,e,")).0, "absent");
    let log = |d: &Value| {
        let l = d.get("log").unwrap().arr();
        let r = l
            .iter()
            .find(|r| r.get("sample").and_then(Value::str) == Some("s4"));
        r.and_then(|r| r.get("choice"))
            .and_then(Value::str)
            .map(String::from)
    };
    assert_eq!(log(&doc).as_deref(), Some("treated_as_no_response"));
    let (doc, csv, _) = run(&[("states", "detected,forced")], table, stds);
    assert_eq!(state_sn(line(&csv, "A,s4,")).0, "forced");
    assert_eq!(line(&csv, "A,s4,").split(',').nth(4), Some("9000"));
    assert_eq!(log(&doc).as_deref(), Some("kept"));
}

/// Isotope dilution: every analyte over its own labelled standard, an analyte without one over none, whatever the standard of the others is.
#[test]
fn each_analyte_is_divided_by_its_own_internal_standard() {
    let mut table = String::from("sample,channel,area,height,snr,start_min,end_min,origin\n");
    for (s, x) in [("s1", 1.0), ("s2", 2.0), ("s3", 4.0), ("u", 3.0)] {
        for (a, y) in [
            ("A", 100.0 * x),
            ("DA", 50.0),
            ("B", 300.0 * x),
            ("DB", 100.0),
            ("C", 7.0 * x),
        ] {
            table += &format!("{s},{a},{y},1,50,1,2,manual\n");
        }
    }
    let stds = "sample;concentration;unit;role\ns1;1;mg/L;std\ns2;2;mg/L;std\ns3;4;mg/L;std\n";
    let own = mzlab_core::json::parse(br#"[["","DA"],["B","DB"],["C",""]]"#).unwrap();
    let own = [("istd".to_string(), own)];
    let (json, _, _) = curve_text(&own, table.as_bytes(), stds.as_bytes()).unwrap();
    let doc = mzlab_core::json::parse(json.as_bytes()).unwrap();
    let lines: Vec<_> = (doc.get("curves").unwrap().arr().iter())
        .map(|c| {
            let text = |k: &str| c.get(k).and_then(|v| v.str()).unwrap_or("").to_string();
            (
                text("analyte"),
                text("istd"),
                c.get("b").and_then(|v| v.f64()).unwrap().round(),
            )
        })
        .collect();
    let want = [("A", "DA", 2.0), ("B", "DB", 3.0), ("C", "", 7.0)];
    assert_eq!(
        lines,
        want.map(|(a, s, b)| (a.to_string(), s.to_string(), b))
    );
}

#[test]
fn an_excluded_unknown_or_qc_is_marked_and_logged_not_silently_kept() {
    let (r, s) = exact();
    // q1 is a QC; v1 has a response but no row in the standards table
    let r = format!("{r}q1,A,600,,\nv1,A,600,,\n");
    let s = format!("{s}q1;QC1;10;ng/mL;qc\n");
    let (doc, csv, warn) = run(
        &[("exclude", "A|u1|bad vial;A|q1|carry-over;A|v1|dropped")],
        &r,
        &s,
    );
    for id in ["u1", "q1", "v1"] {
        assert_eq!(
            note_of(line(&csv, &format!("A,{id},"))),
            "excluded_by_user",
            "{id}"
        );
        let logged = doc.get("log").unwrap().arr().iter().filter(|l| {
            l.get("reason").and_then(Value::str) == Some("excluded_by_user")
                && l.get("sample").and_then(Value::str) == Some(id)
        });
        assert_eq!(logged.count(), 1, "{id}");
    }
    assert!(warn.contains(&"warn.flow.curve.excluded".to_string()));
}

#[test]
fn an_excluded_internal_standard_peak_gives_no_ratio_and_is_logged() {
    let (r, s) = exact();
    let r = r
        .lines()
        .map(|l| {
            if l.starts_with("sample") {
                l.to_string()
            } else {
                format!("{l}\n{}", l.replacen(",A,", ",IS,", 1))
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let (doc, csv, _) = run(&[("istd", "IS"), ("exclude", "IS|u1|clogged")], &r, &s);
    assert_eq!(note_of(line(&csv, "A,u1,")), "no_istd");
    let logged = doc.get("log").unwrap().arr().iter().any(|l| {
        l.get("reason").and_then(Value::str) == Some("excluded_by_user")
            && l.get("analyte").and_then(Value::str) == Some("IS")
            && l.get("sample").and_then(Value::str) == Some("u1")
    });
    assert!(logged, "the exclusion of the IS peak is in the log");
}

#[test]
fn an_exclusion_of_a_row_with_no_response_is_still_logged() {
    let (r, mut s) = exact();
    // u4 is in the standards table but has no response row; `*` names every analyte
    s += "u4;;;;sample\n";
    let (doc, csv, warn) = run(&[("exclude", "A|u4|no injection;*|u1|bad vial")], &r, &s);
    for id in ["u4", "u1"] {
        let logged = doc.get("log").unwrap().arr().iter().filter(|l| {
            l.get("reason").and_then(Value::str) == Some("excluded_by_user")
                && l.get("sample").and_then(Value::str) == Some(id)
        });
        assert_eq!(logged.count(), 1, "{id}");
    }
    assert_eq!(note_of(line(&csv, "A,u1,")), "excluded_by_user");
    assert!(warn.contains(&"warn.flow.curve.excluded".to_string()));
}
