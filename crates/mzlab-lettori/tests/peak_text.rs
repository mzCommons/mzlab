//! The reader of spectra saved as plain text (docs/agenti/peak-text.md): what each format says of a spectrum, cut files, and texts that are something else. Invented numbers only.
#![cfg(feature = "peaktext")]

#[path = "shared/reader_text.rs"]
mod reader_text;

mod common_peak_text;

use common_peak_text::*;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, INVALID_PEAK, TRUNCATED, UNREAD_LINES};
use reader_text::mzml;

fn open(name: &str, t: &str) -> Result<Box<dyn Reader>, String> {
    let fs = FileSet {
        members: vec![Member {
            name: name.into(),
            dim: t.len() as u64,
            data: Box::new(t.as_bytes().to_vec()),
            sha1: None,
        }],
    };
    mzlab_lettori::open(fs, &Limits::sito()).map_err(|e| e.to_string())
}

fn points(l: &mut dyn Reader, k: usize) -> Vec<(f64, f64)> {
    let s = l.scan(0, k).unwrap();
    let pairs = s.mz.iter().zip(&s.intensity);
    pairs.map(|(m, y)| (*m, f64::from(*y))).collect()
}

/// (level, minutes, polarity, precursor) of each spectrum.
fn lines(l: &mut dyn Reader) -> Vec<(u8, f64, i8, Option<f64>)> {
    let i = l.index(0).unwrap().iter();
    i.map(|e| (e.livello, e.rt, e.polarita, e.precursore))
        .collect()
}

fn field(l: &mut dyn Reader, k: usize, name: &str) -> Option<String> {
    let all = l.scan_header(0, k).unwrap();
    all.into_iter().find(|f| f.name == name).map(|f| f.valore)
}

/// (declared, read, cause) of what is missing.
fn losses(l: &mut dyn Reader) -> (usize, usize, &'static str) {
    let l = l.losses(0).unwrap();
    (l.declared, l.read, l.cause)
}

#[test]
fn an_mgf_gives_each_spectrum_with_its_parameters() {
    let mut l = open("day/list.MGF", MGF).unwrap();
    assert_eq!(l.format().id(), "peak-text");
    let want = [
        (2, 1.5, 1, Some(300.25)),
        (2, 2.01, -1, Some(410.5)),
        (1, 2.5, 0, None),
    ];
    assert_eq!(lines(&mut *l), want);
    let first = [(101.5, 10.0), (150.25, 40.0), (210.75, 5.0)];
    assert_eq!(points(&mut *l, 0), first);
    assert_eq!(points(&mut *l, 1), [(88.25, 7.0), (99.5, 3.0)], "by m/z");
    assert_eq!(field(&mut *l, 0, "scan").as_deref(), Some("12"));
    let title = field(&mut *l, 0, "title");
    assert_eq!(title.as_deref(), Some("first, scan=12"));
    assert_eq!(losses(&mut *l), (3, 3, ""));
    let t = mzml(&mut *l);
    let charge = |z: u32| format!("name=\"charge state\" value=\"{z}\"");
    assert!(t.contains(&charge(2)) && t.contains(&charge(1)), "{t}");
    assert!(t.contains("Invented run") && t.contains("INSTRUMENT"));
}

#[test]
fn mgf_retention_times_keep_exponent_signs_before_range_separators() {
    for (field, minutes) in [
        ("6e-1", 0.01),
        ("6E-1", 0.01),
        ("0.6", 0.01),
        ("6e+1", 1.0),
        ("60", 1.0),
        ("0.6-1.2", 0.01),
        ("6e-1-1.2", 0.01),
        ("6E-1,2.4", 0.01),
    ] {
        let text = MGF.replacen("RTINSECONDS=90", &format!("RTINSECONDS={field}"), 1);
        let mut reader = open("list.mgf", &text).unwrap();
        assert_eq!(reader.index(0).unwrap()[0].rt, minutes, "{field}");
    }
}

#[test]
fn an_ms2_keeps_its_charge_when_there_is_one() {
    let mut l = open("run.ms2", MS2).unwrap();
    let want = [(2, 1.5, 0, Some(450.75)), (2, 1.75, 0, Some(500.5))];
    assert_eq!(lines(&mut *l), want);
    assert_eq!(points(&mut *l, 0), [(101.5, 10.5), (202.25, 20.0)]);
    let t = mzml(&mut *l);
    assert_eq!(t.matches("name=\"charge state\"").count(), 1);
    assert_eq!(field(&mut *l, 1, "charges").as_deref(), Some("2, 3"));
    let mut l = open("run.ms1", MS1).unwrap();
    assert_eq!(lines(&mut *l), [(1, 0.5, 0, None), (1, 0.6, 0, None)]);
}

#[test]
fn whitespace_inside_a_dta_does_not_turn_a_peak_into_a_header() {
    let mut original = open("one.dta", DTA).unwrap();
    let spaced = DTA.replace('\n', "\r\n \r\n");
    let mut copy = open("one.dta", &spaced).unwrap();
    assert_eq!(lines(&mut *copy), lines(&mut *original));
    assert_eq!(points(&mut *copy, 0), points(&mut *original, 0));
}

