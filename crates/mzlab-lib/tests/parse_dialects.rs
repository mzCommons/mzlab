//! Ways of writing a library that other programs use: annotations in quotes, several pairs on a line, keys with signs, a zero PEPMASS, peaks as text or as two lists.
use mzlab_lib::parse::{parse_all, Format};
use mzlab_lib::spec::Spectrum;

fn one(f: Format, text: &str) -> Spectrum {
    let (mut out, st) = parse_all(f, text.as_bytes());
    assert_eq!((out.len(), st.dropped), (1, 0), "{text}");
    out.remove(0)
}

fn msp(peaks: &str) -> Spectrum {
    one(
        Format::Msp,
        &format!("Name: Invented\nPrecursorMZ: 400.5\nIon_mode: P\n{peaks}\n"),
    )
}

#[test]
fn the_text_of_a_peak_comment_is_not_a_peak() {
    let s = msp("Num Peaks: 2\n150.1 999 \"head; m/z 86.2 20\"\n250.2 100 \"tail\"");
    assert_eq!(s.mz, [150.1, 250.2]);
    // several peaks on a line still part at «;»
    let s = msp("Num Peaks: 3\n150.1 999; 200.3 50;\n250.2 100");
    assert_eq!(s.mz, [150.1, 200.3, 250.2]);
}

#[test]
fn every_pair_of_a_line_is_a_peak() {
    let s = msp("Num Peaks: 5\n70:12 71:5 72:120\n73:1000 74:80");
    assert_eq!(s.mz, [70.0, 71.0, 72.0, 73.0, 74.0]);
    let mut s = msp("Num Peaks: 6\n41 120  42 30  43 999\n55 100  56 20  57 300");
    s.mz.sort_by(f64::total_cmp);
    assert_eq!(s.mz, [41.0, 42.0, 43.0, 55.0, 56.0, 57.0]);
}

#[test]
fn further_columns_of_numbers_are_not_peaks() {
    // the stated count is that of the first pairs: the other numbers are columns of the source
    let s = msp("Num Peaks: 2\n150.1 999 1 0.5\n250.2 100 1 0.7");
    assert_eq!(s.mz, [150.1, 250.2]);
}

#[test]
fn a_key_with_signs_is_a_field_and_not_a_peak() {
    let s = one(
        Format::Msp,
        "Name: Invented\nCollision energy (eV): 20 35\nPrecursor m/z: 400.5\nIon mode: Negative\nAdduct: [M-H]-\nNum Peaks: 2\n150.1 10\n250.2 20\n",
    );
    assert_eq!((s.prec, s.pol), (400.5, -1));
    assert_eq!(s.meta.adduct, "[M-H]-");
    assert_eq!(s.mz, [150.1, 250.2]);
    let s = one(
        Format::Mgf,
        "BEGIN IONS\nPEPMASS=400.5\nCOLLISION.ENERGY=20 35\nIONMODE=Negative\n150.1 10\nEND IONS\n",
    );
    assert_eq!((s.prec, s.pol), (400.5, -1));
    assert_eq!(s.mz, [150.1]);
}

#[test]
fn a_zero_pepmass_gives_way_to_the_precursor_field() {
    for keys in [
        "PEPMASS=0.0\nPRECURSOR_MZ=400.5",
        "PRECURSOR_MZ=400.5\nPEPMASS=0.0",
    ] {
        let s = one(
            Format::Mgf,
            &format!("BEGIN IONS\n{keys}\nCHARGE=1+\n150.1 10\nEND IONS\n"),
        );
        assert_eq!(s.prec, 400.5, "{keys}");
    }
}

#[test]
fn json_peaks_come_as_text_or_as_two_lists() {
    for peaks in [
        r#""peaks": "150.1 10;250.2 20""#,
        r#""peaks": "150.1 10\n250.2 20""#,
        r#""peaks": "150.1:10 250.2:20""#,
        r#""peaks": {"mz": [150.1, 250.2], "intensities": [10, 20]}"#,
        r#""mz": [150.1, 250.2], "intensities": [10, 20]"#,
    ] {
        let t =
            format!(r#"[{{"name": "Invented", "precursor_mz": 400.5, "polarity": -1, {peaks}}}]"#);
        let s = one(Format::Json, &t);
        assert_eq!((s.mz.as_slice(), s.pol), (&[150.1, 250.2][..], -1), "{t}");
        assert_eq!(s.it, [10.0, 20.0], "{t}");
    }
}

#[test]
fn thousands_and_ambiguous_commas_never_shift_by_1000x() {
    for (fmt, text, want) in [
        (
            Format::Msp,
            "Name: A\nPrecursorMZ: 1,234.5\nIon_mode: P\nNum Peaks: 1\n100.5 50\n",
            1234.5,
        ),
        (
            Format::Mgf,
            "BEGIN IONS\nPEPMASS=1,234.5 99\nIONMODE=Positive\n100.5 50\nEND IONS\n",
            1234.5,
        ),
        (
            Format::Msp,
            "Name: A\nPrecursorMZ: 1.234,5\nIon_mode: P\nNum Peaks: 1\n100.5 50\n",
            1234.5,
        ),
        (
            Format::Msp,
            "Name: A\nPrecursorMZ: 1,234,567\nIon_mode: P\nNum Peaks: 1\n100.5 50\n",
            1234567.0,
        ),
        (
            Format::Msp,
            "Name: A\nPrecursorMZ: 250,1\nIon_mode: P\nNum Peaks: 1\n100,5 10,2\n",
            250.1,
        ),
        (
            Format::Mgf,
            "BEGIN IONS\nPEPMASS=250,1 50\nIONMODE=Positive\n100,5 10,2\nEND IONS\n",
            250.1,
        ),
        (
            Format::Msp,
            "Name: A\nPrecursorMZ: 0,123\nIon_mode: P\nNum Peaks: 1\n100.5 50\n",
            0.123,
        ),
    ] {
        let s = one(fmt, text);
        assert!(
            (s.prec - want).abs() < 1e-9,
            "{text}: got {}, want {want}",
            s.prec
        );
    }
    for (fmt, text) in [
        (
            Format::Msp,
            "Name: A\nPrecursorMZ: 1,234\nIon_mode: P\nNum Peaks: 1\n100.5 50\n",
        ),
        (
            Format::Mgf,
            "BEGIN IONS\nPEPMASS=1,234\nIONMODE=Positive\n100.5 50\nEND IONS\n",
        ),
    ] {
        let (out, st) = parse_all(fmt, text.as_bytes());
        assert!(out.is_empty() && st.no_prec == 1, "{text}: {out:?} {st:?}");
    }
    let s = one(
        Format::Msp,
        "Name: A\nPrecursorMZ: 200.5\nIon_mode: P\nNum Peaks: 3\n100.5 1,234.5\n120.0 1,234\n150.2 50\n",
    );
    assert_eq!(s.mz, [100.5, 150.2]);
    assert_eq!(s.it, [1234.5, 50.0]);
}
