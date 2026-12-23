//! `spectrum match`: a known compound found in a synthetic library from a file scan and from a spectrum document (the same bytes), a folder of libraries, and the usage errors.

use mzlab_core::json::{parse, Value};
use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::spec::{Meta, Spectrum};

use super::compare_tests::mzml;
use crate::extract::tests::run;

pub(super) const MZ: [f64; 6] = [60.0, 80.0, 100.0, 120.0, 150.0, 170.0];
pub(super) const IT: [f64; 6] = [100.0, 400.0, 900.0, 300.0, 700.0, 200.0];

pub(super) fn library(dir: &std::path::Path, file: &str, name: &str, key: &str) {
    let s = Spectrum {
        prec: 200.0,
        pol: 1,
        mz: MZ.to_vec(),
        it: IT.to_vec(),
        meta: Meta {
            name: name.into(),
            inchikey: key.into(),
            accession: format!("ACC-{name}"),
            adduct: "[M+H]+".into(),
            ..Meta::default()
        },
        rt: None,
        ri: None,
        ei: false,
    };
    std::fs::write(
        dir.join(file),
        build_in_memory(&[s], BuildOpts::default()).unwrap().0,
    )
    .unwrap();
}

/// A missing input is exit 4 (checked by `contract_tests`).
pub(crate) const MISSING: &[&[&str]] = &[&[
    "spectrum",
    "match",
    "/nonexistent/x.mzML",
    "--rt",
    "1",
    "--lib",
    "/nonexistent/lib.mzlib",
]];

const SET: &str = "tol=0.5,tol_unit=da,frag_da=0.5";

