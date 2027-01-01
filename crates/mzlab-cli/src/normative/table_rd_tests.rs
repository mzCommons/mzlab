//! Limits read from a legal table: powers of ten, one value per CAS number and columns with similar titles. All names and numbers are invented.

use super::{read, Cfg};
use crate::normative::markup;

fn cfg(attr: &[(&str, &str)]) -> Cfg {
    Cfg {
        name: vec!["Substance".into()],
        cas: vec!["CAS".into()],
        attr: attr
            .iter()
            .map(|(m, l)| ((*m).to_string(), (*l).to_string()))
            .collect(),
        ..Cfg::default()
    }
}

fn table(head: &str, row: &str) -> String {
    format!("<table><tr><th>Substance</th><th>CAS number</th>{head}</tr><tr><td>Example</td>{row}</tr></table>")
}

#[test]
fn a_power_of_ten_keeps_its_exponent_and_note_marks_still_go() {
    let html = table(
        "<th>Limit</th><th>Other</th><th>Third</th>",
        "<td>1111-11-1</td><td>3 × 10<sup>-8</sup></td><td>1,6 × 10<span class=\"superscript\">3</span></td><td>10<sup>2</sup></td>",
    );
    let got = read(
        &markup::parse(&html),
        &cfg(&[("Limit", "a"), ("Other", "b"), ("Third", "c")]),
    );
    assert_eq!(got[0].attr, "a=3 × 10⁻⁸ ; b=1,6 × 10³ ; c=10");
}

#[test]
fn several_figures_go_one_to_each_cas_number() {
    let html = table(
        "<th>Limit</th>",
        "<td><p>1111-11-1</p><p>2222-22-2</p></td><td><p>156 000</p><p>100 000</p></td>",
    );
    let got = read(&markup::parse(&html), &cfg(&[("Limit", "max")]));
    assert_eq!(got[0].attr_by_cas, ["max=156 000", "max=100 000"]);
}

#[test]
fn figures_that_do_not_match_the_cas_numbers_are_never_glued() {
    let html = table(
        "<th>Limit</th>",
        "<td>1111-11-1</td><td><p>0,1</p><p>86,7</p></td>",
    );
    let got = read(&markup::parse(&html), &cfg(&[("Limit", "eqs")]));
    assert_eq!(got[0].attr, "eqs=0,1 or 86,7 (see the act)");
    assert!(got[0].attr_by_cas.is_empty());
}

#[test]
fn a_group_restriction_number_is_not_read_as_a_limit() {
    let html = table(
        "<th>SML [mg/kg]</th><th>SML(T) [mg/kg] (Group restriction No)</th>",
        "<td>1111-11-1</td><td></td><td><p>15</p><p>30</p></td>",
    );
    let got = read(
        &markup::parse(&html),
        &cfg(&[
            ("SML [mg/kg]", "SML"),
            ("SML(T) [mg/kg]", "SML(T) group restriction No."),
        ]),
    );
    assert_eq!(got[0].attr, "SML(T) group restriction No.=15, 30");
}
