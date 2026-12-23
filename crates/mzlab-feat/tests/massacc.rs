//! `qc.mass_accuracy` on synthetic indexes (8 ions of the lab list held steady over 20 scans): a constant error is recovered as the offset and flagged, a linear error is recovered by
//! `linear_mz`, one overlapped ion is rejected by the robust fits, three references are "not assessable", and a corrected table has its m/z back within 0.5 ppm with the same rows.

use mzlab_core::idxread::Index;
use mzlab_core::json::parse;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;
use mzlab_feat::massacc::{self, FileSpec, Model, Params, RefIon, Robust, Role};
use mzlab_feat::store::{read_table, write_table, Origin, Slice};
use mzlab_feat::table::{Aligned, CELL_DETECTED};

const MZ: [f64; 8] = [
    149.0233, 279.1591, 391.2843, 445.1200, 579.1810, 683.4642, 797.5278, 881.2105,
];
const SCANS: usize = 20;

fn b64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            s.push(if i <= c.len() {
                T[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    s
}

fn array(acc: &str, v: &[f64]) -> String {
    let raw: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    format!(
        r#"<binaryDataArray encodedLength="0"><cvParam cvRef="MS" accession="MS:1000523" name="64-bit float"/><cvParam cvRef="MS" accession="MS:1000576" name="no compression"/><cvParam cvRef="MS" accession="{acc}" name=""/><binary>{}</binary></binaryDataArray>"#,
        b64(&raw)
    )
}

/// An index whose scans all hold `peaks` (m/z, intensity).
fn index_of(peaks: &[(f64, f64)]) -> Index<Vec<u8>> {
    index_by(|_| peaks.to_vec())
}

/// An index whose scan `i` (at 1 + 0.1 i minutes) holds the peaks `peaks(i)`.
fn index_by(peaks: impl Fn(usize) -> Vec<(f64, f64)>) -> Index<Vec<u8>> {
    opened(mzml_by(peaks))
}

fn mzml_by(peaks: impl Fn(usize) -> Vec<(f64, f64)>) -> String {
    let mut x = String::from(
        r#"<?xml version="1.0" encoding="utf-8"?><mzML xmlns="http://psi.ms.info/ms/mzml"><run id="r"><spectrumList count=""#,
    );
    x += &format!("{SCANS}\">");
    for i in 0..SCANS {
        let mut sorted = peaks(i);
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mz: Vec<f64> = sorted.iter().map(|p| p.0).collect();
        let y: Vec<f64> = sorted.iter().map(|p| p.1).collect();
        let rt = 1.0 + i as f64 * 0.1;
        x += &format!(
            r#"<spectrum index="{i}" id="scan={}" defaultArrayLength="{}"><cvParam cvRef="MS" accession="MS:1000511" name="ms level" value="1"/><cvParam cvRef="MS" accession="MS:1000127" name="centroid spectrum"/><cvParam cvRef="MS" accession="MS:1000130" name="positive scan"/><cvParam cvRef="MS" accession="MS:1000512" name="filter string" value="FTMS + p ESI Full ms [50.00-1000.00]"/><scanList count="1"><scan><cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{rt}" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/></scan></scanList><binaryDataArrayList count="2">{}{}</binaryDataArrayList></spectrum>"#,
            i + 1,
            mz.len(),
            array("MS:1000514", &mz),
            array("MS:1000515", &y)
        );
    }
    x += "</spectrumList></run></mzML>";
    x
}

fn opened(text: String) -> Index<Vec<u8>> {
    let mzml = text.into_bytes();
    let mut src = mzml.clone();
    let p = prepare(&mut src, mzml.len() as u64, "x.mzML").unwrap();
    let bytes = build_mzml_to_vec(&p.table, &mzml, 64 << 20).unwrap().0;
    let n = bytes.len() as u64;
    Index::open(bytes, n).unwrap()
}

fn refs(n: usize) -> Vec<RefIon> {
    MZ.iter()
        .take(n)
        .enumerate()
        .map(|(i, &mz)| RefIon {
            name: format!("ion{i}"),
            mz,
            pol: 1,
            rt: None,
            window: None,
            role: Role::Reference,
            background: false,
        })
        .collect()
}

/// The check of one file whose ion `i` is seen at `mz * (1 + err(mz) ppm)`.
fn check(
    err: impl Fn(usize, f64) -> f64,
    n_refs: usize,
    p: &Params,
    table: Option<&[u8]>,
) -> (mzlab_core::json::Value, Option<Vec<u8>>) {
    let peaks: Vec<(f64, f64)> = MZ
        .iter()
        .enumerate()
        .map(|(i, &m)| (m * (1.0 + err(i, m) * 1e-6), 1e6))
        .collect();
    let mut ix = Some(index_of(&peaks));
    let mut slice = table.map(Slice);
    let out = massacc::run(
        &mut |_| Ok(ix.take().unwrap()),
        &[FileSpec {
            name: "a.mzML".into(),
            istd: false,
            lock_mass: None,
        }],
        refs(n_refs),
        slice.as_mut().zip(table).map(|(s, t)| (s, t.len() as u64)),
        p,
    )
    .unwrap();
    (parse(out.json.as_bytes()).unwrap(), out.table)
}

fn num(v: &mzlab_core::json::Value, path: &[&str]) -> f64 {
    path.iter().fold(v, |v, k| v.get(k).unwrap()).f64().unwrap()
}

fn warnings(f: &mzlab_core::json::Value) -> Vec<String> {
    f.get("warnings")
        .unwrap()
        .arr()
        .iter()
        .map(|w| w.str().unwrap().to_string())
        .collect()
}

#[test]
fn a_constant_error_is_the_offset_and_is_flagged() {
    let (doc, _) = check(|_, _| 4.0, 8, &Params::default(), None);
    let f = &doc.get("files").unwrap().arr()[0];
    assert!((num(f, &["offset_ppm"]) - 4.0).abs() < 0.2);
    assert!(warnings(f).contains(&"warn.qc.mass.offset".to_string()));
    assert_eq!(f.get("assessable").unwrap().bool(), Some(true));
}

#[test]
fn each_point_says_in_how_many_scans_the_ion_was_seen() {
    let (doc, _) = check(|_, _| 3.0, 8, &Params::default(), None);
    let pts = doc.get("files").unwrap().arr()[0]
        .get("points")
        .unwrap()
        .arr()
        .to_vec();
    assert_eq!(pts.len(), 8);
    assert!(pts.iter().all(|p| num(p, &["scans"]) == SCANS as f64));
}

#[test]
fn a_linear_error_is_recovered() {
    let p = Params {
        model: Model::LinearMz,
        ..Params::default()
    };
    let (doc, _) = check(|_, m| 1.0 + 0.01 * (m - 400.0), 8, &p, None);
    let c = doc.get("files").unwrap().arr()[0].get("coef").unwrap();
    // intercept at 400 and 1 ppm per 100 m/z
    assert!((num(c, &["offset_ppm"]) - 1.0).abs() < 0.2, "{c:?}");
    assert!(
        (num(c, &["slope_ppm_per_100_mz"]) - 1.0).abs() < 0.1,
        "{c:?}"
    );
}

#[test]
fn an_overlapped_reference_is_rejected_by_the_robust_fits() {
    let err = |i: usize, _: f64| if i == 4 { 15.0 } else { 4.0 };
    for robust in [Robust::Huber, Robust::Ransac] {
        let (doc, _) = check(
            err,
            8,
            &Params {
                robust,
                ..Params::default()
            },
            None,
        );
        let f = &doc.get("files").unwrap().arr()[0];
        assert!(
            (num(f, &["offset_ppm"]) - 4.0).abs() < 0.3,
            "{robust:?}: {}",
            num(f, &["offset_ppm"])
        );
        let outliers = f
            .get("points")
            .unwrap()
            .arr()
            .iter()
            .filter(|p| p.get("outlier").unwrap().bool() == Some(true))
            .count();
        assert_eq!(outliers, 1, "{robust:?}");
    }
    let (doc, _) = check(
        err,
        8,
        &Params {
            robust: Robust::Plain,
            ..Params::default()
        },
        None,
    );
    assert!(num(&doc.get("files").unwrap().arr()[0], &["offset_ppm"]) > 5.0);
}

#[test]
fn three_references_are_not_assessable() {
    let (doc, _) = check(|_, _| 4.0, 3, &Params::default(), None);
    let f = &doc.get("files").unwrap().arr()[0];
    assert_eq!(f.get("assessable").unwrap().bool(), Some(false));
    assert!(warnings(f).contains(&"warn.qc.mass.few_refs".to_string()));
}

fn table_of(true_mz: &[f64], seen_ppm: f64) -> Vec<u8> {
    table_from(true_mz, seen_ppm, ("a.mzML", ""))
}

/// `table_of` of the file `(name, SHA-256)`.
fn table_from(true_mz: &[f64], seen_ppm: f64, (name, sha): (&str, &str)) -> Vec<u8> {
    let mut t = Aligned::with_capacity(1, true_mz.len());
    for (r, &m) in true_mz.iter().enumerate() {
        t.mz.push(m * (1.0 + seen_ppm * 1e-6));
        t.rt.push(2.0 + r as f64);
        t.area.push(1e6);
        t.height.push(1e5);
        t.apex_rt.push(2.0 + r as f32);
        t.width.push(0.2);
        t.state.push(CELL_DETECTED);
    }
    let o = Origin {
        inputs: vec![(name.into(), sha.into())],
        ..Origin::default()
    };
    write_table(&t, &mzlab_feat::recipe::Recipe::default(), &o)
}

#[test]
fn the_offset_model_corrects_the_table_and_keeps_the_rows() {
    let truth = [210.1234, 405.5678, 700.9012];
    let bytes = table_of(&truth, 4.0);
    let p = Params {
        model: Model::Offset,
        ..Params::default()
    };
    let (doc, out) = check(|_, _| 4.0, 8, &p, Some(&bytes));
    let out = out.expect("a corrected table");
    assert_eq!(out.len(), bytes.len());
    let (before, _) = read_table(&bytes).unwrap();
    let (after, _) = read_table(&out).unwrap();
    assert_eq!(
        (after.len(), after.rt.clone(), after.area.clone()),
        (before.len(), before.rt.clone(), before.area.clone())
    );
    for (m, t) in after.mz.iter().zip(truth) {
        assert!(((m - t) / t * 1e6).abs() < 0.5, "{m} against {t}");
    }
    assert_eq!(
        doc.get("correction")
            .unwrap()
            .get("applied")
            .unwrap()
            .bool(),
        Some(true)
    );
    // no model, no table
    let (_, none) = check(|_, _| 4.0, 8, &Params::default(), Some(&bytes));
    assert!(none.is_none());
}

#[test]
fn an_ion_of_a_series_keeps_its_listed_mz() {
    // «C2H4Ox10» is the unit of PEG, not the molecule: read as C20H40O10 it would give another m/z than the listed H(OC2H4)10OH + H
    let doc = br#"{"lists":[{"id":"bg","items":[{"name":"PEG n=10","adduct":"[M+H]+","formula":"C2H4Ox10","z":1,"mz":459.27999,"pol":1,"series":{"id":"peg|[M+H]+","n":10}}]}]}"#;
    let ions = massacc::refs::background(doc).unwrap();
    assert_eq!(ions.len(), 1);
    assert!((ions[0].mz - 459.27999).abs() < 1e-9, "{}", ions[0].mz);
}

#[test]
fn a_predicted_adduct_is_never_a_reference_ion() {
    // CONT-NEG-IONS: an adduct computed from the formula is for matching only, an observed one still calibrates
    let doc = br#"{"lists":[{"id":"bg","items":[{"name":"A","adduct":"[M-H]-","formula":"C2H6O","z":1,"mz":45.03389,"pol":-1},
        {"name":"A","adduct":"[M+Cl]-","formula":"C2H6O","z":1,"mz":81.01052,"pol":-1,"predicted":true}]}]}"#;
    let ions = massacc::refs::background(doc).unwrap();
    assert_eq!(
        ions.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
        ["A [M-H]-"]
    );
}