#[test]
fn a_scan_is_matched_to_its_compound_the_same_from_a_file_and_from_a_document() {
    let peaks: Vec<(f64, f32)> = MZ.iter().zip(IT).map(|(m, i)| (*m, i as f32)).collect();
    let (d, file) = mzml("match", "q.mzML", &[(1.0, 200.0, 25.0, peaks)]);
    library(&d, "alpha.mzlib", "Alpha", "AAAAAAAAAAAAAA-AAAAAAAAAA-N");
    library(&d, "beta.mzlib", "Beta", "BBBBBBBBBBBBBB-BBBBBBBBBB-N");
    let libs = d.to_string_lossy().into_owned();
    let o = run(&[
        "spectrum",
        "match",
        &file,
        "--rt",
        "1",
        "--lib",
        &libs,
        "--set",
        "tol=0.5",
        "--set",
        "tol_unit=da",
        "--set",
        "frag_da=0.5",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = parse(&o.stdout).unwrap();
    assert_eq!(v.get("schema").and_then(Value::str), Some("libmatch/1"));
    let c = v.get("compounds").unwrap().arr();
    assert!(
        !c.is_empty()
            && c[0]
                .get("name")
                .and_then(Value::str)
                .is_some_and(|n| n == "Alpha" || n == "Beta")
    );
    assert!(
        c[0].get("spectra").unwrap().arr()[0]
            .get("entropy")
            .and_then(Value::f64)
            .unwrap()
            > 0.99
    );
    assert_eq!(v.get("libraries").unwrap().arr().len(), 2);
    assert!(
        o.stderr.contains("compounds in 2 libraries"),
        "{}",
        o.stderr
    );
    // the spectrum as a document, one library: the same bytes as the scan gives for that library
    let doc = d.join("spec.json");
    std::fs::write(
        &doc,
        format!("{{\"mz\":{MZ:?},\"it\":{IT:?},\"prec\":200,\"polarity\":1}}"),
    )
    .unwrap();
    let a = d.join("alpha.mzlib").to_string_lossy().into_owned();
    let (x, y) = (
        run(&[
            "spectrum",
            "match",
            "--spectrum",
            &doc.to_string_lossy(),
            "--lib",
            &a,
            "--set",
            SET,
        ]),
        run(&[
            "spectrum", "match", &file, "--rt", "1", "--lib", &a, "--set", SET,
        ]),
    );
    assert_eq!((x.code, y.code), (0, 0), "{} {}", x.stderr, y.stderr);
    assert_eq!(x.stdout, y.stdout);
    let w = parse(&x.stdout).unwrap();
    assert_eq!(
        w.get("compounds").unwrap().arr()[0]
            .get("name")
            .and_then(Value::str),
        Some("Alpha")
    );
}

#[test]
fn usage_errors_are_refused() {
    let (d, file) = mzml(
        "matchbad",
        "q.mzML",
        &[(1.0, 200.0, 25.0, vec![(60.0, 1.0)])],
    );
    assert_eq!(run(&["spectrum", "match", &file, "--rt", "1"]).code, 2);
    let nolib = d.join("none.mzlib").to_string_lossy().into_owned();
    assert_ne!(
        run(&["spectrum", "match", &file, "--rt", "1", "--lib", &nolib]).code,
        0
    );
    let a = d.join("a.mzlib").to_string_lossy().into_owned();
    library(&d, "a.mzlib", "Alpha", "AAAAAAAAAAAAAA-AAAAAAAAAA-N");
    assert_eq!(
        run(&["spectrum", "match", &file, "--rt", "1", "--lib", &a, "--set", "top=x"]).code,
        2
    );
    assert_eq!(
        run(&["spectrum", "match", &file, "--rt", "1", "--lib", &a, "--set", "nope=1"]).code,
        2
    );
    assert!(run(&["spectrum", "match", "--help"])
        .stdout
        .starts_with(b"mzlab-cli spectrum match"));
}

#[test]
fn more_than_sixteen_libraries_are_refused_with_both_numbers() {
    let (_, file) = mzml(
        "matchover",
        "q.mzML",
        &[(1.0, 200.0, 25.0, vec![(60.0, 1.0)])],
    );
    let mut args = vec!["spectrum", "match", &file, "--rt", "1"];
    args.extend(["--lib", "none.mzlib"].repeat(17));
    let o = run(&args);
    assert_eq!(o.code, 2, "{}", o.stderr);
    assert!(
        o.stderr
            .contains("17 libraries given, one search covers at most 16"),
        "{}",
        o.stderr
    );
}

#[test]
fn a_library_with_the_same_chromatography_gives_the_retention_difference() {
    let d = std::env::temp_dir().join(format!("mzlab-match-rt-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let mut b = mzlab_lib::build::Builder::new(Vec::<u8>::new(), BuildOpts::default());
    b.set_chrom("C18 water-MeOH 18 min").unwrap();
    b.add(&Spectrum {
        prec: 200.0,
        pol: 1,
        mz: MZ.to_vec(),
        it: IT.to_vec(),
        meta: Meta {
            name: "Alpha".into(),
            ..Meta::default()
        },
        rt: Some(5.0),
        ri: None,
        ei: false,
    })
    .unwrap();
    let mut bytes = Vec::new();
    b.finish(&mut bytes).unwrap();
    let lib = d.join("alpha.mzlib");
    std::fs::write(&lib, bytes).unwrap();
    let doc = d.join("spec.json");
    std::fs::write(
        &doc,
        format!("{{\"mz\":{MZ:?},\"it\":{IT:?},\"prec\":200,\"polarity\":1,\"rt\":5.5}}"),
    )
    .unwrap();
    let go = |set: &str| {
        let o = run(&[
            "spectrum",
            "match",
            "--spectrum",
            &doc.to_string_lossy(),
            "--lib",
            &lib.to_string_lossy(),
            "--set",
            set,
        ]);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let v = parse(&o.stdout).unwrap();
        let hint = v.get("libraries").unwrap().arr()[0]
            .get("rt_hint")
            .and_then(Value::str)
            .unwrap()
            .to_string();
        let drt = v.get("compounds").unwrap().arr()[0]
            .get("spectra")
            .unwrap()
            .arr()[0]
            .get("drt")
            .and_then(Value::f64);
        (hint, drt)
    };
    let (hint, drt) = go(&format!("{SET},chrom=c18 water-meoh 18 min"));
    assert_eq!(hint, "comparable");
    assert!((drt.unwrap() - 0.5).abs() < 1e-6, "{drt:?}");
    assert_eq!(
        go(&format!("{SET},chrom=HILIC")),
        ("different".into(), None)
    );
    assert_eq!(go(SET), ("query_unstated".into(), None));
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn a_zero_scan_time_is_sent_as_absent() {
    let doc = |rt: &str| format!(r#"{{"mz":[60],"it":[1],"prec":200,"polarity":1,"rt":{rt}}}"#);
    let has_rt = |rt: &str| {
        super::match_cmd::request(&doc(rt), &[])
            .unwrap()
            .contains("\"rt\"")
    };
    assert!(!has_rt("0"));
    assert!(has_rt("5.5"));
}

#[test]
fn the_analog_mode_names_the_shift_and_a_wrong_mode_is_refused() {
    let d = std::env::temp_dir().join(format!("mzlab-match-mode-{}", std::process::id()));
    std::fs::remove_dir_all(&d).ok();
    std::fs::create_dir_all(&d).unwrap();
    library(&d, "alpha.mzlib", "Alpha", "AAAAAAAAAAAAAA-AAAAAAAAAA-N");
    let lib = d.join("alpha.mzlib").to_string_lossy().into_owned();
    // the peaks above 150 carry the oxygen of the precursor
    let mz: Vec<f64> = MZ
        .iter()
        .map(|m| if *m > 140.0 { m + 15.9949 } else { *m })
        .collect();
    let doc = format!(
        r#"{{"mz":{mz:?},"it":{IT:?},"prec":{},"polarity":1}}"#,
        200.0 + 15.9949
    );
    let spec = d.join("s.json");
    std::fs::write(&spec, doc).unwrap();
    let spec = spec.to_string_lossy().into_owned();
    let go = |mode: &str| {
        run(&[
            "spectrum",
            "match",
            "--spectrum",
            &spec,
            "--lib",
            &lib,
            "--mode",
            mode,
            "--set",
            "frag_da=0.05",
        ])
    };
    let a = go("analog");
    assert_eq!(a.code, 0, "{}", a.stderr);
    let v = parse(&a.stdout).unwrap();
    let s = &v.get("compounds").unwrap().arr()[0]
        .get("spectra")
        .unwrap()
        .arr()[0];
    assert_eq!(s.get("delta_formula").and_then(Value::str), Some("+O"));
    assert_eq!(
        s.get("score_kind").and_then(Value::str),
        Some("modified_cosine")
    );
    let e = go("exact");
    assert_eq!(e.code, 0);
    assert!(parse(&e.stdout)
        .unwrap()
        .get("compounds")
        .unwrap()
        .arr()
        .is_empty());
    assert_ne!(go("open").code, 0);
}

#[test]
fn a_contaminants_file_flags_the_compound_with_its_level_and_a_wrong_file_is_refused() {
    let peaks: Vec<(f64, f32)> = MZ.iter().zip(IT).map(|(m, i)| (*m, i as f32)).collect();
    let (d, file) = mzml("matchcont", "q.mzML", &[(1.0, 200.0, 25.0, peaks)]);
    library(&d, "alpha.mzlib", "Alpha", "AAAAAAAAAAAAAA-AAAAAAAAAA-N");
    library(&d, "beta.mzlib", "Beta", "BBBBBBBBBBBBBB-BBBBBBBBBB-N");
    let keys = d.join("chiavi.json");
    std::fs::write(
        &keys,
        r#"{"format":"contaminants/1","entries":[["AAAAAAAAAAAAAA",["plasticizer_phthalate"]]]}"#,
    )
    .unwrap();
    let (libs, keys) = (
        d.to_string_lossy().into_owned(),
        keys.to_string_lossy().into_owned(),
    );
    let go = |extra: &[&str]| {
        let mut a = vec![
            "spectrum", "match", &file, "--rt", "1", "--lib", &libs, "--set", SET,
        ];
        a.extend_from_slice(extra);
        run(&a)
    };
    let o = go(&["--contaminants", &keys]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = parse(&o.stdout).unwrap();
    let flags: Vec<_> = v
        .get("compounds")
        .unwrap()
        .arr()
        .iter()
        .map(|c| c.get("contaminant"))
        .collect();
    assert_eq!(flags.iter().filter(|f| f.is_some()).count(), 1); // Alpha only; Beta is not in the set
    let f = flags.into_iter().flatten().next().unwrap();
    assert_eq!(
        f.get("level").and_then(Value::str),
        Some("spectrum_matches")
    );
    // a cut above any score turns the same hit to «differs»
    let o = go(&[
        "--contaminants",
        &keys,
        "--set",
        "contaminant_entropy_min=2",
    ]);
    assert!(String::from_utf8_lossy(&o.stdout).contains("\"level\":\"spectrum_differs\""));
    // a file of another format is refused
    std::fs::write(d.join("other.json"), r#"{"format":"x"}"#).unwrap();
    let other = d.join("other.json").to_string_lossy().into_owned();
    assert_ne!(go(&["--contaminants", &other]).code, 0);
}

#[test]
fn a_peg_ladder_in_the_query_is_flagged_only_when_asked() {
    let ladder = [150.0, 194.026215, 238.05243, 282.078645, 326.10486];
    let peaks: Vec<(f64, f32)> = ladder.iter().map(|m| (*m, 1000.0)).collect();
    let (d, file) = mzml("matchpoly", "q.mzML", &[(1.0, 400.0, 25.0, peaks)]);
    library(&d, "alpha.mzlib", "Alpha", "AAAAAAAAAAAAAA-AAAAAAAAAA-N");
    let libs = d.to_string_lossy().into_owned();
    let go = |extra: &[&str]| {
        let mut a = vec![
            "spectrum", "match", &file, "--rt", "1", "--lib", &libs, "--set", SET,
        ];
        a.extend_from_slice(extra);
        run(&a)
    };
    let plain = go(&[]);
    assert_eq!(plain.code, 0, "{}", plain.stderr);
    assert!(!String::from_utf8_lossy(&plain.stdout).contains("\"polymer\""));
    let o = go(&["--set", "polymers=true"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = parse(&o.stdout).unwrap();
    let s = v.get("polymer").expect("polymer");
    assert_eq!(s.get("name").and_then(Value::str), Some("PEG"));
    assert_eq!(s.get("steps").and_then(Value::f64), Some(4.0));
    // a chain longer than the ladder is not reported
    let o = go(&["--set", "polymers=true,polymer_steps=5"]);
    assert!(!String::from_utf8_lossy(&o.stdout).contains("\"polymer\""));
    assert_ne!(go(&["--set", "polymers=maybe"]).code, 0);
}

/// A file of one survey scan (level 1) and one MS2 scan at the same time.
fn with_survey(
    tag: &str,
    name: &str,
    survey: &[(f64, f32)],
    ms2: Option<&[(f64, f32)]>,
) -> (std::path::PathBuf, String) {
    use mzlab_core::mzmlwrite::{Header, MzmlWriter, SpectrumExtra};
    let d = crate::extract::tests::dir(tag);
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(1 + usize::from(ms2.is_some())).unwrap();
    let one = |k: usize, level: u8, peaks: &[(f64, f32)]| mzlab_core::mzml::Spectrum {
        index: k,
        id: format!("scan={}", k + 1),
        level,
        rt: 1.0,
        polarity: 1,
        profile: false,
        filter: if level == 1 {
            "ITMS + c ESI Full ms [50.00-400.00]".into()
        } else {
            "ITMS + c ESI d Full ms2 200.00@cid25.00 [50.00-300.00]".into()
        },
        precursor: (level == 2).then_some(200.0),
        mz: peaks.iter().map(|p| p.0).collect(),
        intensity: peaks.iter().map(|p| p.1).collect(),
        ..Default::default()
    };
    w.spectrum_with(&one(0, 1, survey), &SpectrumExtra::default())
        .unwrap();
    if let Some(p) = ms2 {
        w.spectrum_with(
            &one(1, 2, p),
            &SpectrumExtra {
                ce: Some(25.0),
                ..Default::default()
            },
        )
        .unwrap();
    }
    w.close_spectra().unwrap();
    let f = d.join(name);
    std::fs::write(&f, w.finish().unwrap()).unwrap();
    (d, f.to_string_lossy().into_owned())
}

#[test]
fn flags_read_the_survey_scan_and_the_blank_of_the_files_and_stay_off_by_default() {
    let ms2: Vec<(f64, f32)> = MZ.iter().zip(IT).map(|(m, i)| (*m, i as f32)).collect();
    let (d, file) = with_survey(
        "matchflags",
        "q.mzML",
        &[(200.0, 1000.0), (222.0, 300.0)],
        Some(&ms2),
    );
    let (_, blank) = with_survey("matchflagsb", "b.mzML", &[(200.0, 100.0)], None);
    library(&d, "alpha.mzlib", "Alpha", "AAAAAAAAAAAAAA-AAAAAAAAAA-N");
    let libs = d.to_string_lossy().into_owned();
    let go = |extra: &[&str]| {
        let mut a = vec![
            "spectrum",
            "match",
            &file,
            "--rt",
            "1",
            "--lib",
            &libs,
            "--set",
            "tol=0.5,tol_unit=da,frag_da=0.5",
        ];
        a.extend_from_slice(extra);
        run(&a)
    };
    let plain = go(&[]);
    assert_eq!(plain.code, 0, "{}", plain.stderr);
    assert!(!String::from_utf8_lossy(&plain.stdout).contains("\"flags\""));
    let o = go(&["--set", "flags=true", "--blank", &blank]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = parse(&o.stdout).unwrap();
    let f = v.get("flags").expect("flags");
    let checked: Vec<&str> = f
        .get("checked")
        .unwrap()
        .arr()
        .iter()
        .filter_map(Value::str)
        .collect();
    assert_eq!(
        checked,
        ["lead", "blank"],
        "unit resolution runs no adduct check"
    );
    let item = &f.get("items").unwrap().arr()[0];
    assert_eq!(item.get("kind").and_then(Value::str), Some("blank"));
    assert!((item.get("value").and_then(Value::f64).unwrap() - 0.1).abs() < 1e-9);
    // a blank that cannot be read is said, and the other checks still run
    let o = go(&["--set", "flags=true", "--blank", "/nonexistent/b.mzML"]);
    assert_eq!(o.code, 0);
    assert!(
        o.stderr.contains("blank /nonexistent/b.mzML not read"),
        "{}",
        o.stderr
    );
    assert_ne!(go(&["--set", "flags=maybe"]).code, 0);
}

#[test]
fn a_spectrum_without_a_peak_to_compare_says_so() {
    let (d, _) = mzml(
        "matchnone",
        "q.mzML",
        &[(1.0, 200.0, 25.0, vec![(60.0, 1.0)])],
    );
    let a = d.join("a.mzlib").to_string_lossy().into_owned();
    library(&d, "a.mzlib", "Alpha", "AAAAAAAAAAAAAA-AAAAAAAAAA-N");
    // the only peak is the precursor
    let q = d.join("q.json");
    std::fs::write(&q, r#"{"mz":[200],"it":[5],"prec":200,"polarity":1}"#).unwrap();
    let o = run(&[
        "spectrum",
        "match",
        "--spectrum",
        &q.to_string_lossy(),
        "--lib",
        &a,
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stderr.contains("no peak to compare"), "{}", o.stderr);
}

#[test]
fn match_request_keeps_declared_precursor_charge() {
    let doc = r#"{"mz":[50,60],"it":[1,2],"prec":300,"polarity":-1,"charge":2}"#;
    let req = super::match_cmd::request(doc, &[]).unwrap();
    let v = parse(req.as_bytes()).unwrap();
    assert_eq!(v.get("charge").and_then(Value::f64), Some(2.0));
}
