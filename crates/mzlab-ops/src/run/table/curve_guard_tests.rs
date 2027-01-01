//! The `'` that mzLab's own CSV puts before a name that starts like a formula, read back by `curve_text`: the standards keep their files.

use super::tests::run;
use mzlab_core::json::Value;

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::f64).unwrap_or(f64::NAN)
}

/// Names that start like a formula: mzLab writes them in its CSV with a `'` before, and the standards keep their files.
#[test]
fn a_name_that_starts_like_a_formula_stays_a_standard() {
    for sign in ["-", "+", "@", "="] {
        let mut samples = Vec::new();
        let (mut guarded, mut by_hand) = (String::new(), String::new());
        for (i, x) in [1.0, 2.0, 5.0, 10.0, 20.0].iter().enumerate() {
            let name = format!("{sign}20C_{i}");
            let mut s = mzlab_core::samples::Sample::new(&format!("{name}.mzML"), "", 1 + i as u32);
            (s.kind, s.conc, s.unit) = ("std".into(), Some(*x), Some("ng/mL".into()));
            samples.push(s);
            let area = 100.0 + 50.0 * x;
            guarded += &format!("'{name},'-H2O,{area},1,6\n");
            by_hand += &format!("{name},-H2O,{area},1,6\n");
        }
        let doc = mzlab_core::samples::to_json(&samples);
        for rows in [guarded, by_hand] {
            let resp = format!("sample,name,area,height,snr\n{rows}");
            let (v, csv, warn) = run(&[], &resp, &doc);
            let c = &v.get("curves").unwrap().arr()[0];
            assert_eq!(c.get("analyte").and_then(Value::str), Some("-H2O"));
            assert_eq!(num(c, "n"), 5.0, "{sign}");
            assert!((num(c, "b") - 50.0).abs() < 1e-9);
            assert_eq!(warn, ["warn.flow.curve.limits"]); // an exact line: its ICH limits are about zero
                                                          // the file written keeps the guard
            assert!(
                csv.contains(&format!("\n'-H2O,'{sign}20C_0,standard,")),
                "{csv}"
            );
        }
    }
}
