//! Tests of the table reader of the MS2 steps.

use super::*;

#[test]
fn a_row_of_unknown_charge_follows_the_table() {
    let of = |text: &str| unknown_charge(&charges(&read_table(text.as_bytes()).unwrap()));
    let table = |z: &[&str]| {
        let rows: String = z.iter().map(|z| format!("a,300.1,5,{z}\n")).collect();
        of(&format!("id,mz,rt,charge\n{rows}"))
    };
    assert_eq!(
        table(&["1", "-1", "1", "1", "2", "0", ""]),
        1,
        "small molecules"
    );
    assert_eq!(table(&["1", "2", "-2", "3", "0"]), 0, "peptides");
    assert_eq!(table(&["0", ""]), 0, "no known charge");
    assert_eq!(of("id,mz,rt\na,300.1,5\n"), 0, "no column of the charge");
}

#[test]
fn a_sample_name_in_quotes_keeps_its_area_column() {
    let of = |text: &str| {
        let t = read_table(text.as_bytes()).unwrap();
        (t.id, t.mz, t.rt, t.areas, t.rows)
    };
    let t = "id,mz,rt,\"datafile:a, 1:area\",\"datafile:b \"\"x\"\":area\"\n1,300.5,5,10,20.5\n";
    let (_, _, _, areas, rows) = of(t);
    let want = [("a, 1".to_string(), 3), ("b \"x\"".to_string(), 4)];
    assert_eq!(areas, want);
    assert_eq!(rows, [["1", "300.5", "5", "10", "20.5"]]);
    // the same table as a spreadsheet saves it, with empty rows below
    let saved = "\u{feff}id;mz;rt;\"datafile:a, 1:area\";\"datafile:b \"\"x\"\":area\"\r\n1;300,5;5;10;20,5\r\n;;;;\r\n\r\n";
    assert_eq!(of(saved), of(t));
}
