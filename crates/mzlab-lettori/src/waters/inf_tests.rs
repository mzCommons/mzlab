//! The rows of the gradient table of a Waters `_INLET.INF`.
use super::*;

#[test]
fn a_gradient_row_gives_time_flow_and_percent_b() {
    assert_eq!(
        gradient_row("1. Initial 0.250 65.0 35.0 Initial"),
        Some((0.0, Some(0.25), Some(35.0)))
    );
    assert_eq!(
        gradient_row("2. 1.00 0.300 60.0 40.0 6"),
        Some((1.0, Some(0.3), Some(40.0)))
    );
    assert_eq!(gradient_row("Time Flow %A %B Curve"), None);
    assert_eq!(gradient_row("2. 1.00 0.300"), None);
}

#[test]
fn a_ramp_left_empty_or_with_its_masses_is_no_energy() {
    let lines = |end: &str| {
        format!(
            "Function Parameters - Function 1 - TOF SURVEY FUNCTION\r\nMSMS Collision Energy Ramp Start (eV)\t\t0.0\r\n\
             MSMS Collision Energy Ramp End (eV)\t\t{end}\r\nMSMS Collision Energy Ramp Low Mass (Da)\t120.0\r\n\
             MSMS Collision Energy Ramp LM Start (eV)\t15.0\r\n"
        )
    };
    let of = |end: &str| {
        let e = extern_inf(&lines(end));
        (e.funzioni[&1].rampa, e.funzioni[&1].ce)
    };
    assert_eq!(of("55000000000000000000000000.0"), (None, None));
    assert_eq!(of("35.0"), (Some((0.0, 35.0)), None));
}

#[test]
fn the_high_energy_function_of_a_sonar_pair_is_sonar_too() {
    let head = |n: u32, t: &str| format!("Function Parameters - Function {n} - {t}\r\n");
    let text = [
        head(1, "TOF PARENT FUNCTION"),
        "UseSONARMode\t\t\tTRUE\r\n".into(),
        head(2, "TOF PARENT FUNCTION"),
        head(3, "REFERENCE"),
    ]
    .concat();
    let of = |t: &str| {
        let e = extern_inf(t);
        [1, 2, 3].map(|n| e.funzioni[&n].sonar)
    };
    assert_eq!(of(&text), [true, true, false]);
    assert_eq!(of(&text.replace("TRUE", "FALSE")), [false; 3]);
}
