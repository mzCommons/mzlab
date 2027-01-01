//! The `method/1` document of the real Agilent runs (skipped without the data repository): what the sections say, that no field of the side files is
//! left out of `campi`, and that the mzML carries the same document.

#![allow(clippy::disallowed_methods)] // tests compare against the standard sorts

mod agilent_folder;
mod conv_help;

use agilent_folder::*;
use mzlab_core::agilent::AgilentD;
use mzlab_core::method::{from_userparam, Source};
use serde_json::Value;

const TEXTS: [&str; 3] = ["acqmeth.txt", "runstart.txt", "IndexedDataConverter.log"];

fn source(_: &AgilentD) -> Source {
    Source {
        format: "agilent-d",
        files: vec![],
        sample: None,
    }
}

fn parse(doc: &str) -> Value {
    serde_json::from_str(doc).expect("the document is JSON")
}

#[test]
fn the_document_of_a_real_run_says_what_the_files_say() {
    let Some(all) = folders() else { return };
    for f in all {
        let d = Folder::load(&f).open();
        let label = d.name.clone();
        let doc = parse(&d.method(&source(&d)));
        assert_eq!(doc["schema"], "method/1", "{label}");
        assert_eq!(doc["origin"]["format"], "agilent-d", "{label}");
        // every key of the document and of its sections is one the schema knows
        let schema: Value =
            serde_json::from_str(include_str!("../../../mzlab/web/schemi/method-1.json")).unwrap();
        for (key, value) in doc.as_object().unwrap() {
            let section = &schema["properties"][key.as_str()];
            assert!(!section.is_null(), "{label}: {key} is not in the schema");
            if let (Some(known), Some(have)) =
                (section["properties"].as_object(), value.as_object())
            {
                for k in have.keys() {
                    assert!(
                        known.contains_key(k),
                        "{label}: {key}.{k} is not in the schema"
                    );
                }
            }
        }
        let dev = d.device.as_ref().unwrap();
        assert_eq!(doc["instrument"]["series"], dev.serial.as_str(), "{label}");
        assert!(
            doc["instrument"]["model"]
                .as_str()
                .unwrap()
                .contains(&dev.model),
            "{label}"
        );
        assert_eq!(doc["sample"]["name"], d.sample_name().unwrap(), "{label}");
        assert_eq!(doc["ms"]["source"]["type"], "EI", "{label}");
        let exps = doc["ms"]["periods"][0]["experiments"].as_array().unwrap();
        let m = d.method.as_ref().unwrap();
        if m.mode == "SIM" {
            assert_eq!(
                exps.len(),
                m.groups.len(),
                "{label}: one experiment per group"
            );
            let ions: usize = m.groups.iter().map(|g| g.ions.len()).sum();
            let listed: usize = exps
                .iter()
                .map(|e| {
                    e["parameters"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|p| p["unit"] == "m/z")
                        .count()
                })
                .sum();
            assert_eq!(listed, ions, "{label}: ions of the groups");
        } else {
            if m.mode == "SIM/Scan" {
                assert_eq!(exps.len(), 1 + m.groups.len(), "{label}: scan and groups");
            }
            let mz = exps[0]["mz"].as_array().unwrap();
            assert_eq!(
                (mz[0].as_f64(), mz[1].as_f64()),
                (m.low_mass, m.high_mass),
                "{label}"
            );
        }
        assert!(
            doc["raw"].as_array().unwrap().len() >= 2,
            "{label}: the texts"
        );
    }
}

#[test]
fn no_field_of_the_side_files_is_left_out_of_campi() {
    let Some(all) = folders() else { return };
    for f in all {
        let d = Folder::load(&f).open();
        let doc = parse(&d.method(&source(&d)));
        let fields = doc["fields"].as_array().unwrap();
        let in_fields = |i: &&mzlab_core::agilent::meta::Item| {
            !(i.name == "text" && TEXTS.contains(&i.origin.as_str())) && !i.value.is_empty()
        };
        let wanted = d.metadata.iter().filter(in_fields).count();
        assert_eq!(fields.len(), wanted, "{}: fields in campi", d.name);
        for i in d.metadata.iter().filter(in_fields) {
            assert!(
                fields.iter().any(|c| c["origin"] == i.origin.as_str()
                    && c["key"] == i.name.as_str()
                    && c["value"] == i.value.as_str()),
                "{}: {} {} is missing",
                d.name,
                i.origin,
                i.name
            );
        }
        // the whole texts are in grezzo
        for t in d
            .metadata
            .iter()
            .filter(|i| i.name == "text" && TEXTS.contains(&i.origin.as_str()))
        {
            let found = doc["raw"].as_array().unwrap().iter().any(|g| {
                g["text"].as_str().is_some_and(|x| {
                    t.value
                        .trim()
                        .starts_with(x.chars().take(40).collect::<String>().as_str())
                })
            });
            assert!(found, "{}: text of {} is not in grezzo", d.name, t.origin);
        }
    }
}

#[test]
fn the_mzml_carries_the_same_document() {
    let Some(all) = folders() else { return };
    let out = conv_help::mzml_folder(&all[0]);
    let text = String::from_utf8(out).unwrap();
    let head = &text[text.find("<run ").unwrap()..];
    let doc = from_userparam(head).expect("the mzML has the document");
    let json = parse(&doc);
    assert_eq!(json["schema"], "method/1");
    let sha = json["origin"]["file"].as_array().unwrap();
    assert!(sha
        .iter()
        .any(|f| f["name"] == "AcqData/MSPeak.bin"
            && f["sha1"].as_str().is_some_and(|h| h.len() == 40)));
}