#[test]
fn a_list_marked_not_background_gives_no_reference_ions() {
    let doc = br#"{"lists":[{"id":"bg","items":[{"name":"A","adduct":"[M+H]+","formula":"C2H6O","z":1,"mz":47.04914,"pol":1}]},
        {"id":"targets","background":false,"items":[{"name":"B","adduct":"[M+H]+","formula":"C8H14ClN5","z":1,"mz":216.10105,"pol":1}]}]}"#;
    let ions = massacc::refs::background(doc).unwrap();
    assert_eq!(
        ions.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
        ["A [M+H]+"]
    );
    // a background list kept for matching only (`calibration: false`) gives none either
    let doc = br#"{"lists":[{"id":"bg","items":[{"name":"A","adduct":"[M+H]+","formula":"C2H6O","z":1,"mz":47.04914,"pol":1}]},
        {"id":"more","calibration":false,"items":[{"name":"B","adduct":"[M+H]+","formula":"C8H14ClN5","z":1,"mz":216.10105,"pol":1}]}]}"#;
    assert_eq!(massacc::refs::background(doc).unwrap().len(), 1);
    // the shipped file: only the always-present background list feeds the check, never the pesticide list
    let shipped =
        massacc::refs::background(include_bytes!("../../../mzlab/web/contaminanti.json")).unwrap();
    let doc = parse(include_bytes!("../../../mzlab/web/contaminanti.json")).unwrap();
    let lists = doc.get("lists").unwrap().arr();
    let bg: usize = lists
        .iter()
        .filter(|l| l.get("background").and_then(|b| b.bool()) != Some(false))
        .filter(|l| l.get("calibration").and_then(|b| b.bool()) != Some(false))
        .map(|l| l.get("items").unwrap().arr().len())
        .sum();
    assert!(shipped.len() <= bg && !shipped.is_empty());
    assert!(
        lists.len() >= 2,
        "the pesticide list sits next to the background list"
    );
    // the m/z written by the generator are the engine's (elements::ion_mz), so site and app agree on every pesticide ion
    let pest = lists
        .iter()
        .find(|l| l.get("id").and_then(|v| v.str()) == Some("pesticides"))
        .unwrap();
    for it in pest.get("items").unwrap().arr() {
        let text = |k: &str| it.get(k).and_then(|v| v.str()).unwrap();
        let f = mzlab_core::elements::parse_formula(text("formula")).unwrap();
        let mz =
            mzlab_core::elements::ion_mz(mzlab_core::elements::mass(&f), text("adduct")).unwrap();
        let listed = it.get("mz").and_then(|v| v.f64()).unwrap();
        assert!(
            (mz - listed).abs() < 1e-5,
            "{} {}: {mz} vs {listed}",
            text("name"),
            text("adduct")
        );
    }
}

