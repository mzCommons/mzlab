//! The changes of formula read character by character: signs, brackets, deuterium and the error texts.
use super::parse_delta;

fn d(t: &str) -> Vec<(String, i64)> {
    parse_delta(t).unwrap()
}

fn one(e: &str, n: i64) -> (String, i64) {
    (e.to_string(), n)
}

#[test]
fn deuterium_delta_spellings() {
    assert_eq!(d("+D"), [one("D", 1)]);
    assert_eq!(d("-D"), [one("D", -1)]);
    assert_eq!(d("+2D"), [one("D", 2)]);
    assert_eq!(d("-H+2D"), [one("D", 2), one("H", -1)]);
    let rules = crate::hypo::parse_delta("+2D").unwrap();
    assert_eq!(rules.get("D"), Some(&2));
    // the element row agrees with the generated nuclide table (2H)
    let (a, m) = mzlab_core::elements::nuclide("D", None).unwrap();
    assert_eq!(a, 2);
    assert!((mzlab_core::elements::mass_of("D").unwrap() - m).abs() < 1e-8);
}

#[test]
fn every_character_of_a_change_counts() {
    let oh = [one("H", -2), one("O", 1)];
    for minus in ['-', '\u{2212}', '\u{2013}', '\u{2010}'] {
        assert_eq!(d(&format!("+O{minus}H2")), oh);
        assert_eq!(d(&format!("{minus}H2 + O")), oh);
    }
    assert_eq!(d("+(CH2)2"), d("+C2H4"));
    assert_eq!(d("+O-O"), []);
}

#[test]
fn error_texts_match_python() {
    for (bad, text) in [
        ("+O?", "cannot read the formula 'O?'"),
        ("+C!H2", "cannot read the formula 'C!H2'"),
        ("%+N", "cannot read the formula '%'"),
        ("+Xx", "unknown element 'X' in 'XX'"),
        ("+2O", "cannot read the formula '2O'"),
        ("+(", "cannot read the formula '('"),
    ] {
        assert_eq!(parse_delta(bad).unwrap_err(), text, "{bad}");
    }
}
