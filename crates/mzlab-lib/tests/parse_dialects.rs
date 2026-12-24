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
            "Name: A\nPrecursorMZ: 1.234,5\nIon_mode: P\nNum Peaks: 1\n100,5 50\n",
            1234.5,
        ),
        (
            Format::Msp,
            "Name: A\nPrecursorMZ: 1.234,5\nIon_mode: P\nNum Peaks: 1\n100.5 50\n",
            1.234,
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
}

#[test]
fn comma_evidence_from_later_records_resolves_ambiguous_tokens() {
    // File has unambiguous thousands comma: ambiguous 1,234 reads as 1234.0 (even when evidence is in a later record).
    let (out, st) = parse_all(
        Format::Msp,
        b"Name: First\nPrecursorMZ: 1,234\nIon_mode: P\nNum Peaks: 1\n100.5 50\n\nName: Second\nPrecursorMZ: 1,234.5\nIon_mode: P\nNum Peaks: 1\n100.5 1,234\n",
    );
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].prec, 1234.0);
    assert_eq!(out[1].prec, 1234.5);
    assert_eq!(out[1].it, [1234.0]);
    assert_eq!((st.comma_ambig, st.comma_mixed), (0, false));

    // File has unambiguous decimal comma: 250,123 reads as 250.123 with no warning.
    for (fmt, text) in [
        (
            Format::Msp,
            "Name: A\nPrecursorMZ: 250,123\nIon_mode: P\nNum Peaks: 2\n100,025 2000\n150,5 1000\n",
        ),
        (
            Format::Msp,
            "Name: B\nPrecursorMZ: 250,123\nIon_mode: P\nNum Peaks: 2\n0,123 2000\n150,500 1000\n",
        ),
    ] {
        let (out, st) = parse_all(fmt, text.as_bytes());
        assert_eq!(out.len(), 1, "{text}");
        assert!(
            (out[0].prec - 250.123).abs() < 1e-9,
            "{text}: {}",
            out[0].prec
        );
        assert_eq!(
            (st.comma_ambig, st.comma_mixed),
            (0, false),
            "{text}: {st:?}"
        );
    }
}

#[test]
fn main_peak_and_header_forms_stay_intact_in_msp_and_mgf() {
    type PeakCase<'a> = (&'a str, &'a str, f64, &'a [(f64, f64)]);
    let cases: &[PeakCase<'_>] = &[
        ("200.5", "100.5, 20\n", 200.5, &[(100.5, 20.0)]),
        ("200.5", "100.5, 50,\n", 200.5, &[(100.5, 50.0)]),
        ("200.5", "[100.5, 50]\n", 200.5, &[(100.5, 50.0)]),
        ("200.5", "100,025 50%\n", 200.5, &[(100.025, 50.0)]),
        ("200.5", "100.5 <50,2>\n", 200.5, &[(100.5, 50.0)]),
        (
            "200.5",
            "(100,5 10)(200,5 20)\n",
            200.5,
            &[(100.5, 10.0), (200.5, 20.0)],
        ),
        ("200.5", "100.5,50 200.5,60\n", 200.5, &[(100.5, 50.0)]),
        (
            "200.5",
            "100.123,1000 200.123,2000\n",
            200.5,
            &[(100.123, 1000.0)],
        ),
        ("250.123, 99", "100.5 50\n", 250.123, &[(100.5, 50.0)]),
    ];
    for &(prec_raw, peaks, want_prec, want_peaks) in cases {
        let msp = format!("Name: A\nPrecursorMZ: {prec_raw}\nIon_mode: P\nNum Peaks: 1\n{peaks}");
        let mgf =
            format!("BEGIN IONS\nTITLE=A\nPEPMASS={prec_raw}\nIONMODE=Positive\n{peaks}END IONS\n");
        for (fmt, text) in [(Format::Msp, msp), (Format::Mgf, mgf)] {
            let s = one(fmt, &text);
            assert!((s.prec - want_prec).abs() < 1e-9, "{text}: got {}", s.prec);
            let got: Vec<(f64, f64)> = s.mz.iter().copied().zip(s.it.iter().copied()).collect();
            assert_eq!(got.len(), want_peaks.len(), "{text}: got {got:?}");
            for ((gm, gi), &(wm, wi)) in got.iter().zip(want_peaks) {
                assert!(
                    (gm - wm).abs() < 1e-9 && (gi - wi).abs() < 1e-9,
                    "{text}: {got:?}"
                );
            }
        }
    }

    // Streaming pre-scan (`scan_chunk` + `finish_scan`) matches `parse_all` even when later records carry evidence.
    let later = b"Name: First\nPrecursorMZ: 1,234\nIon_mode: P\nNum Peaks: 1\n100.5 50\n\nName: Second\nPrecursorMZ: 1,234.5\nIon_mode: P\nNum Peaks: 1\n100,25 1,234\n";
    let (want, want_st) = parse_all(Format::Msp, later);
    let mut got = Vec::new();
    let mut p = mzlab_lib::parse::Parser::new(Format::Msp, |s| got.push(s));
    for c in later.chunks(7) {
        p.scan_chunk(c);
    }
    p.finish_scan();
    for c in later.chunks(7) {
        p.push(c);
    }
    p.end();
    let got_st = p.stats;
    assert_eq!(got.len(), want.len());
    assert_eq!(got[0].prec, want[0].prec);
    assert_eq!(got[1].prec, want[1].prec);
    assert_eq!(got[1].mz, want[1].mz);
    assert_eq!(got[1].it, want[1].it);
    assert_eq!(got_st, want_st);
    assert!(got_st.comma_mixed);
}

