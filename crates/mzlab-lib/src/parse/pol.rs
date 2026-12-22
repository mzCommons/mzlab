//! The polarity of a library record: its ion mode field, else the sign of its adduct, else that of its charge.

/// 1, -1, or 0 when the record does not say. A mode that names no polarity («N/A», «NA», «null», «none», «nanoESI») is no mode: the adduct decides.
pub(super) fn pol_from(mode: &str, adduct: &str, charge: &str) -> i8 {
    let m = mode.trim().to_ascii_lowercase();
    let named = |c: char| match c {
        '+' => 1,
        '-' => -1,
        _ => 0,
    };
    if m.starts_with('p') {
        return 1;
    }
    // a polarity as a number: 1, +1, -1
    match m.parse::<f64>() {
        Ok(n) if n > 0.0 => return 1,
        Ok(n) if n < 0.0 => return -1,
        _ => {}
    }
    let absent = ["n/a", "n.a", "na", "nu", "no"];
    if m.starts_with('n') && !absent.iter().any(|a| m.starts_with(a)) {
        return -1;
    }
    let sign = named(m.chars().next_back().unwrap_or(' '));
    if sign != 0 {
        return sign;
    }
    // «[M+H]+», «[M+2H]2+», «[M+2H]++», and a radical ion with its mark, «[M]+*», «[M]+.»
    let a = adduct.trim_end().trim_end_matches(['*', '.', '\u{2022}']);
    let sign = named(a.chars().next_back().unwrap_or(' '));
    let body = a.trim_end_matches(['+', '-']);
    let body = body.trim_end_matches(|c: char| c.is_ascii_digit());
    if sign != 0 && body.ends_with(']') {
        return sign;
    }
    charge.chars().map(named).find(|s| *s != 0).unwrap_or(0)
}

/// One signed charge only. Multiple candidates in a CHARGE list do not identify a unique ion.
pub(super) fn charge(field: &str, adduct: &str, pol: i8) -> i8 {
    let raw = field.trim();
    if raw.is_empty() {
        return crate::spec::adduct_charge(adduct).unwrap_or(0);
    }
    let (digits, sign) = if let Some(n) = raw.strip_suffix('+').or_else(|| raw.strip_prefix('+')) {
        (n, 1)
    } else if let Some(n) = raw.strip_suffix('-').or_else(|| raw.strip_prefix('-')) {
        (n, -1)
    } else {
        (raw, pol)
    };
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return 0;
    }
    digits.parse::<i8>().unwrap_or(0) * sign
}

#[cfg(test)]
mod tests {
    use super::pol_from;

    #[test]
    fn a_mode_that_names_no_polarity_leaves_it_to_the_adduct() {
        for m in [
            "N/A", "n/a", "NA", "NaN", "null", "None", "not set", "NanoESI", "",
        ] {
            assert_eq!(pol_from(m, "[M+H]+", ""), 1, "{m}");
            assert_eq!(pol_from(m, "[M-H]-", ""), -1, "{m}");
            assert_eq!(pol_from(m, "", "2-"), -1, "{m}");
            assert_eq!(pol_from(m, "", ""), 0, "{m}");
        }
        for m in ["Negative", "neg", "N", "n", "-", "ESI-"] {
            assert_eq!(pol_from(m, "[M+H]+", ""), -1, "{m}");
        }
        for m in ["Positive", "POS", "p", "+", "ESI+"] {
            assert_eq!(pol_from(m, "[M-H]-", ""), 1, "{m}");
        }
    }

    #[test]
    fn a_mode_written_as_a_number_names_the_polarity() {
        assert_eq!(pol_from("-1", "", ""), -1);
        assert_eq!(pol_from("1", "", ""), 1);
        assert_eq!(pol_from("+1", "", ""), 1);
        assert_eq!(pol_from("0", "[M-H]-", ""), -1);
    }

    #[test]
    fn the_sign_of_the_adduct_is_read_with_its_charge_and_radical_mark() {
        for a in ["[M]+*", "[M]+.", "[M]+", "[M+2H]2+", "[M+2H]++", "[M+H]1+"] {
            assert_eq!(pol_from("", a, ""), 1, "{a}");
        }
        for a in ["[M-2H]--", "[M-2H]2-", "[M]-.", "[M+Cl]-"] {
            assert_eq!(pol_from("", a, ""), -1, "{a}");
        }
        for a in ["M+H", "[M+H]", "+", ""] {
            assert_eq!(pol_from("", a, ""), 0, "{a}");
        }
    }
}
