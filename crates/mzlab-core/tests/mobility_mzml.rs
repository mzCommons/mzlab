//! Ion mobility in an mzML: the arrays (`MS:1003006`, `MS:1002477`...) and the scan attributes (`MS:1002815`, `MS:1002476`) are read, shown as `IMS` in the
//! information of the file and as a column of the scan. Files built here; a file without mobility does not change.

use mzlab_core::idxread::Index;
use mzlab_core::iteminfo::{facts_from, item_info, Meta};
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::{self, Item};
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::routes::{Query, Routes};
use mzlab_core::source::Scansioni;
use mzlab_core::upload::prepare;

fn b64(vals: &[f64]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = vals.iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut s = String::new();
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() {
                A[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    s
}

fn array(acc: &str, name: &str, vals: &[f64]) -> String {
    format!("<binaryDataArray encodedLength=\"{}\"><cvParam cvRef=\"MS\" accession=\"MS:1000523\" name=\"64-bit float\"/><cvParam cvRef=\"MS\" accession=\"MS:1000576\" name=\"no compression\"/><cvParam cvRef=\"MS\" accession=\"{acc}\" name=\"{name}\"/><binary>{}</binary></binaryDataArray>", vals.len() * 12, b64(vals))
}

/// A spectrum with 3 peaks; `scan_cv` goes in its `<scan>`, `extra` after the m/z and intensity arrays.
fn spectrum(i: usize, rt: f64, scan_cv: &str, extra: &str) -> String {
    format!(
        "<spectrum index=\"{i}\" id=\"scan={}\" defaultArrayLength=\"3\"><cvParam cvRef=\"MS\" accession=\"MS:1000511\" name=\"ms level\" value=\"1\"/><cvParam cvRef=\"MS\" accession=\"MS:1000130\" name=\"positive scan\"/><cvParam cvRef=\"MS\" accession=\"MS:1000127\" name=\"centroid spectrum\"/><cvParam cvRef=\"MS\" accession=\"MS:1000285\" name=\"total ion current\" value=\"30\"/><scanList count=\"1\"><scan><cvParam cvRef=\"MS\" accession=\"MS:1000016\" name=\"scan start time\" value=\"{rt}\" unitCvRef=\"UO\" unitAccession=\"UO:0000031\" unitName=\"minute\"/>{scan_cv}</scan></scanList><binaryDataArrayList count=\"3\">{}{}{extra}</binaryDataArrayList></spectrum>",
        i + 1,
        array("MS:1000514", "m/z array", &[100.0, 200.0, 300.0]),
        array("MS:1000515", "intensity array", &[10.0, 20.0, 30.0]),
    )
}

fn mzml(spectra: &[String]) -> Vec<u8> {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<mzML xmlns=\"http://psi.hupo.org/ms/mzml\" version=\"1.1.0\"><cvList count=\"1\"><cv id=\"MS\" fullName=\"PSI-MS\" version=\"4.1.0\" URI=\"x\"/></cvList><run id=\"r\"><spectrumList count=\"{}\" defaultDataProcessingRef=\"d\">{}</spectrumList></run></mzML>",
        spectra.len(),
        spectra.concat()
    )
    .into_bytes()
}

fn k0(v: f64) -> String {
    format!("<cvParam cvRef=\"MS\" accession=\"MS:1002815\" name=\"inverse reduced ion mobility\" value=\"{v}\" unitCvRef=\"MS\" unitAccession=\"MS:1002814\" unitName=\"volt-second per square centimeter\"/>")
}

fn index_of(bytes: &[u8]) -> Index<Vec<u8>> {
    let mut src = bytes.to_vec();
    let p = prepare(&mut src, bytes.len() as u64, "t.mzML").unwrap();
    let (idx, _) = build_mzml_to_vec(&p.table, bytes, 64 << 20).unwrap();
    let len = idx.len() as u64;
    Index::open(idx, len).unwrap()
}

fn info_of(bytes: Vec<u8>) -> String {
    let mut idx = index_of(&bytes);
    let end = idx.scans.last().map_or(0, |s| s.end);
    let size = bytes.len() as u64;
    let mut mz = Mzml::new(bytes, size);
    let facts = facts_from(&mut mz, end, 0, false).unwrap();
    let meta = Meta {
        file: "t.mzML".into(),
        label: "t".into(),
        ..Meta::default()
    };
    item_info(&mut idx, &facts, &meta, None).unwrap()
}

fn mobility_items(bytes: &[u8]) -> Vec<mzml::Mobility> {
    let mut out = vec![];
    mzml::parse(bytes, |it| {
        if let Item::Mobility(m) = it {
            out.push(m);
        }
    })
    .unwrap();
    out
}

#[test]
fn the_array_and_the_scan_attribute_are_parsed() {
    let sp = vec![
        spectrum(
            0,
            1.0,
            &k0(0.85),
            &array(
                "MS:1003006",
                "mean inverse reduced ion mobility array",
                &[0.8, 0.9, 1.0],
            ),
        ),
        spectrum(
            1,
            2.0,
            "",
            &array(
                "MS:1002477",
                "mean ion mobility drift time array",
                &[5.0, 6.0, 7.0],
            ),
        ),
        spectrum(2, 3.0, "", ""),
    ];
    let items = mobility_items(&mzml(&sp));
    assert_eq!(items.len(), 2, "a spectrum without mobility gives no item");
    assert_eq!(
        (
            items[0].index,
            items[0].unit,
            items[0].values.clone(),
            items[0].scan
        ),
        (0, "k0", Some(vec![0.8, 0.9, 1.0]), Some((0.85, "k0")))
    );
    assert_eq!(
        (
            items[1].index,
            items[1].unit,
            items[1].values.clone(),
            items[1].scan
        ),
        (1, "ms", Some(vec![5.0, 6.0, 7.0]), None)
    );
}

#[test]
fn an_array_of_another_length_is_dropped() {
    let bad = array(
        "MS:1003006",
        "mean inverse reduced ion mobility array",
        &[0.8, 0.9],
    );
    assert!(mobility_items(&mzml(&[spectrum(0, 1.0, "", &bad)])).is_empty());
    let items = mobility_items(&mzml(&[spectrum(0, 1.0, &k0(0.9), &bad)]));
    assert_eq!(
        (items.len(), items[0].values.clone(), items[0].scan),
        (1, None, Some((0.9, "k0")))
    );
}

#[test]
fn the_scan_attribute_gives_ims_and_a_range() {
    let sp = vec![
        spectrum(0, 1.0, &k0(0.8), ""),
        spectrum(1, 2.0, &k0(1.2), ""),
        spectrum(2, 3.0, "", ""),
    ];
    let info = info_of(mzml(&sp));
    assert!(info.contains("\"acq\":[\"MS1\",\"IMS\"]"), "{info}");
    assert!(
        info.contains("\"ims\":{\"unit\":\"k0\",\"min\":0.8,\"max\":1.2,\"n\":2}"),
        "{info}"
    );
    let idx = index_of(&mzml(&sp));
    assert_eq!(idx.scans[0].mobility(), Some((f64::from(0.8f32), "k0")));
    assert_eq!(idx.scans[2].mobility(), None);
}

#[test]
fn the_array_alone_gives_ims_without_a_range() {
    let sp = vec![spectrum(
        0,
        1.0,
        "",
        &array(
            "MS:1003006",
            "mean inverse reduced ion mobility array",
            &[0.8, 0.9, 1.0],
        ),
    )];
    let info = info_of(mzml(&sp));
    assert!(
        info.contains("\"acq\":[\"MS1\",\"IMS\"]") && info.contains("\"ims\":{\"unit\":\"k0\"}"),
        "{info}"
    );
}

#[test]
fn a_file_without_mobility_is_unchanged() {
    let sp = vec![spectrum(0, 1.0, "", ""), spectrum(1, 2.0, "", "")];
    let bytes = mzml(&sp);
    let info = info_of(bytes.clone());
    assert!(
        info.contains("\"acq\":[\"MS1\"]") && !info.contains("\"ims\""),
        "{info}"
    );
    let mut src = bytes.clone();
    let p = prepare(&mut src, bytes.len() as u64, "t.mzML").unwrap();
    let rows: serde_json::Value = serde_json::from_slice(&p.table.scans_json).unwrap();
    assert!(rows
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r.as_array().unwrap().len() == 20));
}