#[test]
fn three_decimal_commas_mixed_files_and_separators_follow_file_context() {
    // Whole MSP and MGF files where every number has a comma and three decimals: same decimal reading as main, counted and warned.
    let msp3 = "Name: One\nPrecursorMZ: 250,123\nIon_mode: P\nNum Peaks: 2\n100,025 2000\n150,500 1000\n\nName: Two\nPrecursorMZ: 310,456\nIon_mode: N\nNum Peaks: 1\n120,001 500\n";
    let (out, st) = parse_all(Format::Msp, msp3.as_bytes());
    assert_eq!(out.len(), 2);
    assert!((out[0].prec - 250.123).abs() < 1e-9);
    assert_eq!(out[0].mz, [100.025, 150.5]);
    assert!((out[1].prec - 310.456).abs() < 1e-9);
    assert_eq!(out[1].mz, [120.001]);
    assert!(st.comma_ambig > 0 && !st.comma_mixed, "{st:?}");
    let ws = mzlab_lib::parse::parse_warnings(Format::Msp, msp3.as_bytes());
    assert!(ws.iter().any(|w| w.contains("250,123")), "{ws:?}");

    let mgf3 = "BEGIN IONS\nTITLE=One\nPEPMASS=250,123 5000\nIONMODE=Positive\n100,025 2000\n150,500 1000\nEND IONS\nBEGIN IONS\nTITLE=Two\nPEPMASS=310,456\nIONMODE=Negative\n120,001 500\nEND IONS\n";
    let (out, st) = parse_all(Format::Mgf, mgf3.as_bytes());
    assert_eq!(out.len(), 2);
    assert!((out[0].prec - 250.123).abs() < 1e-9);
    assert_eq!(out[0].mz, [100.025, 150.5]);
    assert!((out[1].prec - 310.456).abs() < 1e-9);
    assert_eq!(out[1].mz, [120.001]);
    assert!(st.comma_ambig > 0 && !st.comma_mixed, "{st:?}");
    let ws = mzlab_lib::parse::parse_warnings(Format::Mgf, mgf3.as_bytes());
    assert!(ws.iter().any(|w| w.contains("250,123")), "{ws:?}");

    // Mixed file: clear values read by their own form, comma_mixed flagged.
    let mixed =
        "Name: M\nPrecursorMZ: 1,234.5\nIon_mode: P\nNum Peaks: 2\n100,25 50\n120.0 1,234\n";
    let (out, st) = parse_all(Format::Msp, mixed.as_bytes());
    assert_eq!(out[0].prec, 1234.5);
    assert_eq!(out[0].mz, [100.25, 120.0]);
    assert_eq!(out[0].it, [50.0, 1.234]);
    assert!(st.comma_mixed, "{st:?}");

    // Signs, exponents, and comma-as-peak-separator (`100.5,20`) keep main's reading; compound name commas do not poison evidence.
    let sep = "Name: 1,2,3-triazole 1,234.5\nPrecursorMZ: +250,123\nIon_mode: P\nNum Peaks: 3\n100.5,20\n120,0 1,5e-3\n130,0 1,234e2\n";
    let (out, st) = parse_all(Format::Msp, sep.as_bytes());
    assert_eq!(out[0].prec, 250.123);
    assert_eq!(out[0].mz, [100.5, 120.0, 130.0]);
    assert_eq!(out[0].it, [20.0, 0.0015, 123.4]);
    assert!(!st.comma_mixed, "{st:?}");
}

#[test]
fn charge_conflict_count_mismatch_half_peak_and_unclosed_mgf_are_counted_and_kept() {
    // Contradictory polarity and charge sign (MSP and MGF).
    let (_, st_msp) = parse_all(
        Format::Msp,
        b"Name: A\nPrecursorMZ: 200.5\nIon_mode: Positive\nCharge: 2-\nNum Peaks: 1\n100.0 50\n",
    );
    assert_eq!(st_msp.charge_conflict, 1);
    let (_, st_mgf) = parse_all(
        Format::Mgf,
        b"BEGIN IONS\nTITLE=A\nPEPMASS=200.5\nIONMODE=Positive\nCHARGE=2-\n100.0 50\nEND IONS\n",
    );
    assert_eq!(st_mgf.charge_conflict, 1);

    // Wrong Num Peaks (MSP) and PK$NUM_PEAK (MassBank), plus mid-peak cut: peaks stay usable and anomalies are counted.
    let (out, st) = parse_all(
        Format::Msp,
        b"Name: A\nPrecursorMZ: 200.5\nIon_mode: P\nNum Peaks: 10\n100.0 50\n120.0 30\n150.2\n",
    );
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].mz, [100.0, 120.0]);
    assert_eq!((st.count_mismatch, st.half_peak), (1, 1));

    let mb = b"ACCESSION: MB01\nCH$NAME: A\nMS$FOCUSED_ION: PRECURSOR_M/Z 200.5\nAC$MASS_SPECTROMETRY: ION_MODE POSITIVE\nPK$NUM_PEAK: 10\nPK$PEAK: m/z int. rel.int.\n  100.0 50 999\n  120.0 30 600\n//\n";
    let (out, st) = parse_all(Format::MassBank, mb);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].mz, [100.0, 120.0]);
    assert_eq!(st.count_mismatch, 1);

    // Unclosed last MGF record: counted as broken, readable peaks kept.
    let (out, st) = parse_all(
        Format::Mgf,
        b"BEGIN IONS\nTITLE=Cut\nPEPMASS=200.5\nIONMODE=Positive\n100.0 50\n120.0 30\n",
    );
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].mz, [100.0, 120.0]);
    assert_eq!(st.broken, 1);
}