#[test]
fn the_lock_mass_comes_from_the_method_record_under_english_keys() {
    use massacc::measure::lock_mass;
    // an invented record, shaped as the Thermo and Waters readers write it
    let doc = r#"{"schema":"method/1","ms":{"calibration":{"lock_mass":{"mz":[321.0987],"tolerance_ppm":5}}}}"#;
    let got = lock_mass(doc).expect("the record declares a lock mass");
    assert_eq!(
        got.get("mz").and_then(|m| m.at(0)).and_then(|m| m.f64()),
        Some(321.0987)
    );
    // absent, null, empty or not JSON: no lock mass; the old Italian keys are not read
    for none in [
        r#"{"ms":{"calibration":{"lock_mass":null}}}"#,
        r#"{"ms":{"calibration":{}}}"#,
        r#"{"metodo":{"calibrazione":{"lock_mass":{"mz":[321.0987]}}}}"#,
        "",
        "not json",
    ] {
        assert_eq!(lock_mass(none), None, "{none}");
    }
}

/// A standard in scans 11 to 13 and one stray scan of it at the start of the run: the ten scans between them hold nothing and add no area.
#[test]
fn the_area_of_a_standard_leaves_out_the_empty_scans() {
    let y = |i: usize| match i {
        0 => 2e5,
        11 | 13 => 5e5,
        12 => 1e6,
        _ => 0.0,
    };
    let mut ix = Some(index_by(|i| {
        let mut p = vec![(MZ[7], 1e6)];
        p.extend((y(i) > 0.0).then_some((MZ[0], y(i))));
        p
    }));
    let mut list = refs(1);
    list[0].role = Role::Istd;
    let out = massacc::run(
        &mut |_| Ok(ix.take().unwrap()),
        &[FileSpec {
            name: "a.mzML".into(),
            istd: true,
            lock_mass: None,
        }],
        list,
        None::<(&mut Slice, u64)>,
        &Params::default(),
    )
    .unwrap();
    let doc = parse(out.json.as_bytes()).unwrap();
    let s = &doc.get("files").unwrap().arr()[0]
        .get("istd")
        .unwrap()
        .arr()[0];
    // 6 s a scan; the stray scan is the first of the run, so it has half of them
    assert!((num(s, &["area"]) - (2e5 * 3.0 + 2e6 * 6.0)).abs() < 1e3);
    assert!((num(s, &["fwhm"]) - 0.2).abs() < 1e-3);
}

