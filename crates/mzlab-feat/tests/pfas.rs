//! `pfas/1` on invented data: a PFOA-like [M-H]- (C8F15O2) with an MS2 that holds the CF3 ... C4F9 anions and the CO2 loss, a second feature that is no PFAS (no fluorine
//! candidate) and a third whose MS2 is far in RT; the formula, MD/C, the matched fragments with their ppm, the CF2 ladder, the scan chosen and the choices are in the document.
#![cfg(feature = "untargeted")]

use mzlab_core::json::{parse, Value};
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_feat::flow_pfas::pfas_text;

const F: f64 = 18.99840316273;
const E: f64 = 0.000548579909;
const PREC: f64 = 412.966_4;

fn anion(n: u32) -> f64 {
    f64::from(n) * 12.0 + f64::from(2 * n + 1) * F + E
}

fn spec(index: usize, level: u8, rt: f64, prec: Option<f64>, peaks: &[(f64, f32)]) -> Spectrum {
    Spectrum {
        index,
        id: format!("scan={}", index + 1),
        level,
        rt,
        polarity: -1,
        precursor: prec,
        mz: peaks.iter().map(|p| p.0).collect(),
        intensity: peaks.iter().map(|p| p.1).collect(),
        ..Spectrum::default()
    }
}

/// MS1, a weak MS2 of the PFOA-like ion (one CF3 peak), a richer MS2 of it 0.05 min later, and an MS2 of the same ion 2 min later (outside the RT window).
fn mzml() -> Vec<u8> {
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: "pfas".into(),
            ..Default::default()
        },
    )
    .unwrap();
    w.open_spectra(4).unwrap();
    w.spectrum(&spec(0, 1, 5.0, None, &[(PREC, 1e6)])).unwrap();
    w.spectrum(&spec(
        1,
        2,
        5.05,
        Some(PREC),
        &[(anion(1), 40.0), (250.1234, 100.0)],
    ))
    .unwrap();
    let rich = [
        (anion(1), 30.0),
        (anion(2), 40.0),
        (anion(3), 100.0),
        (anion(4), 60.0),
        (PREC - 43.98983, 80.0),
        (250.1234, 90.0),
    ];
    w.spectrum(&spec(2, 2, 5.10, Some(PREC), &rich)).unwrap();
    w.spectrum(&spec(3, 2, 7.50, Some(PREC), &rich)).unwrap();
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

const TABLE: &str = "id,mz,rt,datafile:s:area\n1,412.9664,5.0,1000\n2,301.1234,3.0,500\n";

fn doc(params: &[(String, Value)]) -> Value {
    let m = mzml();
    parse(
        pfas_text(params, TABLE.as_bytes(), &[("s.mzML", &m)], usize::MAX)
            .unwrap()
            .as_bytes(),
    )
    .unwrap()
}

fn f(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::f64).unwrap()
}

