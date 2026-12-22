//! `table.match@1` on an invented family: the row is named after an ammonia loss, the library holds the molecular ion. The queries are made by `rows_mgf` from a
//! written `.mzfeat` and an index, and searched as the step does.

use mzlab_core::error::Error;
use mzlab_core::idxread::Index;
use mzlab_core::json::{parse, Value};
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::upload::prepare;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin, Slice};
use mzlab_feat::table::*;
use mzlab_lib::flowmatch::{match_text_set, MatchJob};
use mzlab_ops::run::table::rows_mgf::rows_mgf;

const LOSS: f64 = 385.0935;
const WHOLE: f64 = 402.12;
const FRAGMENT: f64 = 180.0655;

/// Peaks of the MS2 of each ion: the loss, the molecular ion, a fragment made in the source.
fn peaks(prec: f64) -> Vec<(f64, f32)> {
    match prec {
        x if x == LOSS => vec![(91.05, 50.0), (133.07, 100.0), (205.1, 30.0), (240.2, 20.0)],
        x if x == WHOLE => vec![
            (121.06, 40.0),
            (163.08, 100.0),
            (221.15, 60.0),
            (302.11, 25.0),
        ],
        _ => vec![
            (65.04, 40.0),
            (95.05, 100.0),
            (107.05, 60.0),
            (138.05, 25.0),
        ],
    }
}

fn index(precursors: &[f64]) -> Vec<u8> {
    let head = Header {
        run: "a".into(),
        ..Default::default()
    };
    let mut w = MzmlWriter::new(Vec::new(), &head).unwrap();
    w.open_spectra(precursors.len()).unwrap();
    for (i, &prec) in precursors.iter().enumerate() {
        w.spectrum(&Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 2,
            rt: 5.0 + i as f64 * 0.01,
            polarity: 1,
            profile: false,
            filter: format!("FTMS + c ESI d Full ms2 {prec:.4}@hcd30.00 [50.0000-420.0000]"),
            precursor: Some(prec),
            mz: peaks(prec).iter().map(|p| p.0).collect(),
            intensity: peaks(prec).iter().map(|p| p.1).collect(),
            wide: None,
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let bytes = w.finish().unwrap();
    let mut src = bytes.clone();
    let p = prepare(&mut src, bytes.len() as u64, "a").unwrap();
    build_mzml_to_vec(&p.table, &bytes, 64 << 20).unwrap().0
}

/// One row at `LOSS` whose family holds the molecular ion with `role`, its isotope peak and a fragment made in the source.
fn table(role: u8, ms2_file: u32) -> Vec<u8> {
    let mut t = Aligned::with_capacity(1, 1);
    t.mz.push(LOSS);
    t.rt.push(5.0);
    t.area.push(1e6);
    t.height.push(1e5);
    t.apex_rt.push(5.0);
    t.width.push(0.2);
    t.state.push(CELL_DETECTED);
    t.meta.push(&RowQ {
        rt_lo: 4.9,
        rt_hi: 5.1,
        ms2_file,
        ..RowQ::NONE
    });
    t.member_start = vec![0, 4];
    t.member_mz = vec![LOSS, WHOLE, WHOLE + 1.00335, FRAGMENT];
    t.member_rt = vec![5.0; 4];
    t.member_role = vec![ROLE_M, role, ROLE_ISOTOPE, ROLE_ISF];
    let origin = Origin {
        inputs: vec![("a".into(), String::new())],
        ..Default::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

fn entry(name: &str, prec: f64) -> String {
    let p: String = peaks(prec)
        .iter()
        .map(|(m, i)| format!("{m} {i}\n"))
        .collect();
    format!("BEGIN IONS\nNAME={name}\nPEPMASS={prec}\nCHARGE=1+\nADDUCT=[M+H]+\n{p}END IONS\n")
}

/// The hits of the row against a library with `entries`.
fn hits(table: &[u8], idx: &[u8], entries: &[(&str, f64)]) -> Vec<Value> {
    let samples = mzlab_feat::samples::to_json(&mzlab_feat::samples::propose(&[(
        "a".to_string(),
        String::new(),
    )]));
    let params = vec![
        ("precursor_ppm".to_string(), Value::Num(10.0)),
        ("tol_da".to_string(), Value::Num(0.0)),
        ("min_score".to_string(), Value::Num(0.6)),
        ("min_shared".to_string(), Value::Num(3.0)),
        ("top_n".to_string(), Value::Num(5.0)),
    ];
    let mgf = rows_mgf(
        &mut Slice(table),
        table.len() as u64,
        samples.as_bytes(),
        &params,
        "",
        |k| match k {
            0 => Index::open(Slice(idx), idx.len() as u64),
            _ => Err(Error::new("err.flow.tablematch.files")),
        },
    )
    .unwrap();
    let lib: String = entries.iter().map(|(n, p)| entry(n, *p)).collect();
    let job = MatchJob {
        step: "table.match",
        algorithm: None,
        params: &params,
    };
    let text = match_text_set(
        &job,
        ("rows.mgf", mgf.as_bytes()),
        &[("l.mgf", lib.as_bytes())],
    )
    .unwrap();
    parse(text.as_bytes())
        .unwrap()
        .get("hits")
        .unwrap()
        .arr()
        .to_vec()
}

fn text<'a>(h: &'a Value, k: &str) -> &'a str {
    h.get(k).and_then(|x| x.str()).unwrap_or("")
}

#[test]
fn another_ion_of_the_row_finds_the_compound_and_the_hit_names_that_ion() {
    let idx = index(&[LOSS, WHOLE]);
    for role in [ROLE_ADDUCT, ROLE_UNDETERMINED] {
        for ms2_file in [0, NO_FILE] {
            let h = hits(&table(role, ms2_file), &idx, &[("Whole", WHOLE)]);
            assert_eq!(h.len(), 1);
            assert_eq!((text(&h[0], "query"), text(&h[0], "name")), ("1", "Whole"));
            let ion = h[0].get("ion").unwrap();
            assert_eq!(ion.get("mz").and_then(|x| x.f64()), Some(WHOLE));
            assert_eq!(text(ion, "library"), "[M+H]+");
            assert_eq!(text(ion, "role"), mzlab_feat::famrecord::role_name(role));
        }
    }
}

#[test]
fn the_hits_of_two_ions_are_one_list_and_the_reference_carries_no_ion() {
    let h = hits(
        &table(ROLE_ADDUCT, 0),
        &index(&[LOSS, WHOLE]),
        &[("Whole", WHOLE), ("Loss", LOSS)],
    );
    let mut names: Vec<_> = h
        .iter()
        .map(|x| (text(x, "name"), x.get("ion").is_some()))
        .collect();
    names.sort_unstable();
    assert_eq!(names, [("Loss", false), ("Whole", true)]);
    assert!(h.iter().all(|x| text(x, "query") == "1"));
}

#[test]
fn a_fragment_made_in_the_source_and_an_ion_without_ms2_give_no_name() {
    let t = table(ROLE_ADDUCT, 0);
    let all = index(&[LOSS, WHOLE, FRAGMENT]);
    assert!(hits(&t, &all, &[("Other compound", FRAGMENT)]).is_empty());
    assert!(hits(&t, &index(&[LOSS]), &[("Whole", WHOLE)]).is_empty());
}
