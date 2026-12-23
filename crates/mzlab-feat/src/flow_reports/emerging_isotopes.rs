//! Do the isotope patterns that came with the rows of one track agree? A pattern is the list of members of one row,
//! `settings.isotopes[row_uid].peaks` as `[m/z, intensity]` pairs. Two patterns agree when they have the same number of members, the
//! spacing of the members is the same within `isotope_mz_da` and the intensity of each member, as a fraction of the first, is the same
//! within `isotope_ratio` (relative). A row without a pattern gives no verdict; a pattern alone is only "supplied".
use super::{Result, Value};

/// The result for one track: `agree`, `differ`, `single` (one pattern, nothing to compare) or `none`.
pub struct Check {
    pub verdict: &'static str,
}

fn setting(s: &Value, k: &str, default: f64) -> Result<f64> {
    match s.get(k) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .f64()
            .filter(|x| x.is_finite() && *x > 0.)
            .ok_or_else(super::bad),
    }
}

/// The members of the pattern given for a row, in m/z order, if there are at least two.
pub fn pattern(s: &Value, uid: &str) -> Option<Vec<(f64, f64)>> {
    let Value::Arr(list) = s.get("isotopes")?.get(uid)?.get("peaks")? else {
        return None;
    };
    let mut out = Vec::new();
    for p in list {
        let Value::Arr(p) = p else { return None };
        out.push((p.first()?.f64()?, p.get(1)?.f64()?));
    }
    crate::sortc::slice_by(&mut out, |a, b| a.0.total_cmp(&b.0));
    (out.len() >= 2 && out[0].1 > 0.).then_some(out)
}

fn same(a: &[(f64, f64)], b: &[(f64, f64)], da: f64, ratio: f64) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            let (dx, dy) = (x.0 - a[0].0, y.0 - b[0].0);
            let (fx, fy) = (x.1 / a[0].1, y.1 / b[0].1);
            (dx - dy).abs() <= da && (fx - fy).abs() <= ratio * fx.max(fy)
        })
}

/// `isotope_mz_da` (default 0.01) and `isotope_ratio` (default 0.25) are the settings.
pub fn check(s: &Value, uids: &[&str]) -> Result<Check> {
    let (da, ratio) = (
        setting(s, "isotope_mz_da", 0.01)?,
        setting(s, "isotope_ratio", 0.25)?,
    );
    let all: Vec<_> = uids.iter().filter_map(|u| pattern(s, u)).collect();
    let verdict = match all.len() {
        0 => "none",
        1 => "single",
        _ if all.iter().all(|p| same(&all[0], p, da, ratio)) => "agree",
        _ => "differ",
    };
    Ok(Check { verdict })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mzlab_core::json::parse;

    fn verdict(settings: &str, uids: &[&str]) -> &'static str {
        check(&parse(settings.as_bytes()).unwrap(), uids)
            .unwrap()
            .verdict
    }
    const A: &str = r#"[[300.0,100],[301.003,33],[302.006,5]]"#;

    #[test]
    fn same_pattern_agrees_and_another_ratio_differs() {
        let both = format!(
            r#"{{"isotopes":{{"a":{{"peaks":{A}}},"b":{{"peaks":[[300.5,200],[301.503,66],[302.506,10]]}}}}}}"#
        );
        assert_eq!(verdict(&both, &["a", "b"]), "agree");
        let other = format!(
            r#"{{"isotopes":{{"a":{{"peaks":{A}}},"b":{{"peaks":[[300.0,100],[301.003,80],[302.006,5]]}}}}}}"#
        );
        assert_eq!(verdict(&other, &["a", "b"]), "differ");
    }

    #[test]
    fn missing_single_and_charge_two_spacing() {
        let one = format!(r#"{{"isotopes":{{"a":{{"peaks":{A}}}}}}}"#);
        assert_eq!(verdict(&one, &["a", "b"]), "single");
        assert_eq!(verdict("{}", &["a", "b"]), "none");
        let two = format!(
            r#"{{"isotopes":{{"a":{{"peaks":{A}}},"b":{{"peaks":[[300.0,100],[300.5015,33],[301.003,5]]}}}}}}"#
        );
        assert_eq!(verdict(&two, &["a", "b"]), "differ");
    }

    #[test]
    fn the_order_of_the_rows_does_not_change_the_verdict() {
        let s = format!(
            r#"{{"isotopes":{{"a":{{"peaks":{A}}},"b":{{"peaks":[[300.0,100],[301.003,34],[302.006,5]]}}}}}}"#
        );
        assert_eq!(verdict(&s, &["a", "b"]), verdict(&s, &["b", "a"]));
    }
}
