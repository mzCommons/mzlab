// The tests of session.rs.
use super::*;
use crate::session::hard::{Hard, ODD_CHARS};
use mzlab_core::mzml::{ChromKind, Chromatogram, Spectrum};
use mzlab_core::mzmlsrm::ChromTerms;
use mzlab_core::readers::{ChromatogramEntry, Field, Format, Sample, ScanEntry};
use serde_json::Value;

struct Fake {
    samples: Vec<Sample>,
    index: Vec<ScanEntry>,
}

impl Reader for Fake {
    fn format(&self) -> Format {
        Format::Altro("finto")
    }
    fn samples(&self) -> &[Sample] {
        &self.samples
    }
    fn index(&mut self, _: usize) -> Result<&[ScanEntry]> {
        Ok(&self.index)
    }
    fn scan(&mut self, _: usize, k: usize) -> Result<Spectrum> {
        Ok(Spectrum {
            index: k,
            id: format!("scan={k}"),
            level: 1,
            rt: 0.5,
            polarity: 1,
            profile: false,
            filter: "f".into(),
            precursor: None,
            mz: vec![100.0, 200.0],
            intensity: vec![1.5, 2.5],
            wide: None,
        })
    }
    /// A sample named "new" is of a version no real file verified.
    fn method(&mut self, c: usize) -> Result<String> {
        Ok(match self.samples[c].name.as_str() {
            "new" => r#"{"warnings":[{"key":"meta.versionGuessed","place":"p","version":{"format":"thermo-raw","mark":"version","found":"70","read_as":"66"}}]}"#,
            _ => "{}",
        }
        .into())
    }
    fn scan_header(&mut self, _: usize, _: usize) -> Result<Vec<Field>> {
        Ok(vec![Field {
            name: "a".into(),
            valore: "b".into(),
            unita: None,
            cv: Some("MS:1".into()),
        }])
    }
    fn chromatograms(&mut self, _: usize) -> Result<Vec<ChromatogramEntry>> {
        Ok(vec![ChromatogramEntry {
            id: "TIC".into(),
            tipo: ChromKind::Tic,
            unita: "u".into(),
            terms: ChromTerms {
                polarity: -1,
                ce: Some(25.0),
                q1: [Some(0.35), None],
                ..Default::default()
            },
        }])
    }
    fn chromatogram(&mut self, _: usize, id: &str) -> Result<Chromatogram> {
        Ok(Chromatogram {
            index: 0,
            id: id.into(),
            kind: ChromKind::Tic,
            q1: None,
            q3: None,
            unit: "u".into(),
            time: vec![0.0, 1.0],
            intensity: vec![3.0, 4.0],
        })
    }
}