#[test]
fn a_reference_name_guarded_against_formulas_keeps_its_name() {
    let ions = massacc::refs::from_csv("name,ion,rt\n'-d5 standard,300.1234,5\n").unwrap();
    assert_eq!(ions[0].name, "-d5 standard");
}

/// Flow gives the SHA-256 of the file before `spectra.centroid`: the samples of that file match, the ones of the index still do, any other is named (#7113).
#[test]
fn a_centroided_copy_goes_by_the_sha256_of_its_original() {
    use mzlab_core::samples::{to_json, Sample};
    let peaks: Vec<(f64, f64)> = MZ.iter().map(|&m| (m, 1e6)).collect();
    let own = mzlab_feat::series::source_sha256(&index_of(&peaks));
    let original = "5a".repeat(32);
    let named = |given: &str, in_samples: &str| {
        let doc = to_json(&[Sample::new("a.mzML", in_samples, 1)]);
        let out = massacc::check::<_, Slice>(
            &mut |_| Ok(index_of(&peaks)),
            &[("a.mzML".into(), given.into())],
            &[],
            Some(doc.as_bytes()),
            include_bytes!("../../../mzlab/web/contaminanti.json"),
            None,
            None,
            &Params::default(),
        );
        out.unwrap().json.contains("files_by_name")
    };
    assert!(!own.is_empty());
    assert!(!named(&original, &original));
    assert!(!named(&original, &own));
    assert!(!named("", &own));
    assert!(named(&original, &"7b".repeat(32)));
    assert!(named("", &original));
}

