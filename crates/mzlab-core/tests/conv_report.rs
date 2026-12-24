//! `conversion/1` in the `<run>` of every conversion: the reader, the version, the fields counted and each gap the format declares with its reason; and
//! the traces of a reader that are not mass-spectrometer chromatograms (pressure, device) written with their term.

mod agilent_synth;
mod conv_help;

use agilent_synth::{encode, sample};
use mzlab_core::json;
use mzlab_core::mzml::{self, ChromKind, Chromatogram};
use mzlab_core::mzmlwrite::{Header, MzmlWriter, Options};
use mzlab_core::readers::FileSet;

/// The `conversion/1` document of an mzML as `Conversione` writes it.
pub fn conv_di(xml: &[u8]) -> json::Value {
    let t = String::from_utf8_lossy(xml);
    let key = "name=\"mzLab conversion/1\" value=\"";
    let v = &t[t.find(key).expect("conversion/1 in the run") + key.len()..];
    let v = &v[..v.find("\"/>").unwrap()];
    let v = v
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    json::parse(v.as_bytes()).unwrap_or_else(|e| panic!("{e:?}: {v}"))
}

/// Every declared gap has a field and a reason; the document names the reader and the version of the program.
pub fn check(doc: &json::Value, reader: &str) {
    for old in [
        "lettore",
        "versione",
        "compressore",
        "campi_cv",
        "campi_user",
        "non_portati",
    ] {
        assert!(doc.get(old).is_none(), "Italian key {old} in conversion/1");
    }
    assert_eq!(
        doc.get("schema").and_then(|s| s.str()),
        Some("conversion/1")
    );
    assert_eq!(doc.get("reader").and_then(|s| s.str()), Some(reader));
    assert_eq!(
        doc.get("version").and_then(|s| s.str()),
        Some(env!("CARGO_PKG_VERSION"))
    );
    assert!(doc.get("cv_fields").and_then(|n| n.f64()).is_some());
    assert!(doc.get("user_fields").and_then(|n| n.f64()).is_some());
    for g in doc.get("not_carried").expect("not_carried").arr() {
        let field = g.get("field").and_then(|s| s.str()).unwrap_or("");
        let reason = g.get("reason").and_then(|s| s.str()).unwrap_or("");
        assert!(
            !field.is_empty() && !reason.is_empty(),
            "a gap without a reason: {field:?}"
        );
    }
}

#[test]
fn an_agilent_conversion_carries_conv_with_its_gaps_and_reasons() {
    let (idx, peak) = encode(&sample());
    let xml = conv_help::mzml(FileSet {
        members: vec![
            conv_help::member("x.D/AcqData/MSScan.bin", &idx),
            conv_help::member("x.D/AcqData/MSPeak.bin", &peak),
        ],
    });
    let doc = conv_di(&xml);
    check(&doc, "agilent-d");
    assert!(
        !doc.get("not_carried").unwrap().arr().is_empty(),
        "the format declares what it leaves out"
    );
}

/// A whole folder reads every scan it declares; one cut short in a record says, in `conversion/1`, how many scans it declares, how many were read and why.
#[test]
fn a_cut_folder_writes_the_scans_declared_and_read_in_conv() {
    const MSTS: &[u8] = b"<?xml version=\"1.0\"?><TimeSegments><TimeSegment><StartTime>3</StartTime><EndTime>3.1</EndTime><NumOfScans>4</NumOfScans></TimeSegment></TimeSegments>";
    let (idx, peak) = encode(&sample());
    let doc = |scan: &[u8]| {
        conv_di(&conv_help::mzml(FileSet {
            members: vec![
                conv_help::member("x.D/AcqData/MSScan.bin", scan),
                conv_help::member("x.D/AcqData/MSPeak.bin", &peak),
                conv_help::member("x.D/AcqData/MSTS.xml", MSTS),
            ],
        }))
    };
    let n = |d: &json::Value, k: &str| d.get(k).and_then(|v| v.f64()).unwrap();
    let whole = doc(&idx);
    check(&whole, "agilent-d");
    assert_eq!(whole.get("partial").and_then(|p| p.bool()), Some(false));
    assert_eq!(n(&whole, "declared"), n(&whole, "read"));
    assert!(whole.get("loss").is_none());
    let cut = doc(&idx[..idx.len() - 7]);
    check(&cut, "agilent-d");
    assert_eq!(cut.get("partial").and_then(|p| p.bool()), Some(true));
    assert_eq!((n(&cut, "read"), n(&cut, "declared")), (3.0, 4.0));
    assert_eq!(
        cut.get("loss").and_then(|s| s.str()),
        Some("warn.file.truncated")
    );
}

#[test]
fn pressure_and_device_traces_are_written_with_their_term_and_unit() {
    let trace = |id: &str, kind, unit: &str| Chromatogram {
        index: 0,
        id: id.into(),
        kind,
        q1: None,
        q3: None,
        unit: unit.into(),
        time: vec![0.0, 1.0, 2.0],
        intensity: vec![10.0, 20.0, 30.0],
    };
    let mut w =
        MzmlWriter::with_options(Vec::new(), &Header::default(), Options::default()).unwrap();
    w.open_chromatograms(2).unwrap();
    w.chromatogram(&trace("Pump Pressure", ChromKind::Pressure, "pascal"))
        .unwrap();
    w.chromatogram(&trace(
        "Column temperature",
        ChromKind::Analog,
        "degree Celsius",
    ))
    .unwrap();
    w.close_chromatograms().unwrap();
    let xml = w.finish().unwrap();
    let text = String::from_utf8_lossy(&xml);
    assert!(text.contains("MS:1003019") && text.contains("MS:1002715"));
    assert!(text.contains("name=\"unit\" value=\"pascal\""));
    assert!(text.contains("name=\"unit\" value=\"degree Celsius\""));
    let run = mzml::read(&xml[..]).unwrap();
    let kinds: Vec<_> = run
        .chromatograms
        .iter()
        .map(|c| (c.id.as_str(), c.kind))
        .collect();
    assert_eq!(
        kinds,
        [
            ("Pump Pressure", ChromKind::Pressure),
            ("Column temperature", ChromKind::Analog)
        ]
    );
    assert_eq!(run.chromatograms[0].intensity, vec![10.0, 20.0, 30.0]);
}

#[test]
fn a_reader_without_profile_refuses_the_profile_route_with_a_key() {
    use mzlab_core::readers::{self, Limits};
    use mzlab_core::readers_mzml::{Conversion, Peaks};
    let (idx, peak) = encode(&sample());
    let mut l = readers::open(
        FileSet {
            members: vec![
                conv_help::member("x.D/AcqData/MSScan.bin", &idx),
                conv_help::member("x.D/AcqData/MSPeak.bin", &peak),
            ],
        },
        &Limits::sito(),
    )
    .unwrap();
    assert!(l.scan_profile(0, 0).unwrap().is_none());
    let conv = Conversion {
        peaks: Peaks::Profilo,
        ..Conversion::default()
    };
    let e = conv
        .write(&mut *l, 0, Vec::new(), &mut |_, _| {})
        .unwrap_err();
    assert_eq!(e.key, "err.conv.noProfile");
}
