//! The isomers of a table (`row_split`): each top gets a row with its part of the area, the rows keep the order of the ids and the columns that follow a row,
//! and a row is left whole when a file does not say how it is shared. Invented values.

use mzlab_core::json::Out;
use mzlab_feat::row_mobility::route;
use mzlab_feat::row_split::{split, Split};
use mzlab_feat::samples::{propose, Sample};
use mzlab_feat::store::{read_table, write_table_like, Origin};
use mzlab_feat::table::{Aligned, IsoBlock, RowQ, CELL_ABSENT, CELL_DETECTED};

/// Two files. Row 1 (m/z 200) and row 3 (m/z 300) have a peak in both, row 2 has the m/z of row 1 and elutes a little later.
fn table() -> Aligned {
    let mut t = Aligned::with_capacity(2, 3);
    for (mz, rt, areas) in [
        (200.0, 5.0, [1000.0, 300.0]),
        (200.0, 5.2, [50.0, 60.0]),
        (300.0, 7.0, [400.0, 500.0]),
    ] {
        t.mz.push(mz);
        t.rt.push(rt);
        for a in areas {
            t.area.push(a);
            t.height.push(100.0);
            t.apex_rt.push(rt as f32);
            t.width.push(0.5);
            t.state.push(CELL_DETECTED);
            t.snr.push(40.0);
        }
        t.meta.push(&RowQ {
            rt_lo: rt as f32 - 0.25,
            rt_hi: rt as f32 + 0.25,
            charge: 1,
            ..RowQ::NONE
        });
    }
    t.iso = IsoBlock {
        group: vec![1, 0, 2],
        charge: vec![1, 0, 1],
        family: vec![7, 8, 9],
    };
    t
}

fn samples() -> Vec<Sample> {
    propose(&["s1.mzML", "s2.mzML"].map(|n| (n.to_string(), "00".repeat(32))))
}

fn answer(file: usize, rows: &str) -> String {
    let doc = format!(
        r#"{{"schema":"mobility-rows/1","unit":"k0","ppm":20,"gas":28.0134,"temp":305,"rows":[{rows}]}}"#
    );
    format!(
        r#"{{"file":{file},"answer":{}}}"#,
        Out::default().str(&doc).0
    )
}

/// The first reading: row 1 has two tops, the others one.
fn tops() -> String {
    let a = answer(0, "[1,0.9,0.02,200,[1.0]]");
    let b = answer(1, "[2,0.9,0.02,200,[]],[3,1.2,0.02,210,[]]");
    format!("[{a},{b}]")
}

fn made(parts: &str) -> Split {
    let req = format!(r#"{{"z":0,"answers":{},"parts":{parts}}}"#, tops());
    split(&table(), &samples(), "", &Origin::default(), &req).unwrap()
}

/// The second isomer has a quarter of the area in the first file, elutes 0.3 min later and is not in the second file.
fn parts() -> String {
    let a = answer(
        0,
        "[32,0.9,0.02,200,8,10,5.0],[33,0.9,0.02,200,6,10,5.0],[34,1.1,0.03,240,2,4,5.3]",
    );
    let b = answer(1, "[32,0.9,0.02,200,8,10,5.0],[33,0.9,0.02,200,8,10,5.0]");
    format!("[{a},{b}]")
}

#[test]
fn every_file_with_a_peak_is_asked_for_the_whole_ion_and_its_bands() {
    let req = format!(r#"{{"op":"parts","z":0,"answers":{}}}"#, tops());
    let ions = "[[32,200,4.75,5.25,1],[33,200,4.75,5.25,1,null,1],[34,200,4.75,5.25,1,1,null]]";
    assert_eq!(
        route(&table(), &samples(), &req).unwrap(),
        format!(
            r#"{{"files":[{{"file":0,"ions":{ions},"name":"s1.mzML"}},{{"file":1,"ions":{ions},"name":"s2.mzML"}}]}}"#
        )
    );
}

#[test]
fn a_top_is_a_row_with_its_part_of_the_area() {
    let s = made(&parts());
    let bytes = s.table.unwrap();
    let (t, _) = read_table(&bytes).unwrap();
    assert!(t.is_id_ordered());
    // the second isomer comes after the row of the same m/z that elutes before it
    assert_eq!(t.mz, [200.0, 200.0, 200.0, 300.0]);
    assert_eq!(t.iso.family, [7, 8, 7, 9]);
    assert_eq!(t.area, [750.0, 300.0, 50.0, 60.0, 250.0, 0.0, 400.0, 500.0]);
    assert_eq!((t.height[0], t.height[4]), (100.0, 40.0));
    assert_eq!((t.snr[0], t.snr[4]), (40.0, 16.0));
    assert!((t.rt[2] - 5.3).abs() < 1e-6 && (t.apex_rt[4] - 5.3).abs() < 1e-5);
    assert!((t.meta.rt_lo[2] - 5.05).abs() < 1e-5);
    assert_eq!((t.state[5], t.state[4]), (CELL_ABSENT, CELL_DETECTED));
    assert!(t.apex_rt[5].is_nan() && t.width[5].is_nan() && t.snr[5].is_nan());
    let v: serde_json::Value = serde_json::from_str(&s.doc).unwrap();
    assert_eq!(v["split"], serde_json::json!({"1": [1, 3]}));
    let mob: Vec<f64> = ["1", "2", "3", "4"]
        .iter()
        .map(|i| v["rows"][i]["mob"].as_f64().unwrap())
        .collect();
    assert_eq!(mob, [0.9, 0.9, 1.1, 1.2]);
    // read again, the rows of the new table ask for their band
    let asked = route(&t, &samples(), r#"{"op":"ask","z":0}"#).unwrap();
    assert!(asked.contains("[1,200,4.75,5.25,1,null,1]"), "{asked}");
    assert!(asked.contains(",1,1,null]") && asked.contains("[4,300,6.75,7.25,1]"));
}

#[test]
fn without_the_shares_of_a_file_the_row_stays_whole() {
    let a = parts();
    let only_first = format!("{}]", a.split(",{\"file\":1").next().unwrap());
    let s = made(&only_first);
    assert!(s.table.is_none());
    let v: serde_json::Value = serde_json::from_str(&s.doc).unwrap();
    assert_eq!(
        (&v["whole"], &v["split"]),
        (&serde_json::json!([1]), &serde_json::json!({}))
    );
}

#[test]
fn a_table_that_was_not_split_has_no_new_columns() {
    let bytes = write_table_like(&table(), "", &Origin::default());
    assert!(!String::from_utf8_lossy(&bytes).contains("mob_lo"));
    assert_eq!(read_table(&bytes).unwrap().0.to_bytes(), table().to_bytes());
}
