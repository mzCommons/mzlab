//! Tests of the joined property lines (`structure_props.rs`), through `open_bytes`.

use super::*;

fn open_ok(b: &[u8]) -> Opened {
    open_bytes(b).unwrap()
}

fn record(props: &[&str]) -> String {
    let mut s = String::from("\n  test\n\n 10  0  0  0  0  0  0  0  0  0999 V2000\n");
    for _ in 0..10 {
        s.push_str("    0.0000    0.0000    0.0000 C   0  0  0  0  0  0  0  0  0  0  0  0\n");
    }
    for p in props {
        s.push_str(p);
        s.push('\n');
    }
    s.push_str("M  END\n");
    s
}

#[test]
fn the_lines_of_one_property_are_joined_for_the_editor() {
    let text = record(&[
        "M  CHG  8   1   1   2   1   3   1   4   1   5   1   6   1   7   1   8   1",
        "M  CHG  2   9  -1  10  -1",
        "M  ISO  1   3  13",
    ]);
    let got = open_ok(text.as_bytes());
    assert!(got.changes.is_empty());
    let want = record(&[
        "M  CHG 10   1   1   2   1   3   1   4   1   5   1   6   1   7   1   8   1   9  -1  10  -1",
        "M  ISO  1   3  13",
    ]);
    assert_eq!(got.text, want);
    // a second opening changes nothing
    assert_eq!(open_ok(got.text.as_bytes()).text, want);
}

#[test]
fn every_record_of_an_sdf_is_joined_on_its_own_and_line_ends_are_kept() {
    let one = record(&["M  ISO  2   1   2   2   2", "M  ISO  1   3   2"]).replace('\n', "\r\n");
    let sdf = format!("{one}$$$$\r\n{one}$$$$\r\n");
    let got = open_ok(sdf.as_bytes()).text;
    let joined = record(&["M  ISO  3   1   2   2   2   3   2"]).replace('\n', "\r\n");
    assert_eq!(got, format!("{joined}$$$$\r\n{joined}$$$$\r\n"));
}

#[test]
fn a_property_line_that_does_not_add_up_and_other_formats_are_left_alone() {
    let odd = record(&["M  CHG  2   1   1", "M  CHG  1   2  -1"]);
    assert_eq!(open_ok(odd.as_bytes()).text, odd);
    let v3 = "\n  t\n\n  0  0  0     0  0            999 V3000\nM  V30 BEGIN CTAB\nM  CHG  1   1   1\nM  CHG  1   2   1\nM  END\n";
    assert_eq!(open_ok(v3.as_bytes()).text, v3);
    // the same tag after `M  END` (a data item of an SDF) is not a property
    let data = format!("{}M  CHG  1   1   1\nM  CHG  1   2   1\n", record(&[]));
    assert_eq!(open_ok(data.as_bytes()).text, data);
}