#[test]
fn fractional_dta_charge_never_supplies_a_precursor() {
    let invalid = |s: &str| s.replacen(" 2\n", " 1.5\n", 1);
    assert!(open("bad.dta", &invalid(DTA)).is_err());
    let mut clean = open("joined.txt", JOINED).unwrap();
    let mut damaged = open("joined.txt", &invalid(JOINED)).unwrap();
    let mut expected = lines(&mut *clean);
    assert!(expected[0].3.is_some());
    expected[0].3 = None;
    assert_eq!(lines(&mut *damaged), expected);
    assert_eq!(losses(&mut *damaged), (2, 1, UNREAD_LINES));
    assert_eq!(points(&mut *damaged, 0), points(&mut *clean, 0));
}

#[test]
fn a_dta_gives_the_m_z_of_its_ion() {
    let proton = 1.007_276_466_88;
    let mz = (1000.5 + proton) / 2.0;
    let mut l = open("one.dta", DTA).unwrap();
    assert_eq!(lines(&mut *l), [(2, 0.0, 0, Some(mz))]);
    assert_eq!(points(&mut *l, 0).len(), 3);
    assert!(l.losses(0).unwrap().no_times);
    let mut l = open("joined.txt", JOINED).unwrap();
    let want = [(2, 0.0, 0, Some(mz)), (2, 0.0, 0, Some(700.25))];
    assert_eq!(lines(&mut *l), want);
    let title = field(&mut *l, 1, "title");
    assert_eq!(title.as_deref(), Some("day.9.9.1.dta"));
    let mut l = open("list.pkl", PKL).unwrap();
    let want = [(2, 0.0, 0, Some(300.25)), (2, 0.0, 0, Some(410.5))];
    assert_eq!(lines(&mut *l), want);
}

#[test]
fn two_columns_are_one_spectrum_with_no_time() {
    let mut l = open("columns.xy", COLUMNS).unwrap();
    assert_eq!(lines(&mut *l), [(1, 0.0, 0, None)]);
    let p = points(&mut *l, 0);
    assert_eq!((p.len(), p[2], p[5]), (6, (500.3, 100.0), (612.75, 12.5)));
    let t = mzml(&mut *l);
    assert!(!t.contains("scan start time"));
    assert!(t.contains("Invented Spec #1"));
}

#[test]
fn a_cut_or_damaged_text_gives_what_it_holds() {
    let cut = &MGF[..MGF.find("88.25").unwrap()];
    let mut l = open("cut.mgf", cut).unwrap();
    assert_eq!(losses(&mut *l), (2, 1, TRUNCATED));
    assert_eq!(points(&mut *l, 1), [(99.5, 3.0)]);
    let mixed = cut.replace("INSTRUMENT=Imagined", "INSTRUMENT=Imagined\nNaN 20");
    let mut mixed = open("cut.mgf", &mixed).unwrap();
    assert_eq!(losses(&mut *mixed), (2, 1, TRUNCATED));
    let bad = MGF.replace("101.5 10", "101.5 ?");
    let mut l = open("bad.mgf", &bad).unwrap();
    assert_eq!(
        (losses(&mut *l), points(&mut *l, 0).len()),
        ((3, 2, UNREAD_LINES), 2)
    );
}

#[test]
fn only_a_file_that_stops_is_called_truncated() {
    for (name, t) in [("one.dta", DTA), ("list.pkl", PKL), ("run.ms2", MS2)] {
        let mut l = open(name, &format!("{}\n101", t.trim_end())).unwrap();
        assert_eq!(losses(&mut *l).2, TRUNCATED, "{name}");
        let mut l = open(name, &format!("{}\n101\n", t.trim_end())).unwrap();
        assert_eq!(losses(&mut *l).2, UNREAD_LINES, "{name}");
    }
}

#[test]
fn nonfinite_first_fields_mark_only_the_damaged_spectrum_partial() {
    for (name, source, marker, extra) in [
        ("list.mgf", MGF, "SCANS=12", "Inf = kept"),
        ("run.ms2", MS2, "I\tActivationType\tCID", "I\tInf\tkept"),
    ] {
        let text = source.replacen(marker, &format!("{marker}\n{extra}"), 1);
        let mut clean = open(name, &text).unwrap();
        assert_eq!(field(&mut *clean, 0, "Inf").as_deref(), Some("kept"));
        let metadata = lines(&mut *clean);
        let valid = points(&mut *clean, 0);
        let count = metadata.len();
        assert_eq!(losses(&mut *clean), (count, count, ""));
        for row in [
            "NaN 20",
            "Inf 20",
            "iNfInItY\t20",
            "nan;20",
            "INF,20",
            "NaN 20\nInf 20",
            "1e999 20",
        ] {
            let damaged = text.replacen(marker, &format!("{marker}\n{row}"), 1);
            let mut reader = open(name, &damaged).unwrap();
            assert_eq!(
                losses(&mut *reader),
                (count, count - 1, INVALID_PEAK),
                "{name} {row}"
            );
            let loss = reader.losses(0).unwrap();
            assert_eq!(
                mzlab_core::readers::cause_key(loss.cause),
                Some(INVALID_PEAK)
            );
            let report = loss.report(std::path::Path::new(name)).unwrap();
            assert!(
                report.contains("discarded invalid peak rows in 1 of"),
                "{report}"
            );
            assert!(!report.contains("file ends"), "{report}");
            assert_eq!(lines(&mut *reader), metadata);
            assert_eq!(field(&mut *reader, 0, "Inf").as_deref(), Some("kept"));
            assert_eq!(points(&mut *reader, 0), valid);
        }
    }
}

