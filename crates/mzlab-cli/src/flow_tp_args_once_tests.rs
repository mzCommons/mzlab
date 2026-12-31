//! A second `--tp` or option of the TP request is refused by name, and the first value stays (#10221).

use super::*;

fn give(o: &mut Options, flag_name: &str, v: &str) -> Result<(), String> {
    flag(o, flag_name, || Ok(v.to_string())).expect("a --tp flag")
}

#[test]
fn a_second_value_of_any_option_is_refused_by_name_and_the_first_stays() {
    let first = [
        ("--tp", "ethanol"),
        ("--tp-adduct", "[M+H]+"),
        ("--tp-max", "10"),
        ("--tp-profile", "metabolism_I_II"),
        ("--tp-phase", "hilic"),
        ("--tp-column", "C18"),
        ("--tp-gradient", "0:5;10:95"),
        ("--tp-n", "5"),
        ("--tp-unit", "C2H3Cl"),
        ("--tp-ends", "H-Cl"),
        ("--tp-loss", "HCl"),
    ];
    let mut o = Options::default();
    for (name, v) in first {
        assert_eq!(give(&mut o, name, v), Ok(()), "{name}");
    }
    for (name, _) in first {
        let e = give(&mut o, name, "hilic").unwrap_err();
        assert!(e.starts_with(&format!("{name} was given twice")), "{e}");
    }
    assert_eq!(o.tp.as_ref().map(|t| t.query.as_str()), Some("ethanol"));
    // a switch may repeat
    assert_eq!(
        flag(&mut o, "--tp-confirmed", || Err(String::new())),
        Some(Ok(()))
    );
    assert_eq!(
        flag(&mut o, "--tp-confirmed", || Err(String::new())),
        Some(Ok(()))
    );
}