#[test]
fn the_source_gives_the_mobility_of_a_scan() {
    let sp = vec![
        spectrum(
            0,
            1.0,
            &k0(0.85),
            &array(
                "MS:1003006",
                "mean inverse reduced ion mobility array",
                &[0.8, 0.9, 1.0],
            ),
        ),
        spectrum(1, 2.0, "", ""),
    ];
    let bytes = mzml(&sp);
    let idx = index_of(&bytes);
    let mut src = bytes;
    let m = src.mobilita(&idx.scans[0]).unwrap().unwrap();
    assert_eq!(
        (m.unit, m.values, m.scan),
        ("k0", Some(vec![0.8, 0.9, 1.0]), Some((0.85, "k0")))
    );
    assert!(src.mobilita(&idx.scans[1]).unwrap().is_none());
}

#[test]
fn an_ion_at_two_mobilities_is_one_peak_and_its_points_come_on_request() {
    let twice = array("MS:1000514", "m/z array", &[100.0, 100.0, 300.0]);
    let mob = array(
        "MS:1003008",
        "raw inverse reduced ion mobility array",
        &[1.2, 0.8, 1.0],
    );
    let once = array("MS:1000514", "m/z array", &[100.0, 200.0, 300.0]);
    let mut src = mzml(&[spectrum(0, 1.0, "", &mob).replace(&once, &twice)]);
    let mut r = Routes::new(index_of(&src));
    let mut ask = |q: &str| {
        r.mzml_route("/api/scan", &Query::parse(q), &mut src)
            .unwrap()
            .unwrap()
    };
    let peaks = ask("sid=0&hr=0");
    assert!(
        peaks.contains("\"mz\":[100,300],\"y\":[30,30]") && !peaks.contains("\"mob"),
        "{peaks}"
    );
    let points = ask("sid=0&hr=0&mobility=1");
    assert!(
        points.contains(
            "\"mob_unit\":\"k0\",\"mob\":[1.2,0.8,1],\"mob_mz\":[100,100,300],\"mob_y\":[10,20,30]"
        ),
        "{points}"
    );
}

