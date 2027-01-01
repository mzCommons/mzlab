//! The tables of the calibration in the forms a spreadsheet saves: each gives the bytes of the plain one.

use super::super::curve::curve_text;
use super::parse_curves;

/// `plain` (`,` and `.`, no quote) with `;` and a decimal comma: under a `sep=;` line, with empty rows below, in windows-1252 and as UTF-16 with tabs.
fn forms(plain: &str) -> [Vec<u8>; 4] {
    let semi = plain.replace(',', ";").replace('.', ",");
    let empty = format!(
        "{}\n",
        ";".repeat(plain.lines().next().unwrap().matches(',').count())
    );
    let mut unicode = vec![0xFF, 0xFE];
    unicode.extend(
        semi.replace(';', "\t")
            .encode_utf16()
            .flat_map(u16::to_le_bytes),
    );
    [
        format!("sep=;\r\n{semi}").into_bytes(),
        format!("{semi}{empty}{empty}").into_bytes(),
        semi.chars().map(|c| c as u8).collect(),
        unicode,
    ]
}

#[test]
fn a_calibration_saved_by_a_spreadsheet_is_the_plain_one() {
    let peaks = "sample,name,area\nCafé1,A,150.5\nCafé2,A,300.5\nCafé3,A,600.5\nu,A,400.5\n";
    let stds = "sample,concentration,unit,role\nCafé1,1.5,µg/L,standard\nCafé2,3,µg/L,standard\nCafé3,6,µg/L,standard\nu,,,sample\n";
    let want = curve_text(&[], peaks.as_bytes(), stds.as_bytes()).unwrap();
    // three standards on an exact line: the only warning is the one on the limits
    assert!(want.1.contains(",µg/L,"), "{want:?}");
    assert_eq!(want.2, ["warn.flow.curve.limits"]);
    for (k, (p, s)) in forms(peaks).iter().zip(forms(stds)).enumerate() {
        assert_eq!(curve_text(&[], p, &s).unwrap(), want, "form {k}");
    }
}

/// A sample whose name reads like a number keeps it.
#[test]
fn a_sample_name_with_a_comma_is_no_number() {
    let peaks = "sample,name,area\n\"0,5\",A,1\n\"1,5\",A,3\n\"2,5\",A,5\n";
    let stds = "sep=;\nsample;concentration;role\n0,5;0,5;standard\n1,5;1,5;standard\n2,5;2,5;standard\n;;\n";
    let (json, _, warn) = curve_text(&[], peaks.as_bytes(), stds.as_bytes()).unwrap();
    assert!(json.contains("\"n\":3"), "{json}");
    assert_eq!(warn, ["warn.flow.curve.limits"]);
}

#[test]
fn an_error_still_names_the_line_of_the_file() {
    let stds = b"sep=;\nsample;concentration;role\n;;\ns;x;standard\n";
    let e = curve_text(&[], b"sample,name,area\ns,A,1\n", stds).unwrap_err();
    assert!(format!("{e:?}").contains("line 4"), "{e:?}");
}

#[test]
fn imported_curves_saved_by_a_spreadsheet_are_the_plain_ones() {
    let plain = "name,mz,rt,slope,intercept,unit\nCafé,250.1,2.5,100.5,0,µg/L\n";
    let key = |b: &[u8]| {
        let c = parse_curves(b).unwrap().remove(0);
        (c.name, c.unit, [c.mz, c.rt, c.slope, c.intercept])
    };
    let want = key(plain.as_bytes());
    assert_eq!((want.0.as_str(), want.1.as_str()), ("Café", "µg/L"));
    for f in forms(plain) {
        assert_eq!(key(&f), want);
    }
}
