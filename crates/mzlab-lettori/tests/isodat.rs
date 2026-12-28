//! The reader of Isodat files (docs/agenti/isodat.md) on files made in the test: every kind, cut files, damaged starts and wrong names. Invented numbers only.
#![cfg(feature = "isodat")]

#[path = "shared/reader_text.rs"]
mod reader_text;

mod common_isodat;

use common_isodat::*;
use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, TRUNCATED};
use reader_text::mzml;

fn open(name: &str, b: Vec<u8>) -> Result<Box<dyn Reader>, String> {
    let fs = FileSet {
        members: vec![Member {
            name: name.into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    mzlab_lettori::open(fs, &Limits::sito()).map_err(|e| e.to_string())
}

fn ids(l: &mut dyn Reader) -> Vec<String> {
    let all = l.chromatograms(0).unwrap();
    all.into_iter().map(|c| c.id).collect()
}

fn method(l: &mut dyn Reader) -> serde_json::Value {
    serde_json::from_str(&l.method(0).unwrap()).unwrap()
}

fn field(m: &serde_json::Value, category: &str, name: &str) -> Vec<String> {
    let all = m["fields"].as_array().unwrap().iter();
    let mine = all.filter(|f| f["origin"] == category && f["key"] == name);
    let word = |v: &serde_json::Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
    mine.map(|f| word(&f["value"])).collect()
}

fn warned(m: &serde_json::Value) -> Vec<String> {
    let all = m["warnings"].as_array().into_iter().flatten();
    all.map(|w| w["key"].as_str().unwrap().to_string())
        .collect()
}

const FLOW: [&str; 6] = [
    "SIM SIC Q1=28 name=N2",
    "SIM SIC Q1=29 name=N2",
    "SIM SIC Q1=30 name=N2",
    "SIM SIC Q1=44 name=CO2",
    "SIM SIC Q1=45 name=CO2",
    "SIM SIC Q1=46 name=CO2",
];

#[test]
fn a_continuous_flow_run_is_one_trace_for_each_collector_of_each_gas() {
    for (name, b) in [("day/run1.DXF", dxf()), ("run1.cf", cf())] {
        let mut l = open(name, b).unwrap();
        assert_eq!(l.format().id(), "thermo-isodat");
        assert!(l.index(0).unwrap().is_empty());
        assert_eq!(ids(&mut *l), FLOW, "{name}");
        for (n, id) in FLOW.iter().enumerate() {
            let t = l.chromatogram(0, id).unwrap();
            let (g, c) = (n / 3, n % 3);
            let time: Vec<f64> = (0..POINTS).map(|k| f64::from(second(k)) / 60.0).collect();
            let y: Vec<f64> = (0..POINTS).map(|k| volts(g, c, k)).collect();
            assert_eq!((t.time, t.intensity), (time, y), "{name} {id}");
            assert_eq!((t.q1, t.unit.as_str()), (Some(GASES[g].1[c]), "mV"));
            assert_eq!(t.kind, ChromKind::Sic);
        }
        assert_eq!(l.losses(0).unwrap().cause, "");
        assert!(warned(&method(&mut *l)).is_empty(), "{name}");
    }
}

#[test]
fn the_table_of_the_peaks_has_the_values_and_the_units_of_the_maker() {
    for b in [dxf(), cf()] {
        let m = method(&mut *open("a.dxf", b).unwrap());
        for (g, (gas, _)) in GASES.iter().enumerate() {
            let row = format!("isodat:peak {gas} {}", g + 1);
            let delta = -3.5 - g as f64;
            assert_eq!(
                field(&m, &row, "d first/second"),
                [delta.to_string()],
                "{row}"
            );
            assert_eq!(field(&m, &row, "Ref. Name"), ["tank"]);
        }
        let all = m["fields"].as_array().unwrap();
        let of = |f: &serde_json::Value, name: &str| f["key"] == name;
        let delta = all.iter().find(|f| of(f, "d first/second")).unwrap();
        assert_eq!(delta["unit"], "per mil vs VPDB");
        // the value of the standards, after the last peak, belongs to no peak
        assert!(all.iter().all(|f| f["value"] != "77"));
    }
}

#[test]
fn the_sample_the_date_and_the_collectors_are_in_the_method() {
    let m = method(&mut *open("a.dxf", dxf()).unwrap());
    assert_eq!(m["sample"]["name"], "leaf α");
    assert_eq!(m["origin"]["acquired"], "2020-09-13T12:26:40Z");
    assert_eq!(field(&m, "isodat:sequence", "Amount"), ["0.5"]);
    assert_eq!(field(&m, "isodat:run", "H3 factor").len(), 1);
    assert_eq!(field(&m, "isodat:CO2", "collector 1 m/z").len(), 1);
    assert_eq!(field(&m, "isodat:messages", "message 1").len(), 1);
    // an older file has its sequence line in a grid
    let m = method(&mut *open("a.cf", cf()).unwrap());
    assert_eq!(m["sample"]["name"], "leaf α");
    assert_eq!(field(&m, "isodat:sequence", "Line"), ["4"]);
    assert!(field(&m, "isodat:sequence", "Comment").is_empty());
}

#[test]
fn a_dual_inlet_run_has_the_reads_of_the_standard_and_of_the_sample_at_their_time() {
    for (name, named) in [("a.did", true), ("a.caf", false)] {
        let mut l = open(name, dual_inlet(named)).unwrap();
        let want: Vec<String> = ["standard", "sample"]
            .iter()
            .flat_map(|role| GASES[1].1.map(|m| format!("SIM SIC Q1={m} name={role}")))
            .collect();
        assert_eq!(ids(&mut *l), want, "{name}");
        let minutes = |place: usize| (place as u32 * STEP) as f64 / 60_000.0;
        let near = |a: &[f64], b: &[f64]| {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
        };
        for c in 0..3 {
            let s = l.chromatogram(0, &want[c]).unwrap();
            let y: Vec<f64> = (0..=CYCLES).map(|k| read(true, k, c)).collect();
            assert_eq!(
                s.intensity, y,
                "{name}: the read before the first cycle is first"
            );
            let t: Vec<f64> = (0..=CYCLES).map(|k| minutes(2 * k)).collect();
            assert!(near(&s.time, &t), "{name}: {:?}", s.time);
            let s = l.chromatogram(0, &want[3 + c]).unwrap();
            let y: Vec<f64> = (0..CYCLES).map(|k| read(false, k, c)).collect();
            assert_eq!(s.intensity, y, "{name}");
            let t: Vec<f64> = (0..CYCLES).map(|k| minutes(2 * k + 1)).collect();
            assert!(near(&s.time, &t), "{name}: {:?}", s.time);
        }
        let m = method(&mut *l);
        assert!(warned(&m).is_empty(), "{name}: {:?}", warned(&m));
        let all = m["fields"].as_array().unwrap();
        let cycles = all.iter().filter(|f| {
            let c = f["origin"].as_str().unwrap();
            c.starts_with("isodat:cycle") || c.starts_with("isodat:standard")
        });
        assert!(cycles.count() >= CYCLES, "{name}");
    }
}

#[test]
fn a_scan_over_the_voltage_says_what_its_axis_holds() {
    let mut l = open("a.scn", scn("Clock")).unwrap();
    assert_eq!(
        ids(&mut *l),
        [
            "SIM SIC Q1=44 name=cup 1",
            "SIM SIC Q1=45 name=cup 2",
            "SIM SIC transition=2 name=cup 3",
        ]
    );
    assert!(warned(&method(&mut *l)).is_empty());
    let mut l = open("a.scn", scn("High Voltage")).unwrap();
    let id = "cup 1 m/z 44 against High Voltage (KV)";
    assert_eq!(ids(&mut *l)[0], id);
    let t = l.chromatogram(0, id).unwrap();
    assert_eq!((t.kind, t.q1), (ChromKind::Analog, None));
    // the axis goes from 2 to 5.9 kV in the file
    let ends = (t.time[0], t.time[POINTS - 1]);
    assert!(
        (ends.0 - 2.0).abs() < 1e-3 && (ends.1 - 5.9).abs() < 1e-3,
        "{ends:?}"
    );
    let m = method(&mut *l);
    assert_eq!(warned(&m), ["meta.notDecoded"]);
    assert_eq!(m["origin"]["acquired"], "2020-09-13T12:26:40Z");
}

#[test]
fn the_mzml_keeps_the_traces_and_their_unit() {
    let mut l = open("a.dxf", dxf()).unwrap();
    let text = mzml(&mut *l);
    assert_eq!(text.matches("<chromatogram ").count(), 6);
    assert!(!text.contains("<spectrum "));
    let unit = r#"<userParam name="unit" value="mV""#;
    assert_eq!(text.matches(unit).count(), 6, "{}", &text[..3000]);
    assert!(text.contains("MS:1000112"), "faraday cup");
}

/// All the values of a trace of `cut` are the first ones of the same trace of the whole file.
fn a_part_of(cut: &mut dyn Reader, whole: &mut dyn Reader) -> usize {
    let known = ids(whole);
    let mut points = 0;
    for id in ids(cut) {
        // without the names of the masses a trace is told by its collector
        if !known.contains(&id) {
            continue;
        }
        let (a, b) = (
            cut.chromatogram(0, &id).unwrap(),
            whole.chromatogram(0, &id).unwrap(),
        );
        assert_eq!(a.intensity[..], b.intensity[..a.intensity.len()], "{id}");
        points += a.intensity.len();
    }
    points
}

#[test]
fn a_cut_file_opens_with_what_it_has_and_says_so() {
    for (name, b) in [
        ("a.dxf", dxf()),
        ("a.cf", cf()),
        ("a.did", dual_inlet(true)),
        ("a.scn", scn("Clock")),
    ] {
        let mut whole = open(name, b.clone()).unwrap();
        let (mut opened, mut most) = (0, 0);
        for part in 1..40 {
            let cut = b[..b.len() * part / 40].to_vec();
            match open(name, cut) {
                Ok(mut l) => {
                    opened += 1;
                    most = most.max(a_part_of(&mut *l, &mut *whole));
                    let m = method(&mut *l);
                    let told = warned(&m).iter().any(|w| w == "meta.truncated");
                    assert!(told, "{name} cut at {part}/40 says nothing");
                }
                Err(e) => assert!(e.contains("err.file.isodatDamaged"), "{name} {part}: {e}"),
            }
        }
        // the masses of a scan are after its points: a cut one has other names
        assert!(
            opened > 5 && (most > 0 || name == "a.scn"),
            "{name}: {opened}"
        );
    }
}

#[test]
fn a_run_cut_among_the_points_counts_the_traces_it_shortens() {
    let b = dxf();
    let last = volts(1, 2, 20).to_le_bytes();
    let at = b.windows(8).position(|w| w == last).unwrap();
    let mut l = open("a.dxf", b[..at].to_vec()).unwrap();
    let lost = l.losses(0).unwrap();
    assert_eq!(lost.cause, TRUNCATED);
    assert!(lost.traces > 0);
    let y = |l: &mut dyn Reader, k: usize| {
        let id = ids(l)[k].clone();
        l.chromatogram(0, &id).unwrap().intensity.len()
    };
    assert_eq!((y(&mut *l, 0), y(&mut *l, 3)), (POINTS, 20));
}

#[test]
fn the_first_bytes_tell_the_format_and_not_the_name() {
    // any name
    assert_eq!(ids(&mut *open("a.bin", dxf()).unwrap()), FLOW);
    // the start is gone, the name and what follows tell it
    let mut b = dxf();
    b[..17].fill(0);
    assert_eq!(ids(&mut *open("a.dxf", b).unwrap()), FLOW);
    // a drawing has the same extension
    let drawing = b"  0\r\nSECTION\r\n  2\r\nHEADER\r\n  9\r\n$ACADVER\r\n".repeat(20);
    assert!(open("plan.dxf", drawing).is_err());
    assert!(open("a.cf", vec![0; 4_000]).is_err());
}