/// Three scans, 1 to 3 min: an ion at m/z 100 with two mobilities, another at 300. The third scan is before the ramp moved by 0.001.
fn two_isomers() -> Vec<u8> {
    let twice = array("MS:1000514", "m/z array", &[100.0, 100.0, 300.0]);
    let once = array("MS:1000514", "m/z array", &[100.0, 200.0, 300.0]);
    let scan = |i: usize, mob: [f64; 3]| {
        let a = array("MS:1003008", "raw inverse reduced ion mobility array", &mob);
        spectrum(i, i as f64 + 1.0, "", &a).replace(&once, &twice)
    };
    let sp = [
        scan(0, [0.8, 1.2, 1.0]),
        scan(1, [0.8, 1.2, 1.0]),
        scan(2, [0.801, 1.201, 1.001]),
    ];
    mzml(&sp)
}

fn mobility(bytes: &[u8], q: &str) -> mzlab_core::Result<serde_json::Value> {
    let mut src = bytes.to_vec();
    let mut r = Routes::new(index_of(bytes));
    let t = mzlab_core::mobility_map::route(&mut r, &Query::parse(q), &mut src)?;
    Ok(serde_json::from_str(&t).unwrap())
}

#[test]
fn the_mobilogram_parts_two_ions_of_one_mz() {
    let v = mobility(&two_isomers(), "mz=100&tol=0.01").unwrap();
    assert_eq!(v["schema"], "mobilogram/1");
    // the ramp that moved by a small part of a step adds to the same rows; the step of the other ion is there with no intensity
    assert_eq!(v["mob"], serde_json::json!([0.8, 1, 1.2]));
    assert_eq!(v["y"], serde_json::json!([30, 0, 60]));
    assert_eq!(
        v["apex"],
        serde_json::json!({"mob": 1.2, "y": 60, "width": null})
    );
    assert_eq!((&v["scans"], &v["unit"]), (&3.into(), &"k0".into()));
}

