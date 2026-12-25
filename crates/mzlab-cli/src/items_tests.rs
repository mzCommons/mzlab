//! `mzlab-cli file items` on a small mzML written here: a stepped CE (20/35/50 on one precursor) gives `ce_mid` 35 and `ce_spread` 15 in the JSON
//! (the same `ms2_exps` the page reads), a single CE gives null for both.

use mzlab_core::json::parse;

use crate::execute;

fn mzml(ces: &[f64]) -> String {
    let scans: String = ces.iter().enumerate().map(|(i, ce)| format!(
        "<spectrum index=\"{i}\" id=\"scan={i}\" defaultArrayLength=\"1\"><cvParam cvRef=\"MS\" accession=\"MS:1000511\" name=\"ms level\" value=\"2\"/>\
<cvParam cvRef=\"MS\" accession=\"MS:1000127\" name=\"centroid spectrum\" value=\"\"/><scanList count=\"1\"><scan><cvParam cvRef=\"MS\" accession=\"MS:1000016\" name=\"scan start time\" value=\"{}\" unitCvRef=\"UO\" unitAccession=\"UO:0000031\" unitName=\"minute\"/></scan></scanList>\
<precursorList count=\"1\"><precursor><selectedIonList count=\"1\"><selectedIon><cvParam cvRef=\"MS\" accession=\"MS:1000744\" name=\"selected ion m/z\" value=\"253.1\"/></selectedIon></selectedIonList>\
<activation><cvParam cvRef=\"MS\" accession=\"MS:1000045\" name=\"collision energy\" value=\"{ce}\"/></activation></precursor></precursorList>\
<binaryDataArrayList count=\"2\"><binaryDataArray encodedLength=\"12\"><cvParam cvRef=\"MS\" accession=\"MS:1000523\" name=\"64-bit float\"/><cvParam cvRef=\"MS\" accession=\"MS:1000576\" name=\"no compression\"/><cvParam cvRef=\"MS\" accession=\"MS:1000514\" name=\"m/z array\"/><binary>AAAAAAAAWUA=</binary></binaryDataArray>\
<binaryDataArray encodedLength=\"12\"><cvParam cvRef=\"MS\" accession=\"MS:1000523\" name=\"64-bit float\"/><cvParam cvRef=\"MS\" accession=\"MS:1000576\" name=\"no compression\"/><cvParam cvRef=\"MS\" accession=\"MS:1000515\" name=\"intensity array\"/><binary>AAAAAAAAWUA=</binary></binaryDataArray></binaryDataArrayList></spectrum>",
        1.0 + i as f64 * 0.01)).collect();
    format!("<?xml version=\"1.0\"?><mzML xmlns=\"http://psi.hupo.org/ms/mzml\"><run id=\"r\"><spectrumList count=\"{}\">{scans}</spectrumList></run></mzML>", ces.len())
}

fn exps(ces: &[f64], tag: &str) -> Vec<(f64, Option<f64>, Option<f64>)> {
    let p = std::env::temp_dir().join(format!("items-{}-{tag}.mzML", std::process::id()));
    std::fs::write(&p, mzml(ces)).unwrap();
    let o = execute(&[
        "file".to_string(),
        "items".to_string(),
        p.to_string_lossy().into_owned(),
    ]);
    let _ = std::fs::remove_file(&p);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = parse(&o.stdout).unwrap();
    assert_eq!(v.get("schema").unwrap().str(), Some("items/1"));
    v.get("items").unwrap().arr()[0]
        .get("info")
        .unwrap()
        .get("ms2_exps")
        .unwrap()
        .arr()
        .iter()
        .map(|e| {
            (
                e.get("ce").unwrap().f64().unwrap(),
                e.get("ce_mid").and_then(|x| x.f64()),
                e.get("ce_spread").and_then(|x| x.f64()),
            )
        })
        .collect()
}

#[test]
fn a_stepped_ce_has_centre_and_spread_in_the_cli_json() {
    let e = exps(&[20.0, 35.0, 50.0], "step");
    assert_eq!(e.len(), 3);
    assert!(
        e.iter().all(|x| x.1 == Some(35.0) && x.2 == Some(15.0)),
        "{e:?}"
    );
}

#[test]
fn a_single_ce_has_no_spread() {
    let e = exps(&[30.0, 30.0], "one");
    assert_eq!(e, vec![(30.0, None, None)]);
}

#[test]
fn a_ce_that_follows_the_precursor_is_one_experiment() {
    let e = exps(&[31.20471, 31.2048, 31.20466], "ramp");
    assert_eq!(e, vec![(31.20471, None, None)]);
}