/// One file, `ix`, against `list`.
fn check_index(ix: Index<Vec<u8>>, list: Vec<RefIon>, p: &Params) -> mzlab_core::json::Value {
    let mut ix = Some(ix);
    let out = massacc::run(
        &mut |_| Ok(ix.take().unwrap()),
        &[FileSpec {
            name: "a.mzML".into(),
            ..FileSpec::default()
        }],
        list,
        None::<(&mut Slice, u64)>,
        p,
    )
    .unwrap();
    parse(out.json.as_bytes()).unwrap()
}

/// #7695: three ions with errors of a few ppm made a line of tens of ppm per 100 m/z, and so do more of them a few m/z apart.
#[test]
fn a_few_ions_never_give_a_slope() {
    let p = Params {
        model: Model::LinearMzRt,
        min_refs: 3,
        ..Params::default()
    };
    for (n, model) in [(3, "offset"), (4, "linear_mz"), (5, "linear_mz_rt")] {
        let (doc, _) = check(|i, _| [5.0, -5.0, 1.0, 2.0][i % 4], n, &p, None);
        let f = &doc.get("files").unwrap().arr()[0];
        assert_eq!(f.get("model").unwrap().str(), Some(model), "{n} ions");
    }
    let near: Vec<f64> = (0..6).map(|i| 120.0 + 9.0 * f64::from(i)).collect();
    let ix = index_of(&near.iter().map(|&m| (m, 1e6)).collect::<Vec<_>>());
    let list = refs(6).into_iter().zip(&near);
    let list = list.map(|(r, &mz)| RefIon { mz, ..r }).collect();
    let doc = check_index(ix, list, &p);
    let f = &doc.get("files").unwrap().arr()[0];
    assert_eq!(f.get("model").unwrap().str(), Some("offset"));
}

/// #7695: the line of the ions between 149 and 445 says nothing of m/z 1200, which takes the error at 445.
#[test]
fn beyond_the_ions_the_error_of_the_last_one_holds() {
    let line = |m: f64| 0.02 * (m - 400.0);
    let truth = [1200.4321];
    let bytes = table_of(&truth, line(MZ[3]));
    let p = Params {
        model: Model::LinearMz,
        min_refs: 4,
        ..Params::default()
    };
    let (doc, out) = check(|_, m| line(m), 4, &p, Some(&bytes));
    let (after, _) = read_table(&out.unwrap()).unwrap();
    assert!(((after.mz[0] - truth[0]) / truth[0] * 1e6).abs() < 0.05);
    let range = doc.get("files").unwrap().arr()[0].get("mz_range").unwrap();
    assert_eq!(
        range
            .arr()
            .iter()
            .filter_map(|x| x.f64())
            .collect::<Vec<_>>(),
        [MZ[0], MZ[3]]
    );
}