#[test]
fn the_map_holds_every_intensity_of_the_window() {
    let v = mobility(&two_isomers(), "rt0=1&rt1=2&nmz=4").unwrap();
    assert_eq!(v["schema"], "mobility-map/1");
    assert_eq!(
        (v["mz0"].as_f64(), v["mz1"].as_f64()),
        (Some(100.0), Some(300.0))
    );
    assert_eq!(
        (v["nmz"].as_i64(), v["nmob"].as_i64(), v["scans"].as_i64()),
        (Some(4), Some(3), Some(2))
    );
    assert_eq!(v["sum"].as_f64(), Some(120.0));
    let bytes: Vec<u8> = [
        20.0f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 60.0, 40.0, 0.0, 0.0, 0.0,
    ]
    .iter()
    .flat_map(|y| y.to_le_bytes())
    .collect();
    use base64::Engine;
    assert_eq!(
        v["data"],
        base64::engine::general_purpose::STANDARD.encode(bytes)
    );
}

#[test]
fn a_window_between_two_scans_takes_the_nearest() {
    let v = mobility(&two_isomers(), "rt0=2.2&rt1=2.3&mz=300&tol=0.01").unwrap();
    assert_eq!(
        (v["scans"].as_i64(), v["rt0"].as_f64()),
        (Some(1), Some(2.0))
    );
}

#[test]
fn one_mobility_for_the_scan_is_the_one_of_its_points() {
    let sp = [
        spectrum(0, 1.0, &k0(0.8), ""),
        spectrum(1, 1.0, &k0(0.9), ""),
    ];
    let v = mobility(&mzml(&sp), "mz=200&tol=0.1").unwrap();
    assert_eq!(
        (&v["mob"], &v["y"]),
        (&serde_json::json!([0.8, 0.9]), &serde_json::json!([20, 20]))
    );
}

#[test]
fn no_mobility_no_scans_and_bad_numbers_are_errors() {
    let plain = mzml(&[spectrum(0, 1.0, "", "")]);
    let key = |b: &[u8], q: &str| mobility(b, q).unwrap_err().key;
    assert_eq!(key(&plain, ""), "err.mobility.none");
    let b = two_isomers();
    assert_eq!(key(&b, "level=2"), "err.dad.msNoLevel");
    assert_eq!(key(&b, "mz=100&tol=0"), "err.request.badValue");
    assert_eq!(key(&b, "mz=-1"), "err.request.badValue");
    assert_eq!(key(&b, "nmz=0"), "err.request.badValue");
}

/// Many ions in one call give what the mobilogram of each one gives.
#[test]
fn the_rows_are_the_apexes_of_the_mobilograms() {
    let bytes = two_isomers();
    let mut src = bytes.clone();
    let mut r = Routes::new(index_of(&bytes));
    let ions = "[[7,300,2,3,2],[3,100,1,2,1],[4,100,2.9,3.1,0],[9,555,1,3,1]]";
    let q = Query(vec![("ions".into(), ions.into())]);
    let t = mzlab_core::mobility_map::route(&mut r, &q, &mut src).unwrap();
    let v: serde_json::Value = serde_json::from_str(&t).unwrap();
    assert_eq!(
        (&v["schema"], &v["unit"]),
        (&"mobility-rows/1".into(), &"k0".into())
    );
    let rows = v["rows"].as_array().unwrap();
    // an ion with no signal has no row
    assert_eq!(
        rows.iter()
            .map(|r| r[0].as_i64().unwrap())
            .collect::<Vec<_>>(),
        [7, 3, 4]
    );
    for (row, one) in rows.iter().zip([
        "mz=300&rt0=2&rt1=3&z=2",
        "mz=100&rt0=1&rt1=2&z=1",
        "mz=100&rt0=2.9&rt1=3.1",
    ]) {
        let a = &mobility(&bytes, one).unwrap()["apex"];
        assert_eq!(
            (&row[1], &row[2], &row[3]),
            (&a["mob"], &a["width"], &a["ccs"]),
            "{one}"
        );
    }
    let broken = Query(vec![("ions".into(), "[[1,2]]".into())]);
    let e = mzlab_core::mobility_map::route(&mut r, &broken, &mut src).unwrap_err();
    assert_eq!(e.key, "err.request.badValue");
}