#[test]
fn the_session_answers_and_closes() {
    let mut s = Sessions::default();
    let fin = Fake {
        samples: vec![Sample {
            id: 1,
            name: "a".into(),
            scansioni: 1,
            size: None,
        }],
        index: vec![ScanEntry {
            id: "scan=0".into(),
            rt: 0.5,
            livello: 1,
            polarita: 1,
            tic: 4.0,
            base_peak: Some(200.0),
            filtro: "f".into(),
            precursore: None,
            position: None,
        }],
    };
    let h = s.insert(Box::new(fin));
    let c: serde_json::Value = serde_json::from_str(&s.samples(h).unwrap()).unwrap();
    assert_eq!(c["formato"], "finto");
    assert_eq!(c["campioni"][0]["scans"], 1);
    let i = mzlab_core::transport::decode_index(&s.index(h, 0).unwrap()).unwrap();
    assert_eq!((i[0].id.as_str(), i[0].filtro.as_str()), ("scan=0", "f"));
    let sc = mzlab_core::transport::decode_scansione(0, &s.scan(h, 0, 0).unwrap()).unwrap();
    assert_eq!((sc.mz, sc.intensity), (vec![100.0, 200.0], vec![1.5, 2.5]));
    assert_eq!((sc.level, sc.polarity), (1, 1));
    // the extras of the scan the reader gives (none for this one), asked after `scan_parts` of that scan and with no scan kept
    let none = mzlab_core::transport::encode_extra(&Default::default());
    s.scan_parts(h, 0, 0).unwrap();
    assert_eq!(s.scan_extra(h, 0, 0).unwrap(), none);
    assert_eq!(s.scan_extra(h, 0, 0).unwrap(), none);
    assert_eq!(c["not_carried"], serde_json::json!([]));
    assert!(s.scan_header(h, 0, 0).unwrap().contains("MS:1"));
    assert!(s.chromatograms(h, 0).unwrap().contains("Tic"));
    let terms = "\"terms\":[-1,25,null,0.35,null,null,null]}";
    assert!(s.chromatograms(h, 0).unwrap().contains(terms));
    let x: serde_json::Value = serde_json::from_str(&s.chromatogram(h, 0, "TIC").unwrap()).unwrap();
    assert_eq!(
        x["intensity"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect::<Vec<_>>(),
        [3.0, 4.0]
    );
    assert_eq!(s.method(h, 0).unwrap(), "{}");
    assert_eq!(s.file_header(h, 0).unwrap(), "null");
    s.close(h);
    assert_eq!(s.samples(h).err().map(|e| e.key), Some("error.badIndex"));
}

/// The index crosses as bytes and comes back as it was, with every column (NaN, infinities, 64-bit offsets, the repeated filter once).
#[test]
fn the_index_bytes_round_trip() {
    use mzlab_core::readers::Position;
    let entries = vec![
        ScanEntry {
            id: "scan=1 \"q\"\n\u{8}é".into(),
            rt: 1.0,
            livello: 2,
            polarita: -1,
            tic: 1e21,
            base_peak: None,
            filtro: "FTMS + c ESI Full ms2 445.12@hcd30.00 [50.00-500.00]".into(),
            precursore: Some(445.12),
            position: Some(Position {
                membro: 3,
                offset: 1 << 40,
                length: 77,
            }),
        },
        ScanEntry {
            id: String::new(),
            rt: 0.1 + 0.2,
            livello: 1,
            polarita: 0,
            tic: 0.1 + 0.2,
            base_peak: Some(f64::INFINITY),
            filtro: String::new(),
            precursore: None,
            position: None,
        },
    ];
    let mut s = Sessions::default();
    let h = s.insert(Box::new(Fake {
        samples: vec![],
        index: entries.clone(),
    }));
    let b = s.index(h, 0).unwrap();
    assert_eq!(mzlab_core::transport::decode_index(&b).unwrap(), entries);
}

// `3` and `3.0` are the same number for the page (`JSON.parse`): compare every number as a double
/// Every number as a double, a non-finite one as null.
fn norm(v: Value) -> Value {
    match v {
        Value::Number(n) => n
            .as_f64()
            .and_then(serde_json::Number::from_f64)
            .map_or(Value::Null, Value::Number),
        Value::Array(a) => Value::Array(a.into_iter().map(norm).collect()),
        Value::Object(m) => Value::Object(m.into_iter().map(|(k, v)| (k, norm(v))).collect()),
        v => v,
    }
}

/// A reader whose answers hold the awkward values: control characters, quotes, non-ASCII, NaN, infinities, `-0.0`, numbers at both ends of the range.
/// The points of a trace text are the doubles the reader gave (the sign of zero included), NaN and infinities being null: read here with `f64::from_str`, because serde_json's own
/// reader is not exact to the last bit (no `float_roundtrip`) while `JSON.parse` is.
fn identical_points(text: &str, x: &Chromatogram) {
    let (t_txt, i_txt) = text
        .split_once("\"time\":[")
        .unwrap()
        .1
        .split_once("],\"intensity\":[")
        .unwrap();
    for (txt, orig) in [
        (t_txt, &x.time),
        (i_txt.strip_suffix("]}").unwrap(), &x.intensity),
    ] {
        let read_items: Vec<&str> = txt.split(',').collect();
        assert_eq!(read_items.len(), orig.len());
        for (l, o) in read_items.iter().zip(orig.iter()) {
            if o.is_finite() {
                assert_eq!(l.parse::<f64>().unwrap().to_bits(), o.to_bits(), "{o:e}");
            } else {
                assert_eq!(*l, "null", "{o:e}");
            }
        }
    }
}

/// The texts of the session are what `serde_json::json!` wrote before (kept here as the reference): same parsed values for every function, and the numbers read back bit for bit.
#[test]
fn the_json_texts_equal_serde_json() {
    use serde_json::json;
    let parse = |t: String| -> Value { norm(serde_json::from_str(&t).expect("valid JSON")) };
    let json = |v: Value| norm(v);
    let mut s = Sessions::default();
    let h = s.insert(Box::new(Hard));
    let mut r = Hard;

    let old: Vec<_> = r
        .samples()
        .iter()
        .map(|c| json!({ "id": c.id, "name": c.name, "scans": c.scansioni }))
        .collect();
    assert_eq!(
        parse(s.samples(h).unwrap()),
        json(json!({ "formato": "duro", "campioni": old, "not_carried": [] }))
    );

    let old: Vec<_> = r
        .scan_header(0, 0)
        .unwrap()
        .iter()
        .map(|f| json!({ "name": f.name, "value": f.valore, "unit": f.unita, "cv": f.cv }))
        .collect();
    assert_eq!(
        parse(s.scan_header(h, 0, 0).unwrap()),
        json(Value::Array(old))
    );

    let old: Vec<_> = r
        .chromatograms(0)
        .unwrap()
        .iter()
        .map(|x| json!({ "id": x.id, "kind": format!("{:?}", x.tipo), "unit": x.unita }))
        .collect();
    assert_eq!(
        parse(s.chromatograms(h, 0).unwrap()),
        json(Value::Array(old))
    );

    let x = r.chromatogram(0, ODD_CHARS).unwrap();
    let mut old = json!({ "id": x.id, "kind": format!("{:?}", x.kind), "q1": x.q1, "q3": x.q3, "unit": x.unit, "time": x.time, "intensity": x.intensity });
    let text = s.chromatogram(h, 0, ODD_CHARS).unwrap();
    let mut new_one = parse(text.clone());
    identical_points(&text, &x);
    for v in [&mut old, &mut new_one] {
        let m = v.as_object_mut().unwrap();
        m.remove("time");
        m.remove("intensity");
    }
    assert_eq!(new_one, json(old));

    let t = r.mzml_header(0).unwrap().unwrap();
    let old = json!({
        "run": t.run, "sources": t.sources, "instrument": t.instrument, "components": t.components,
        "software": [t.software.0, t.software.1], "acquired": t.acquired, "serial": t.serial,
        "source_sha1": t.source_sha1, "source_cv": t.source_cv, "sample": t.sample,
        "run_params": t.run_params, "content": t.content, "extra_software": t.extra_software,
        "no_ms1": t.no_ms1, "centroided": t.centroided,
    });
    assert_eq!(parse(s.file_header(h, 0).unwrap()), json(old));
    assert_eq!(s.file_header(h, 1).unwrap(), "null");
    // a reader with no lighter header gives the builder the whole one
    assert_eq!(s.table_header(h, 0).unwrap(), s.file_header(h, 0).unwrap());
    assert_eq!(s.table_header(h, 1).unwrap(), "null");
}

/// Speed of `chromatogram` on a trace of 1M points (run with `cargo test -p mzlab-lettori-wasm --release -- --ignored --nocapture`).
#[test]
#[ignore]
fn measure_a_chromatogram_of_a_million_points() {
    struct Long(Vec<f64>);
    impl Reader for Long {
        fn format(&self) -> Format {
            Format::Altro("lungo")
        }
        fn samples(&self) -> &[Sample] {
            &[]
        }
        fn index(&mut self, _: usize) -> Result<&[ScanEntry]> {
            Ok(&[])
        }
        fn scan(&mut self, _: usize, _: usize) -> Result<Spectrum> {
            Err(mzlab_core::Error::new("error.badIndex"))
        }
        fn scan_header(&mut self, _: usize, _: usize) -> Result<Vec<Field>> {
            Ok(vec![])
        }
        fn chromatograms(&mut self, _: usize) -> Result<Vec<ChromatogramEntry>> {
            Ok(vec![])
        }
        fn chromatogram(&mut self, _: usize, id: &str) -> Result<Chromatogram> {
            Ok(Chromatogram {
                index: 0,
                id: id.into(),
                kind: ChromKind::Tic,
                q1: None,
                q3: None,
                unit: "u".into(),
                time: self.0.clone(),
                intensity: self.0.clone(),
            })
        }
        fn method(&mut self, _: usize) -> Result<String> {
            Ok("{}".into())
        }
    }
    let points: Vec<f64> = (0..1_000_000)
        .map(|i| i as f64 * 0.0013 + (i % 97) as f64 / 7.0)
        .collect();
    let mut s = Sessions::default();
    let h = s.insert(Box::new(Long(points)));
    let t = std::time::Instant::now();
    let n = s.chromatogram(h, 0, "TIC").unwrap().len();
    println!(
        "cromatogramma 1M points: {} ms, {} bytes",
        t.elapsed().as_millis(),
        n
    );
}

/// The site says the read as `file info` does: the `read-report/1` that `readers::report::build` writes over the losses of the sample.
#[test]
fn the_read_report_is_the_one_of_the_core() {
    let mut s = Sessions::default();
    let sample = |id, name: &str| Sample {
        id,
        name: name.into(),
        scansioni: 3,
        size: None,
    };
    let h = s.insert(Box::new(Fake {
        samples: vec![sample(1, "a"), sample(2, "new")],
        index: (0..3)
            .map(|k| ScanEntry {
                id: format!("scan={k}"),
                rt: 0.5,
                livello: 1,
                polarita: 1,
                tic: 1.0,
                base_peak: None,
                filtro: "f".into(),
                precursore: None,
                position: None,
            })
            .collect(),
    }));
    let mut want = mzlab_core::json::Out::default();
    let whole = mzlab_core::readers::Losses::complete(3);
    mzlab_core::json::write_value(
        &mut want,
        &mzlab_core::readers::report::build(&whole, &[], None),
    );
    let got = s.read_report(h, 0).unwrap();
    assert_eq!(got, want.0);
    let v: Value = serde_json::from_str(&got).unwrap();
    assert_eq!(
        (v["schema"].as_str(), v["complete"].as_bool()),
        (Some("read-report/1"), Some(true))
    );
    // a version no real file verified is named, as `file info` and `file convert --json` do
    let v: Value = serde_json::from_str(&s.read_report(h, 1).unwrap()).unwrap();
    assert_eq!(v["version"]["found"], "70");
    assert_eq!(v["complete"], false);
}