/// Every key of `info` is declared in the schema (with its unit), and `items` carries the schema tag first.
#[test]
fn every_item_key_is_in_the_schema() {
    let schema = parse(include_bytes!("../../../docs/schemi/items-1.json")).unwrap();
    let info_props = schema
        .get("properties")
        .unwrap()
        .get("items")
        .unwrap()
        .get("items")
        .unwrap()
        .get("properties")
        .unwrap()
        .get("info")
        .unwrap()
        .get("properties")
        .unwrap();
    let p = std::env::temp_dir().join(format!("items-{}-schema.mzML", std::process::id()));
    std::fs::write(&p, mzml(&[20.0, 35.0, 50.0])).unwrap();
    let o = execute(&[
        "file".to_string(),
        "items".to_string(),
        p.to_string_lossy().into_owned(),
    ]);
    let _ = std::fs::remove_file(&p);
    assert!(o.stdout.starts_with(b"{\"schema\":\"items/1\",\"items\":["));
    let v = parse(&o.stdout).unwrap();
    for it in v.get("items").unwrap().arr() {
        for (k, _) in it.get("info").unwrap().entries() {
            assert!(
                info_props.get(k).is_some(),
                "key `{k}` is not in docs/schemi/items-1.json"
            );
        }
    }
}

/// A scan of the invented file below: `level` 1 or 2, a survey scan or an MS2 tied to scan `parent`.
fn scan(i: usize, level: u8, parent: Option<usize>) -> String {
    let prec = parent.map_or(String::new(), |p| format!(
        "<precursorList count=\"1\"><precursor spectrumRef=\"scan={p}\"><selectedIonList count=\"1\"><selectedIon><cvParam cvRef=\"MS\" accession=\"MS:1000744\" name=\"selected ion m/z\" value=\"{}\"/></selectedIon></selectedIonList></precursor></precursorList>",
        200 + i));
    format!("<spectrum index=\"{i}\" id=\"scan={i}\" defaultArrayLength=\"1\"><cvParam cvRef=\"MS\" accession=\"MS:1000511\" name=\"ms level\" value=\"{level}\"/>\
<cvParam cvRef=\"MS\" accession=\"MS:1000127\" name=\"centroid spectrum\" value=\"\"/><scanList count=\"1\"><scan><cvParam cvRef=\"MS\" accession=\"MS:1000016\" name=\"scan start time\" value=\"{}\" unitCvRef=\"UO\" unitAccession=\"UO:0000031\" unitName=\"minute\"/></scan></scanList>{prec}\
<binaryDataArrayList count=\"2\"><binaryDataArray encodedLength=\"12\"><cvParam cvRef=\"MS\" accession=\"MS:1000523\" name=\"64-bit float\"/><cvParam cvRef=\"MS\" accession=\"MS:1000576\" name=\"no compression\"/><cvParam cvRef=\"MS\" accession=\"MS:1000514\" name=\"m/z array\"/><binary>AAAAAAAAWUA=</binary></binaryDataArray>\
<binaryDataArray encodedLength=\"12\"><cvParam cvRef=\"MS\" accession=\"MS:1000523\" name=\"64-bit float\"/><cvParam cvRef=\"MS\" accession=\"MS:1000576\" name=\"no compression\"/><cvParam cvRef=\"MS\" accession=\"MS:1000515\" name=\"intensity array\"/><binary>AAAAAAAAWUA=</binary></binaryDataArray></binaryDataArrayList></spectrum>",
        1.0 + i as f64 * 0.01)
}

/// The `mode` of every item of an invented file: survey scans each followed by the MS2 scans tied to it (`tied`), or MS2 scans first and survey scans after.
fn modes(tied: bool, tag: &str) -> Vec<String> {
    let mut v = vec![];
    if tied {
        for _ in 0..3 {
            let s = v.len();
            v.push(scan(s, 1, None));
            v.extend((0..2).map(|k| scan(s + 1 + k, 2, Some(s))));
        }
    } else {
        // MS2 scans before any survey scan: nothing to tie them to
        v.extend((0..6).map(|i| scan(i, 2, None)));
        v.extend((6..9).map(|i| scan(i, 1, None)));
    }
    let xml = format!("<?xml version=\"1.0\"?><mzML xmlns=\"http://psi.hupo.org/ms/mzml\"><run id=\"r\"><spectrumList count=\"{}\">{}</spectrumList></run></mzML>", v.len(), v.concat());
    let p = std::env::temp_dir().join(format!("items-{}-{tag}.mzML", std::process::id()));
    std::fs::write(&p, xml).unwrap();
    let o = execute(&[
        "file".to_string(),
        "items".to_string(),
        p.to_string_lossy().into_owned(),
    ]);
    let _ = std::fs::remove_file(&p);
    assert_eq!(o.code, 0, "{}", o.stderr);
    parse(&o.stdout)
        .unwrap()
        .get("items")
        .unwrap()
        .arr()
        .iter()
        .map(|it| {
            it.get("info")
                .unwrap()
                .get("mode")
                .unwrap()
                .str()
                .unwrap()
                .to_string()
        })
        .collect()
}

/// The same mode word for every part of a DDA file; a file whose MS2 scans are not tied to a survey scan keeps its parts apart.
#[test]
fn the_mode_is_one_word_per_file_for_dda_and_per_part_otherwise() {
    let dda = modes(true, "dda");
    assert!(!dda.is_empty() && dda.iter().all(|m| m == "dda"), "{dda:?}");
    let mixed = modes(false, "mixed");
    assert!(
        mixed.contains(&"full".to_string()) && mixed.contains(&"ms2".to_string()),
        "{mixed:?}"
    );
}
