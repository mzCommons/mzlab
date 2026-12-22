//! Tests of `export.fbmn_bundle`: an invented table of 3 rows and 2 files, an MGF with several scans per row, and an `ionnet/1` with a null score; the exact files.

use super::*;
use crate::aligned::{Aligned, CELL_ABSENT, CELL_DETECTED};
use crate::recipe::Recipe;
use crate::store::{write_table, Origin};

fn table() -> Vec<u8> {
    let mut t = Aligned::with_capacity(2, 3);
    for (mz, rt) in [(200.1, 1.5), (250.2, 2.5), (300.3, 3.5)] {
        t.mz.push(mz);
        t.rt.push(rt);
        for k in 0..2 {
            let on = !(mz > 300.0 && k == 1);
            t.area.push(if on { 1e6 } else { 0.0 });
            t.height.push(1e5);
            t.apex_rt.push(rt as f32);
            t.width.push(0.1);
            t.state.push(if on { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    write_table(&t, &Recipe::default(), &Origin::default())
}

fn rec(feature: &str, inten: f64, scan: u32) -> String {
    format!("BEGIN IONS\nTITLE=a.{scan}\nPEPMASS=200.1\nRTINSECONDS=90.000\nSCANS={scan}\nMSLEVEL=2\nPRECURSOR_INTENSITY={inten:.1}\nFEATURE_ID={feature}\n100.00000 5.0\nEND IONS\n")
}

fn mgf() -> String {
    [
        rec("1", 10.0, 7),
        rec("1", 50.0, 9),
        rec("1", 20.0, 11),
        rec("2", 5.0, 3),
        rec("99", 1.0, 4),
    ]
    .concat()
}

const GROUPS: &str = r#"{"format":"ionnet/1","edges":[{"ID1":1,"ID2":2,"EdgeType":"MS1 annotation","Score":null,"Annotation":"[M+H]+, [M+Na]+"},{"ID1":1,"ID2":3,"EdgeType":"MS1 correlation","Score":0.91234,"Annotation":""},{"ID1":1,"ID2":77,"EdgeType":"MS1 isotope","Score":1,"Annotation":""}]}"#;

#[test]
fn quant_table_has_the_gnps_columns_and_zero_for_no_peak() {
    let m = bundle(&table(), mgf().as_bytes(), None).unwrap();
    let lines: Vec<&str> = m.quant.lines().collect();
    assert!(lines[0].starts_with("row ID,row m/z,row retention time,"));
    assert!(lines[0].ends_with("Peak area"), "{}", lines[0]);
    assert_eq!(lines[0].matches("Peak area").count(), 2);
    assert_eq!(lines.len(), 4);
    assert!(lines[1].starts_with("1,200.1,1.5,"), "{}", lines[1]);
    assert!(lines[3].ends_with(",0"), "{}", lines[3]);
}

#[test]
fn one_spectrum_per_row_the_most_intense_with_scans_as_the_row_id() {
    let m = bundle(&table(), mgf().as_bytes(), None).unwrap();
    assert_eq!(m.with_spectrum, 2);
    assert_eq!(m.spectra_left_out, 3);
    assert_eq!(m.mgf.matches("BEGIN IONS").count(), 2);
    assert!(m.mgf.contains("PRECURSOR_INTENSITY=50.0"));
    assert!(!m.mgf.contains("PRECURSOR_INTENSITY=10.0"));
    assert!(m.mgf.contains("SCANS=1\n") && m.mgf.contains("SCANS=2\n"));
    assert!(!m.mgf.contains("SCANS=9"));
    assert!(m.warnings.is_empty());
}

#[test]
fn pairs_follow_the_ionnet_edges_and_scores_are_numbers() {
    let m = bundle(&table(), mgf().as_bytes(), Some(GROUPS.as_bytes())).unwrap();
    assert_eq!(
        m.pairs,
        "ID1,ID2,EdgeType,Score,Annotation\n1,2,MS1 annotation,0,\"[M+H]+, [M+Na]+\"\n1,3,MS1 correlation,0.9123,\n"
    );
    assert_eq!(m.edges, 2);
    assert_eq!(m.warnings, vec![WARN_EDGES]);
}

#[test]
fn no_groups_gives_a_header_only_and_no_spectra_a_warning() {
    let m = bundle(&table(), b"", None).unwrap();
    assert_eq!(m.pairs, PAIRS_HEADER);
    assert_eq!(m.warnings, vec![WARN_NO_SPECTRA]);
    assert!(bundle(&table(), b"", Some(b"{}")).is_err());
}

#[test]
fn page_json_carries_the_same_texts() {
    let j = bundle_json(&table(), mgf().as_bytes(), GROUPS.as_bytes()).unwrap();
    let v = json::parse(j.as_bytes()).unwrap();
    let m = bundle(&table(), mgf().as_bytes(), Some(GROUPS.as_bytes())).unwrap();
    assert_eq!(v.get("quant").and_then(Value::str), Some(m.quant.as_str()));
    assert_eq!(v.get("mgf").and_then(Value::str), Some(m.mgf.as_str()));
    assert_eq!(v.get("pairs").and_then(Value::str), Some(m.pairs.as_str()));
}

#[test]
fn an_unfinished_record_is_dropped_counted_and_reported() {
    let broken = format!(
        "{}BEGIN IONS\nFEATURE_ID=2\nPEPMASS=1 1\n",
        rec("1", 10.0, 7)
    );
    let m = bundle(&table(), broken.as_bytes(), None).unwrap();
    assert_eq!((m.with_spectrum, m.spectra_left_out), (1, 1));
    assert_eq!(m.warnings, vec![WARN_MGF]);
    let nested = format!("BEGIN IONS\n{}", rec("1", 10.0, 7));
    let m = bundle(&table(), nested.as_bytes(), None).unwrap();
    assert_eq!((m.with_spectrum, m.warnings), (1, vec![WARN_MGF]));
}

#[test]
fn a_file_name_with_a_comma_is_one_quoted_field() {
    assert_eq!(cell("a,b.mzML Peak area"), "\"a,b.mzML Peak area\"");
}

#[test]
fn a_groups_file_without_an_edge_list_is_refused_and_a_fractional_id_is_not_a_row() {
    assert!(bundle(&table(), b"", Some(br#"{"edges":{}}"#)).is_err());
    let g = r#"{"edges":[{"ID1":1.9,"ID2":2,"EdgeType":"x","Score":1,"Annotation":""}]}"#;
    let m = bundle(&table(), mgf().as_bytes(), Some(g.as_bytes())).unwrap();
    assert_eq!(m.edges, 0);
    assert!(m.warnings.contains(&WARN_EDGES));
}

#[test]
fn the_intensity_after_the_precursor_is_read_and_not_written() {
    // an MGF of an earlier version or of another program; mzmine and MS-DIAL read no precursor from `PEPMASS=200.1 50.0`
    let old = |inten: f64, scan: u32| {
        format!("BEGIN IONS\nTITLE=a.{scan}\nPEPMASS=200.1 {inten:.1}\nMSLEVEL=2\nFEATURE_ID=1\n100.0 5.0\nEND IONS\n")
    };
    let mgf = [old(10.0, 7), old(50.0, 9), old(20.0, 11)].concat();
    let m = bundle(&table(), mgf.as_bytes(), None).unwrap();
    assert!(m.mgf.contains("TITLE=a.9\nPEPMASS=200.1\n"), "{}", m.mgf);
}
