//! MGF as other programs write it, and damaged files (docs/agenti/peak-text.md). Invented numbers only.
#![cfg(feature = "peaktext")]

use mzlab_core::readers::{FileSet, Limits, Member, Reader, TRUNCATED, UNREAD_LINES};

const PEAKS: &str = "101.25 10\n150.5 20\n";

fn open(text: &[u8]) -> Box<dyn Reader> {
    let fs = FileSet {
        members: vec![Member {
            name: "a.mgf".into(),
            dim: text.len() as u64,
            data: Box::new(text.to_vec()),
            sha1: None,
        }],
    };
    mzlab_lettori::open(fs, &Limits::sito()).unwrap()
}

fn block(head: &str) -> String {
    format!("BEGIN IONS\n{head}{PEAKS}END IONS\n")
}

/// (level, minutes, polarity, precursor, number of points) of each spectrum.
fn read(text: &[u8]) -> Vec<(u8, f64, i8, Option<f64>, usize)> {
    let mut l = open(text);
    let index = l.index(0).unwrap().to_vec();
    let of = |k: usize| {
        let e = &index[k];
        let n = l.scan(0, k).unwrap().mz.len();
        (e.livello, e.rt, e.polarita, e.precursore, n)
    };
    (0..index.len()).map(of).collect()
}

fn losses(text: &[u8]) -> (usize, usize, &'static str) {
    let l = open(text).losses(0).unwrap();
    (l.declared, l.read, l.cause)
}

#[test]
fn the_keys_of_other_programs_are_read() {
    let one = |head: &str| read(block(head).as_bytes())[0];
    let cleaned = one("PRECURSOR_MZ=250.5\nMS_LEVEL=2\nION_MODE=negative\n");
    assert_eq!(cleaned, (2, 0.0, -1, Some(250.5), 2));
    let dial = one("PEPMASS=250.5\nRTINMINUTES=1.5\nION=[M+H]+\n");
    assert_eq!(dial, (2, 1.5, 1, Some(250.5), 2));
    assert_eq!(one("PEPMASS=250.5\nADDUCT=[M-2H]2-\n").2, -1);
    assert_eq!(one("PEPMASS=250.5\nIONMODE=Positive\nADDUCT=[M-H]-\n").2, 1);
    for level in ["1", "MS1"] {
        assert_eq!(one(&format!("MSLEVEL={level}\n")).0, 1, "{level}");
    }
    assert_eq!(one("MSLEVEL=MSMS\n").0, 2);
    // the key of the Mascot guide wins whatever the order
    let both = one("PRECURSOR_MZ=1\nPEPMASS=250.5\nRTINMINUTES=9\nRTINSECONDS=60\n");
    assert_eq!((both.1, both.3), (1.0, Some(250.5)));
}

#[test]
fn a_decimal_comma_and_a_second_pepmass() {
    for (head, want) in [
        ("PEPMASS=300,5\n", 300.5),
        ("PEPMASS=300,5 1000\n", 300.5),
        ("PEPMASS=300.5,1000\n", 300.5),
        ("PEPMASS=300.5 10\nPEPMASS=305.5 90\n", 300.5),
    ] {
        assert_eq!(read(block(head).as_bytes())[0].3, Some(want), "{head}");
    }
    let time = |v: &str| read(block(&format!("RTINSECONDS={v}\n")).as_bytes())[0].1;
    for v in ["90,0", "90-95", "90,0-95,5", "90.0,96.0,99.0"] {
        assert_eq!(time(v), 1.5, "{v}");
    }
}

#[test]
fn a_cut_number_is_never_written() {
    let whole = block("PEPMASS=250.5\n");
    let peak = format!("{whole}BEGIN IONS\nPEPMASS=260.5\n101.25 10\n150.5 2");
    assert_eq!(read(peak.as_bytes())[1], (2, 0.0, 0, Some(260.5), 1));
    assert_eq!(losses(peak.as_bytes()), (2, 1, TRUNCATED));
    let header = format!("{whole}BEGIN IONS\nPEPMASS=26");
    assert_eq!(read(header.as_bytes())[1], (2, 0.0, 0, None, 0));
}

#[test]
fn zero_bytes_cost_only_what_they_covered() {
    let whole = block("PEPMASS=250.5\n");
    let nul = "\0".repeat(300);
    let tail = format!("{whole}{nul}");
    assert_eq!(read(tail.as_bytes()).len(), 1);
    assert_eq!(losses(tail.as_bytes()).2, UNREAD_LINES);
    let between = format!("{whole}{nul}\n{whole}");
    assert_eq!(read(between.as_bytes()).len(), 2);
    // zeros that cover the end of a block and the start of the next one
    let joined =
        format!("BEGIN IONS\nPEPMASS=250.5\n101.25 10\n150.5 2{nul}0 4\n99.5 1\nEND IONS\n{whole}");
    let got = read(joined.as_bytes());
    assert_eq!(got.iter().map(|s| s.4).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(losses(joined.as_bytes()).2, TRUNCATED);
    // a block that lost its first line is not taken for a spectrum of MS1
    let headless = format!("{whole}PEPMASS=260.5\n101.25 10\nEND IONS\n");
    assert_eq!(read(headless.as_bytes()).len(), 1);
    assert_eq!(losses(headless.as_bytes()).2, UNREAD_LINES);
}

#[test]
fn the_traces_of_spectra_listed_by_mass_go_with_time() {
    // an MGF sorted by precursor m/z: the spectra keep that order, the TIC and BPC (also the ones written to mzML) do not
    let blocks: String = [(250.1, 300), (250.2, 60), (250.3, 180)]
        .iter()
        .map(|(mz, s)| block(&format!("PEPMASS={mz}\nRTINSECONDS={s}\n")))
        .collect();
    let minutes: Vec<f64> = read(blocks.as_bytes()).iter().map(|e| e.1).collect();
    assert_eq!(minutes, [5.0, 1.0, 3.0]);
    let mut l = open(blocks.as_bytes());
    for (id, y) in [("TIC", 30.0), ("BPC", 20.0)] {
        let c = l.chromatogram(0, id).unwrap();
        assert_eq!(c.time, [1.0, 3.0, 5.0], "{id}");
        assert_eq!(c.intensity, [y; 3], "{id}");
    }
}
