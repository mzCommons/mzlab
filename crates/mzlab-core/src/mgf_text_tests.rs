//! The rules every MGF reader shares. Invented numbers only.

use super::*;

#[test]
fn the_numbers_of_a_peak_in_every_way_they_are_parted() {
    for t in [
        "150.25 30",
        "150.25\t30",
        " 150.25,30",
        "150.25, 30",
        "150.25;30",
        "150,25\t30",
        "150,25;30,0",
        "150.25 30 2+",
        "1.5025e2 30",
    ] {
        assert_eq!(peak(t.as_bytes()), Some((150.25, 30.0)), "{t}");
    }
    for t in ["", "150.25", "a 30", "150.25 b", "nan 30", "0 30", "-1 30"] {
        assert_eq!(peak(t.as_bytes()), None, "{t}");
    }
}

#[test]
fn a_charge_has_one_number_and_a_sign() {
    assert_eq!(charge("2+"), (Some(2), 1));
    assert_eq!(charge("+2"), (Some(2), 1));
    assert_eq!(charge("1-"), (Some(1), -1));
    assert_eq!(charge("3"), (Some(3), 0));
    assert_eq!(charge("2+ and 3+"), (None, 1));
    assert_eq!(charge("0"), (None, 0));
    assert_eq!(charge("2.0+"), (Some(2), 1));
    assert_eq!(charge("2.5+"), (None, 1));
}

fn all(data: &[u8]) -> (Vec<Block>, usize) {
    let mut out = Vec::new();
    let partial = read(data, |b| out.push(b));
    (out, partial)
}

fn header(lines: &[&str]) -> Header {
    let mut h = Header::default();
    for l in lines {
        let (name, value) = field_of(l.as_bytes());
        h.take(&name, &value);
    }
    h
}

#[test]
fn the_ion_mode_wins_then_the_charge_then_the_adduct() {
    let of = |l: &[&str]| header(l).polarity();
    assert_eq!(of(&["CHARGE=1+", "IONMODE=Negative", "ION=[M+H]+"]), -1);
    assert_eq!(of(&["CHARGE=1-", "IONMODE=N/A", "ION=[M+H]+"]), -1);
    assert_eq!(of(&["CHARGE=1", "ION=[M+H]+"]), 1);
    assert_eq!(of(&["POLARITY=1"]), 1);
    assert_eq!(of(&["CHARGE=1"]), 0);
}

#[test]
fn a_level_may_have_a_decimal() {
    for (v, want) in [
        ("1.0", Some(1)),
        ("MS2", Some(2)),
        ("2.5", None),
        ("", None),
    ] {
        assert_eq!(header(&[&format!("MSLEVEL={v}")]).level, want, "{v}");
    }
}

#[test]
fn blocks_that_are_not_whole_are_kept_and_counted() {
    let whole = "BEGIN IONS\nPEPMASS=250.5\n101.25 10\n150.5 20\nEND IONS\n";
    let (b, n) = all(whole.as_bytes());
    assert_eq!((b.len(), n, b[0].partial), (1, 0, false));
    // the last number may be cut: its line is not read
    let (b, n) = all(format!("{whole}BEGIN IONS\nPEPMASS=260.5\n101.25 10\n150.5 2").as_bytes());
    assert_eq!((b.len(), n, &b[1].mz[..]), (2, 1, &[101.25][..]));
    assert_eq!(b[1].header.precursor(), Some(260.5));
    // the next block begins before the end of this one
    let (b, n) = all(format!("BEGIN IONS\nPEPMASS=260.5\n101.25 10\n{whole}").as_bytes());
    assert_eq!(
        (b.len(), n, b[0].partial, b[1].partial),
        (2, 1, true, false)
    );
    // zero bytes, then the rest of a block that cannot be trusted
    let (b, n) =
        all(format!("BEGIN IONS\n101.25 10\n\0\0\n150.5 20\nEND IONS\n{whole}").as_bytes());
    assert_eq!((b.len(), n, b[0].mz.len(), b[1].mz.len()), (2, 1, 1, 2));
    // a line that is no peak
    let (b, n) = all(whole.replace("150.5 20", "150.5 x").as_bytes());
    assert_eq!((b[0].mz.len(), n), (1, 1));
    assert_eq!(all(b""), (vec![], 0));
}

#[test]
fn a_field_written_twice_keeps_the_last_and_an_empty_one_says_nothing() {
    let (b, _) =
        all(b"begin ions\rfeature_id=3\rFEATURE_ID=4\rSCANS=\r# note\r101.25 10\rend ions\r");
    assert_eq!(
        (b[0].get("FEATURE_ID"), b[0].get("SCANS")),
        (Some("4"), None)
    );
    assert_eq!(b[0].it, [10.0]);
}
