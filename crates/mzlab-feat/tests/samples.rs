//! `samples/1`: the metadata proposed from the file names, the canonical JSON and its digest, the TSV, and the reader.

use mzlab_feat::samples::{digest, from_json, propose, propose_json, samples_of, to_json, KINDS};

fn files(names: &[&str]) -> Vec<(String, String)> {
    names
        .iter()
        .enumerate()
        .map(|(i, n)| (n.to_string(), format!("{i:064x}")))
        .collect()
}

const SERIES: [&str; 8] = [
    "TIM_TiO2_dark-adsorption.mzML",
    "TIM_TiO2_t000min.mzML",
    "TIM_TiO2_t005min.mzML",
    "TIM_TiO2_t005min_2.mzML",
    "TIM_TiO2_t030min.mzML",
    "blank_1.mzML",
    "QC_1.mzML",
    "STD_5ppm.mzML",
];

#[test]
fn two_series_at_the_same_times_are_not_replicates() {
    let two =
        ["A_0min", "A_5min", "B_0min", "B_5min", "B_5min_2", "blank"].map(|n| format!("{n}.mzML"));
    let two = files(&two.each_ref().map(|n| n.as_str()));
    // the condition is in `group` for the engine of the statistics
    let got: Vec<(String, String, Option<f64>, u32)> = samples_of(propose_json(&two).as_bytes())
        .unwrap()
        .into_iter()
        .map(|s| (s.group, s.kind, s.time_min, s.replicate))
        .collect();
    let row = |g: &str, k: &str, t: Option<f64>, n: u32| (g.to_string(), k.to_string(), t, n);
    assert_eq!(
        got,
        [
            row("A", "t0", Some(0.0), 1),
            row("A", "sample", Some(5.0), 1),
            row("B", "t0", Some(0.0), 1),
            row("B", "sample", Some(5.0), 1),
            row("B", "sample", Some(5.0), 2),
            row("", "blank", None, 1),
        ]
    );
    // one series: the document of `propose`, byte for byte
    let one = files(&SERIES);
    assert_eq!(propose_json(&one), to_json(&propose(&one)));
}

#[test]
fn types_times_and_replicates_come_from_the_names() {
    let s = propose(&files(&SERIES));
    let kinds: Vec<&str> = s.iter().map(|x| x.kind.as_str()).collect();
    assert_eq!(
        kinds,
        ["dark", "t0", "sample", "sample", "sample", "blank", "qc", "std"]
    );
    assert_eq!(s[1].time_min, Some(0.0));
    assert_eq!(s[2].time_min, Some(5.0));
    assert_eq!((s[2].replicate, s[3].replicate, s[4].replicate), (1, 2, 1));
    assert_eq!(s[7].conc, Some(5.0));
    assert_eq!(s[7].unit.as_deref(), Some("ppm"));
    assert!(s
        .iter()
        .enumerate()
        .all(|(i, x)| x.order == i as u32 + 1 && !x.istd));
    assert!(s.iter().all(|x| KINDS.contains(&x.kind.as_str())));
    assert_eq!(s[5].group, "blank");
}

#[test]
fn one_number_in_two_units_is_not_a_replicate() {
    let s = propose(&files(&["std_1ppb_a", "std_1ppm_a", "std_1ppb_b"]));
    let seen: Vec<_> = s.iter().map(|x| (x.conc_unit(), x.replicate)).collect();
    assert_eq!(seen, [(Some("ppb"), 1), (Some("ppm"), 1), (Some("ppb"), 2)]);
}

#[test]
fn json_roundtrip_digest_and_edits() {
    let s = propose(&files(&SERIES));
    let text = to_json(&s);
    assert_eq!(from_json(text.as_bytes()).unwrap(), s);
    assert_eq!(to_json(&from_json(text.as_bytes()).unwrap()), text);
    assert_eq!(digest(&s), digest(&propose(&files(&SERIES))));
    let mut edited = s.clone();
    edited[2].kind = "qc".into();
    assert_ne!(digest(&edited), digest(&s));
}

#[test]
fn reader_refuses_wrong_documents() {
    let ok = to_json(&propose(&files(&SERIES[..2])));
    assert!(from_json(ok.replace("samples/1", "samples/9").as_bytes()).is_err());
    assert!(from_json(
        ok.replace("\"kind\":\"t0\"", "\"kind\":\"unknown\"")
            .as_bytes()
    )
    .is_err());
    assert!(from_json(ok.replace("\"replicate\":1", "\"replicate\":0").as_bytes()).is_err());
    assert!(from_json(b"not json").is_err());
}
