//! The numbers of `peak table --auto` (`--params`, and `auto_params` of a windows file), read once before the engine, which keeps its default for a
//! key it does not know or a value it cannot use: here each one is a usage error.

use mzlab_core::error::Error;
use mzlab_core::flow::value_text;
use mzlab_core::json::{parse, Value};

/// The keys `peak table --help` names.
const KEYS: [&str; 10] = [
    "rt_tol_min",
    "half",
    "valley",
    "sn",
    "min_pts",
    "despike",
    "split",
    "min_half",
    "max_fwhm",
    "max_asym",
];

/// The text of a `--params` file.
pub(super) fn file(name: &str, text: &str) -> Result<(), Error> {
    match parse(text.as_bytes()) {
        _ if text.trim().is_empty() => Ok(()),
        Ok(v @ Value::Obj(_)) => keys(name, &v),
        _ => Err(refused(format!(
            "{name}: the params file is not a JSON object"
        ))),
    }
}

/// `auto_params` of a windows file; a file that is not JSON is left to the reader of the windows.
pub(super) fn of_windows(name: &str, text: &str) -> Result<(), Error> {
    let Ok(doc) = parse(text.as_bytes()) else {
        return Ok(());
    };
    match doc.get("auto_params") {
        None => Ok(()),
        Some(v @ Value::Obj(_)) => keys(name, v),
        Some(_) => Err(refused(format!(
            "{name}: \"auto_params\" is not a JSON object"
        ))),
    }
}

fn refused(message: String) -> Error {
    Error::new("err.cli.usage").with("message", message)
}

/// The shape gates (`min_half`, `max_fwhm`, `max_asym`) have their own refusal in the engine (`err.peak.shapeGate`).
fn keys(name: &str, v: &Value) -> Result<(), Error> {
    let Value::Obj(fields) = v else {
        return Ok(());
    };
    for (i, (k, v)) in fields.iter().enumerate() {
        if !KEYS.contains(&k.as_str()) {
            return Err(refused(format!(
                "{name}: unknown key \"{k}\"; the keys are {}",
                KEYS.join(", ")
            )));
        }
        if fields[..i].iter().any(|f| f.0 == *k) {
            return Err(refused(format!("{name}: \"{k}\" is written twice")));
        }
        let number = v.f64().filter(|x| x.is_finite() && *x >= 0.0);
        let (ok, needs) = match k.as_str() {
            "rt_tol_min" => (number.is_some_and(|x| x > 0.0), "a number above 0"),
            "half" | "min_pts" => (number.is_some_and(|x| x.fract() == 0.0), "a whole number"),
            "valley" => (number.is_some_and(|x| x <= 100.0), "a number from 0 to 100"),
            "sn" => (number.is_some(), "a number from 0"),
            "despike" => (v.bool().is_some(), "true or false"),
            "split" => (
                matches!(v.str(), Some("drop" | "valley")),
                "\"drop\" or \"valley\"",
            ),
            _ => (true, ""),
        };
        if !ok {
            return Err(refused(format!(
                "{name}: \"{k}\" needs {needs}, not {}",
                value_text(v)
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_or_a_value_that_would_be_dropped_is_refused() {
        for text in [
            r#"{"snr": 3}"#,
            r#"{"sn": -1}"#,
            r#"{"sn": "3"}"#,
            r#"{"split": "drp"}"#,
            r#"{"despike": 1}"#,
            r#"{"half": 1.5}"#,
            r#"{"rt_tol_min": 0}"#,
            r#"{"sn": 3, "sn": 4}"#,
            "[]",
            "sn=3",
        ] {
            assert!(file("p.json", text).is_err(), "{text}");
        }
        assert!(of_windows("w.json", r#"{"auto_params": {"snr": 3}}"#).is_err());
        assert!(of_windows("w.json", r#"{"auto_params": 3}"#).is_err());
    }

    #[test]
    fn the_keys_of_the_help_are_taken() {
        let all = r#"{"rt_tol_min": 0.2, "half": 2, "valley": 50, "sn": 0, "min_pts": 5, "despike": false,
            "split": "valley", "min_half": 0, "max_fwhm": 0, "max_asym": 0}"#;
        assert!(file("p.json", all).is_ok());
        assert!(file("p.json", "{}").is_ok());
        assert!(of_windows("w.json", "[]").is_ok());
        assert!(of_windows("w.json", r#"{"windows": [], "auto_params": {"sn": 3}}"#).is_ok());
    }
}
