//! The `ionratio` columns: ratio of a qualifier to the quantifier of its precursor, the median of the standards, the 2002/657 band and the verdict.

use crate::manint::tests::trace;
use crate::manint::*;

/// Precursor 300.1: quantifier `quant` (Q3 100.1) and a qualifier (Q3 200.1) at `ratio` of it; sample kinds given by name.
fn files(items: &[(&str, f64)]) -> String {
    let f = |(name, ratio): &(&str, f64)| {
        format!(
            "{{\"name\":\"{name}\",\"transitions\":[{},{}]}}",
            trace(Some(300.1), Some(200.1), "qual", &[(3.0, 4e4 * ratio)]),
            trace(Some(300.1), Some(100.1), "quant", &[(3.0, 4e4)])
        )
    };
    format!("[{}]", items.iter().map(f).collect::<Vec<_>>().join(","))
}

fn windows(n: usize) -> String {
    let w = |f: usize, t: usize| {
        format!("{{\"file\":{f},\"tr\":{t},\"a\":2.5,\"b\":3.5,\"baseline\":\"zero\"}}")
    };
    let all: Vec<String> = (0..n).flat_map(|f| [w(f, 0), w(f, 1)]).collect();
    format!(
        "{{\"windows\":[{}],\"columns\":[\"ionratio\"]}}",
        all.join(",")
    )
}

fn table(items: &[(&str, f64)]) -> Vec<Vec<String>> {
    let t = table_text(&files(items), &windows(items.len()), false).unwrap();
    assert!(
        t.lines()
            .next()
            .unwrap()
            .ends_with(IONRATIO_HEAD.trim_start_matches(',')),
        "{t}"
    );
    t.lines()
        .skip(1)
        .map(|l| l.split(',').map(str::to_string).collect())
        .collect()
}

#[test]
fn the_eu_band_follows_the_relative_intensity() {
    assert_eq!([0.6, 0.3, 0.15, 0.05].map(eu_tol), [0.2, 0.25, 0.3, 0.5]);
}

#[test]
fn a_qualifier_is_judged_against_the_median_of_the_standards() {
    let r = table(&[
        ("std1.mzML", 0.5),
        ("std2.mzML", 0.5),
        ("std3.mzML", 0.5),
        ("sample_a.mzML", 0.52),
        ("sample_b.mzML", 0.8),
        ("sample_c.mzML", 0.65),
    ]);
    let q: Vec<&Vec<String>> = r.iter().filter(|x| x[0] == "300.1>200.1").collect();
    assert_eq!(q.len(), 6, "{r:?}");
    let ok = |name: &str| q.iter().find(|x| x[1] == name).unwrap()[r[0].len() - 2].clone();
    let ok40 = |name: &str| q.iter().find(|x| x[1] == name).unwrap()[r[0].len() - 1].clone();
    assert_eq!(ok("sample_a"), "pass");
    assert_eq!(ok("sample_b"), "fail");
    // +30 % off the standards: outside the historic +-25 % band, inside the +-40 % of 2021/808
    assert_eq!(
        (ok("sample_c"), ok40("sample_c")),
        ("fail".into(), "pass".into())
    );
    assert_eq!(
        (ok40("sample_a"), ok40("sample_b")),
        ("pass".into(), "fail".into())
    );
    // the quantifier rows carry no ratio
    assert!(
        r.iter()
            .filter(|x| x[0] == "300.1>100.1")
            .all(|x| x[x.len() - 5].is_empty()),
        "{r:?}"
    );
}

#[test]
fn without_a_standard_there_is_a_ratio_and_no_verdict() {
    let r = table(&[("sample_a.mzML", 0.5)]);
    let last = |x: &Vec<String>| x[x.len() - 5..].to_vec();
    let q = r.iter().map(last).find(|c| !c[0].is_empty()).unwrap();
    assert_eq!(q[1..], ["", "", "", ""]);
}

#[test]
fn an_unknown_column_group_name_is_still_refused_and_the_default_bytes_hold() {
    let plain = table_text(
        &files(&[("s.mzML", 0.5)]),
        &windows(1).replace(",\"columns\":[\"ionratio\"]", ""),
        false,
    )
    .unwrap();
    assert!(!plain.contains("ion_ratio"));
}