#[test]
fn the_formula_md_c_and_the_best_scan_with_its_evidence_are_in_the_document() {
    let d = doc(&[]);
    assert_eq!(d.get("format").and_then(Value::str), Some("pfas/1"));
    let a = &d.get("features").unwrap().arr()[0];
    assert_eq!(a.get("formula").and_then(Value::str), Some("C8F15O2"));
    assert!((f(a, "mc") - 51.6208).abs() < 1e-3 && (f(a, "mdc") - f(a, "md") / 8.0).abs() < 1e-6);
    let ms2 = a.get("ms2").unwrap();
    assert_eq!(
        ms2.get("scan").and_then(Value::f64),
        Some(3.0),
        "the richer scan wins"
    );
    assert_eq!(
        f(ms2, "scans_tested"),
        2.0,
        "the scan 2 min away is outside the RT window"
    );
    let ids = |k: &str| {
        ms2.get(k)
            .unwrap()
            .arr()
            .iter()
            .map(|h| h.get("id").and_then(Value::str).unwrap().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids("fragments"), ["CF3", "C2F5", "C3F7", "C4F9", "C7F15"]);
    assert_eq!(ids("losses"), ["CO2"]);
    assert_eq!((f(ms2, "cf2_pairs"), f(ms2, "evidence")), (3.0, 7.0));
    assert!(ms2
        .get("fragments")
        .unwrap()
        .arr()
        .iter()
        .all(|h| f(h, "ppm").abs() < 2.0));
}

#[test]
fn a_feature_without_a_fluorine_formula_or_an_ms2_says_so_and_the_choices_are_printed() {
    let d = doc(&[]);
    let b = &d.get("features").unwrap().arr()[1];
    assert!(b.get("formula").unwrap().is_null() && b.get("ms2").unwrap().is_null());
    assert!(
        d.get("choices").unwrap().arr().len() >= 3 && f(d.get("params").unwrap(), "tol_ppm") == 3.0
    );
}

#[test]
fn a_parameter_changes_the_evidence_and_the_polarity_counts() {
    let weak = |k: &str, v: f64| (k.to_string(), mzlab_core::jsonb::num(v));
    let d = doc(&[weak("min_rel", 50.0)]);
    let ms2 = d.get("features").unwrap().arr()[0]
        .get("ms2")
        .unwrap()
        .clone();
    assert_eq!(
        ms2.get("fragments").unwrap().arr().len(),
        3,
        "only the peaks over 50 % of the base peak are searched"
    );
    // a cation and the anion of the same formula are 1.1 mDa apart: under 5 ppm for a long chain and inside the floor of `ms2_tol_da`
    let pos = doc(&[
        ("ion".to_string(), mzlab_core::jsonb::text("[M+H]+")),
        weak("ms2_tol_da", 0.0),
        weak("ms2_tol_ppm", 2.0),
    ]);
    let a = &pos.get("features").unwrap().arr()[0];
    let none = a.get("ms2").unwrap().is_null()
        || a.get("ms2")
            .unwrap()
            .get("fragments")
            .unwrap()
            .arr()
            .is_empty();
    assert!(none, "the anions of the file are no cations");
}

#[test]
fn the_index_of_a_file_gives_the_bytes_of_the_mzml() {
    let m = mzml();
    let (mut src, size) = (m.clone(), m.len() as u64);
    let p = mzlab_core::upload::prepare(&mut src, size, "s.mzML").unwrap();
    let ix = mzlab_core::mzidx::build_mzml_to_vec(&p.table, &m, 64 << 20)
        .unwrap()
        .0;
    let get = |bytes: &[u8], name: &str| {
        pfas_text(&[], TABLE.as_bytes(), &[(name, bytes)], usize::MAX).unwrap()
    };
    assert_eq!(get(&m, "s.mzML"), get(&ix, "s.mzidx"));
}

/// A table is sorted by m/z: over the limit the rows kept are the largest of any sample, in table order, and each keeps its own MS2.
#[test]
fn a_long_table_keeps_its_largest_ions_and_says_how_many_rows_it_has() {
    let table = "id,mz,rt,datafile:a:area,datafile:b:area\n1,150.1234,1.0,5,9\n2,301.1234,3.0,,700\n3,350.4321,3.0,10,\n4,412.9664,5.0,900,1\n";
    let m = mzml();
    let run = |table: &str, max: f64| {
        let p = [("max_features".to_string(), mzlab_core::jsonb::num(max))];
        let t = pfas_text(&p, table.as_bytes(), &[("s.mzML", &m)], usize::MAX).unwrap();
        parse(t.as_bytes()).unwrap()
    };
    let ids = |d: &Value| -> Vec<String> {
        let rows = d.get("features").unwrap().arr();
        rows.iter()
            .map(|r| r.get("id").and_then(Value::str).unwrap().to_string())
            .collect()
    };
    let d = run(table, 2.0);
    assert_eq!(
        (ids(&d), f(&d, "table_features")),
        (vec!["2".into(), "4".into()], 4.0)
    );
    let rows = d.get("features").unwrap().arr();
    assert!(rows[0].get("ms2").unwrap().is_null());
    assert_eq!(f(rows[1].get("ms2").unwrap(), "evidence"), 7.0);
    assert_eq!(
        ids(&run(table, 4.0)).len(),
        4,
        "a table within the limit is whole"
    );
    let bare = "id,mz,rt\n1,150.1234,1.0\n2,301.1234,3.0\n3,412.9664,5.0\n";
    assert_eq!(ids(&run(bare, 2.0)), ["1", "2"], "no area: the first rows");
}

const C13: f64 = 1.003_354_835_07;

fn labelled_doc(table: &str, peaks: &[(f64, f32)], prec: f64) -> Value {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(1).unwrap();
    w.spectrum(&spec(0, 2, 5.0, Some(prec), peaks)).unwrap();
    w.close_spectra().unwrap();
    let m = w.finish().unwrap();
    let text = pfas_text(&[], table.as_bytes(), &[("s.mzML", &m)], usize::MAX).unwrap();
    parse(text.as_bytes()).unwrap()
}

#[test]
fn a_labelled_standard_is_flagged_and_gets_no_unlabelled_formula() {
    let heavy = PREC + 4.0 * C13;
    let table = format!(
        "id,mz,rt,datafile:s:area\n1,{PREC},5.0,1000\n2,{heavy},5.0,900\n3,462.9632,5.0,800\n"
    );
    let d = labelled_doc(
        &table,
        &[(anion(3), 100.0), (heavy - 43.98983 - C13, 80.0)],
        heavy,
    );
    let rows = d.get("features").unwrap().arr();
    let formula = |i: usize| rows[i].get("formula").and_then(Value::str);
    assert_eq!((formula(0), formula(1)), (Some("C8F15O2"), None));
    assert_eq!(formula(2), Some("C9F17O2"));
    assert!(rows[0].get("labelled").is_none() && rows[2].get("labelled").is_none());
    let l = rows[1].get("labelled").unwrap();
    let signs: Vec<_> = l
        .get("evidence")
        .unwrap()
        .arr()
        .iter()
        .filter_map(Value::str)
        .collect();
    assert_eq!(signs, ["native", "loss_13CO2"]);
    assert_eq!(f(l, "n13c"), 4.0);
    assert_eq!(l.get("formula").and_then(Value::str), Some("[13C]4C4F15O2"));
    assert_eq!(
        l.get("native").unwrap().get("id").and_then(Value::str),
        Some("1")
    );
    // what the search gives to that mass without a label
    assert_eq!(l.get("instead_of").and_then(Value::str), Some("C8H4F15S"));
}

#[test]
fn the_loss_of_13co2_is_enough_without_the_unlabelled_compound() {
    let heavy = PREC + 4.0 * C13;
    let table = format!("id,mz,rt\n2,{heavy},5.0\n");
    let light = heavy - 43.98983;
    let labelled = |peaks: &[(f64, f32)]| {
        let d = labelled_doc(&table, peaks, heavy);
        let row = d.get("features").unwrap().arr()[0].clone();
        (
            row.get("labelled").is_some(),
            row.get("formula").and_then(Value::str).is_some(),
        )
    };
    assert_eq!(labelled(&[(light - C13, 80.0)]), (true, false));
    // the M+1 of an unlabelled acid loses mostly CO2
    assert_eq!(
        labelled(&[(light - C13, 10.0), (light, 80.0)]),
        (false, true)
    );
    assert_eq!(labelled(&[(light, 80.0)]), (false, true));
}

/// An invented chlorinated acid ([M-H]- C8ClF14O2) with its 37Cl line in the three MS1 scans of the peak; `m2` is the M+2 as a fraction of M.
fn chlorinated(m2: f64) -> (f64, Vec<u8>) {
    let mz = 8.0 * 12.0 + 34.968_852_68 + 14.0 * F + 2.0 * 15.994_914_62 + E;
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(3).unwrap();
    for (i, (rt, y)) in [(4.98, 6e5), (5.0, 1e6), (5.02, 7e5)]
        .into_iter()
        .enumerate()
    {
        let peaks = [(mz, y as f32), (mz + 1.997_05, (y * m2) as f32)];
        w.spectrum(&spec(i, 1, rt, None, &peaks)).unwrap();
    }
    w.close_spectra().unwrap();
    (mz, w.finish().unwrap())
}

#[test]
fn the_m_plus_2_of_chlorine_asks_for_a_formula_with_chlorine() {
    let read = |m2: f64, params: &[(String, Value)], index: bool| {
        let (mz, mut m) = chlorinated(m2);
        let table = format!("id,mz,rt\n1,{mz},5.0\n");
        if index {
            let size = m.len() as u64;
            let p = mzlab_core::upload::prepare(&mut m.clone(), size, "s.mzML").unwrap();
            m = mzlab_core::mzidx::build_mzml_to_vec(&p.table, &m, 64 << 20)
                .unwrap()
                .0;
        }
        let name = if index { "s.mzidx" } else { "s.mzML" };
        pfas_text(params, table.as_bytes(), &[(name, &m)], usize::MAX).unwrap()
    };
    let first = |text: &str| {
        let d = parse(text.as_bytes()).unwrap();
        d.get("features").unwrap().arr()[0].clone()
    };
    let text = read(0.33, &[], false);
    assert_eq!(text, read(0.33, &[], true), "the index says the same");
    let a = first(&text);
    assert_eq!(a.get("formula").and_then(Value::str), Some("C8ClF14O2"));
    let cl = a.get("chlorine").unwrap();
    assert_eq!((f(cl, "atoms"), f(cl, "m2_ratio")), (1.0, 0.33));
    assert!(matches!(cl.get("applied"), Some(Value::Bool(true))));
    let old = cl.get("instead_of").and_then(Value::str);

    let no = first(&read(0.01, &[], false));
    assert!(no.get("chlorine").is_none(), "no 37Cl line, no chlorine");
    assert_eq!(no.get("formula").and_then(Value::str), old);

    // the elements the user gave are not widened: the pattern is said, the formula stays
    let own = (
        "elements".to_string(),
        mzlab_core::jsonb::text("C:1-30,H:0-10,F:3-40,O:0-6,N:0-1"),
    );
    let mine = first(&read(0.33, &[own], false));
    let cl = mine.get("chlorine").unwrap();
    assert!(matches!(cl.get("applied"), Some(Value::Bool(false))));
    assert!(cl.get("instead_of").unwrap().is_null());
}