#[test]
fn an_mgf_keeps_an_empty_list_and_the_masses_of_the_ms1_before_its_blocks() {
    let t = format!("COM=x\n900.5 10\n950.25 20\nBEGIN IONS\nPEPMASS=5\nEND IONS\n{MGF}");
    let mut l = open("spot.txt", &t).unwrap();
    assert_eq!(losses(&mut *l), (5, 5, ""));
    let levels: Vec<u8> = lines(&mut *l).iter().map(|s| s.0).collect();
    assert_eq!(levels, [1, 2, 2, 2, 1]);
    assert_eq!(points(&mut *l, 0), [(900.5, 10.0), (950.25, 20.0)]);
    assert!(points(&mut *l, 1).is_empty());
    assert_eq!(points(&mut *l, 2).len(), 3);
    let none = open("none.mgf", "BEGIN IONS\nPEPMASS=5\nEND IONS\n");
    assert!(none.err().unwrap().contains("err.file.exchangeDamaged"));
}

#[test]
fn a_text_that_is_something_else_is_refused_by_name() {
    let trace: String = (0..60).map(|i| format!("{i} {}\n", i % 9)).collect();
    for (name, t) in [
        ("trace.txt", trace.as_str()),
        ("readme.txt", "Some notes.\nNothing else.\n"),
        ("list.mgf", "no spectrum here\n"),
        ("table.txt", "a b c\n1 2 3\n4 5 6\n"),
    ] {
        let e = open(name, t).err().unwrap();
        assert!(
            e.contains("err.file.textNotSpectrum") && e.contains(name),
            "{e}"
        );
    }
    assert!(open("void.mgf", "")
        .err()
        .unwrap()
        .contains("err.file.empty"));
}

#[test]
fn every_file_reads_the_same_after_its_line_ends_change() {
    for (name, b) in files() {
        let t = String::from_utf8(b).unwrap().replace("\r\n", "\n");
        let read = |t: &str| {
            let mut l = open(name, t).unwrap();
            let n = l.index(0).unwrap().len();
            let all: Vec<_> = (0..n).map(|k| points(&mut *l, k)).collect();
            (lines(&mut *l), all)
        };
        let unix = read(&t);
        for end in ["\r\n", "\r"] {
            assert_eq!(read(&t.replace('\n', end)), unix, "{name}");
        }
        assert_eq!(read(&format!("\u{feff}{t}")), unix, "{name}");
    }
}

#[test]
fn malformed_pkl_charge_cannot_merge_two_spectra() {
    let mut clean = open("control.pkl", PKL).unwrap();
    let first = points(&mut *clean, 0);
    let second = points(&mut *clean, 1);
    assert_eq!(losses(&mut *clean), (2, 2, ""));
    for charge in ["NaN", "bad", "Inf"] {
        let (head, tail) = PKL.split_once(" 3\n").unwrap();
        let input = format!("{head} {charge}\n{tail}");
        let mut reader = open("damaged.pkl", &input).unwrap();
        assert_eq!(points(&mut *reader, 0), first);
        assert_eq!(points(&mut *reader, 1), second);
        assert_eq!(losses(&mut *reader), (2, 1, UNREAD_LINES));
        let loss = reader.losses(0).unwrap();
        assert_eq!(
            mzlab_core::readers::cause_key(loss.cause),
            Some(UNREAD_LINES)
        );
        let report = loss.report(std::path::Path::new("damaged.pkl")).unwrap();
        assert!(report.contains("in 1 of 2 spectra"), "{report}");
        assert!(!report.contains("file ends"), "{report}");
    }
}

#[test]
fn an_mgf_saved_as_utf16_reads_like_the_utf8_one() {
    let mut plain = open("list.mgf", MGF).unwrap();
    for big in [false, true] {
        let mut bytes = Vec::new();
        for u in std::iter::once(0xFEFF_u16).chain(MGF.encode_utf16()) {
            bytes.extend(if big {
                u.to_be_bytes()
            } else {
                u.to_le_bytes()
            });
        }
        let fs = FileSet {
            members: vec![Member {
                name: "list.mgf".into(),
                dim: bytes.len() as u64,
                data: Box::new(bytes),
                sha1: None,
            }],
        };
        let mut wide = mzlab_lettori::open(fs, &Limits::sito()).unwrap();
        assert_eq!(lines(&mut *wide), lines(&mut *plain), "{big}");
        for k in 0..3 {
            assert_eq!(points(&mut *wide, k), points(&mut *plain, k), "{big} {k}");
        }
    }
}