/// #7696: ions that stay all along, each strongest at its own time, with an error that is only drift.
#[test]
fn a_drift_that_is_corrected_leaves_no_residual() {
    let ix = index_by(|i| {
        let ppm = 5.0 * (i as f64 * 0.1);
        let y = |k: usize| if i == 2 * k + 1 { 1e6 } else { 5e5 };
        MZ.iter()
            .enumerate()
            .map(|(k, m)| (m * (1.0 + ppm * 1e-6), y(k)))
            .collect()
    });
    let p = Params {
        model: Model::LinearMzRt,
        ..Params::default()
    };
    let doc = check_index(ix, refs(8), &p);
    let f = &doc.get("files").unwrap().arr()[0];
    assert!((num(f, &["coef", "slope_ppm_per_min"]) - 5.0).abs() < 0.05);
    assert!(
        num(f, &["residual_ppm"]) < 0.05,
        "{}",
        num(f, &["residual_ppm"])
    );
    assert_eq!(num(f, &["tolerance_ppm"]), 1.0);
}

/// #7697: what is found at the m/z of a small PEG with two charges is another ion.
#[test]
fn an_ion_with_two_charges_is_never_a_reference_of_the_list() {
    let list = include_bytes!("../../../mzlab/web/contaminanti.json");
    let ions = massacc::refs::background(list).unwrap();
    assert!(!ions.is_empty());
    assert!(ions
        .iter()
        .all(|i| !i.name.ends_with("2+") && !i.name.ends_with("2-")));
}

/// #7698: the index of a file that does not say its polarity gives the same scans for both.
#[test]
fn a_file_without_polarity_is_measured_once() {
    let mzml = mzml_by(|_| MZ.iter().map(|m| (m * (1.0 + 4e-6), 1e6)).collect())
        .replace(
            r#"<cvParam cvRef="MS" accession="MS:1000130" name="positive scan"/>"#,
            "",
        )
        .replace("FTMS + p ESI", "FTMS p ESI");
    // negative ions 11 ppm from three of the positive ones: chance matches
    let mut list = refs(8);
    let chance = refs(3).into_iter().map(|r| RefIon {
        mz: r.mz * (1.0 - 11e-6),
        pol: -1,
        ..r
    });
    list.extend(chance);
    let p = Params {
        min_refs: 3,
        ..Params::default()
    };
    let doc = check_index(opened(mzml), list, &p);
    let files = doc.get("files").unwrap().arr();
    assert_eq!(files.len(), 1);
    assert_eq!(num(&files[0], &["polarity"]), 0.0);
    assert_eq!(num(&files[0], &["n_refs"]), 8.0);
    assert!((num(&files[0], &["offset_ppm"]) - 4.0).abs() < 0.2);
}

/// #7699: the error of one file is not the error of another at the same position; a copy of the file keeps its name, and one that says no SHA-256 its place.
#[test]
fn a_table_of_another_file_is_left_as_it_is() {
    let other = "7b".repeat(32);
    let p = Params {
        model: Model::Offset,
        ..Params::default()
    };
    for (file, applied) in [
        (("b.mzML", other.as_str()), false),
        (("a.mzML", other.as_str()), true),
        (("b.mzML", ""), true),
    ] {
        let bytes = table_from(&[210.1234, 405.5678], 4.0, file);
        let (doc, out) = check(|_, _| 4.0, 8, &p, Some(&bytes));
        assert_eq!(out.unwrap() == bytes, !applied, "{file:?}");
        let told = |v: &mzlab_core::json::Value, k: &str| v.get(k).unwrap().bool();
        let correction = doc.get("correction").unwrap();
        assert_eq!(told(correction, "applied"), Some(applied), "{file:?}");
        let f = &doc.get("files").unwrap().arr()[0];
        assert_eq!(told(f, "corrected"), Some(applied), "{file:?}");
    }
}
