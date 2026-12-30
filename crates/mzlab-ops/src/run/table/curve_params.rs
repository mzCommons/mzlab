//! The parameters of `quant.curve@1`: signal, model, weighting, origin, internal standard, exclusions and accepted states (split from `curve_read.rs`
//! for its size). A value the step does not know is an error, never a default.

use mzlab_core::calib::{Model, Weight};
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::states;
use mzlab_core::json::Value;

use super::curve_read::{Resp, Std};
use super::quant::param;

/// The resolved parameters.
pub(super) struct Settings {
    pub(super) by_height: bool,
    /// The signal is the automatic area beside the manual one (`area=auto`).
    pub(super) auto_area: bool,
    pub(super) model: Model,
    pub(super) weight: Weight,
    pub(super) zero: bool,
    /// (analyte or empty = every other analyte, internal standard or empty = none for that analyte)
    pub(super) istd: Vec<(String, String)>,
    /// (analyte or `*`, sample, the user's reason)
    pub(super) exclude: Vec<(String, String, String)>,
    /// The value states a response may have to be used (`mzlab_core::flow::states`).
    pub(super) states: u8,
    /// Each batch has the line of its own standards (`batches=separate`).
    pub(super) by_batch: bool,
    /// Spiked samples named in the parameters: (sample, added amount, matrix samples separated by `|`).
    pub(super) spikes: Vec<(String, f64, String)>,
}

pub(super) fn bad_param(name: &'static str, value: &str) -> Error {
    Error::new("err.flow.curve.param")
        .with("name", name)
        .with("value", value)
}

// Text-only Flow parameters also represent labels containing the legacy delimiters.
fn alternative<'a>(
    params: &'a [(String, Value)],
    old: &'static str,
    key: &'static str,
) -> Result<Option<&'a str>> {
    match param(params, key) {
        None => Ok(None),
        Some(Value::Str(s)) if s.is_empty() => Ok(None),
        Some(Value::Str(s)) if !s.trim().is_empty() => {
            if param(params, old).is_some_and(|v| v.str() != Some("")) {
                return Err(bad_param(key, "conflicting parameters"));
            }
            Ok(Some(s))
        }
        _ => Err(bad_param(key, "expected nonblank text")),
    }
}

fn exclusions(params: &[(String, Value)]) -> Result<Vec<(String, String, String)>> {
    let mut exclude = Vec::new();
    // The Data view supplies triples so delimiters in labels and reasons stay literal.
    // Keep the command line's text syntax for existing plans.
    let literal = alternative(params, "exclude", "exclude_json")?
        .map(|s| match mzlab_core::json::parse(s.as_bytes()) {
            Ok(v @ Value::Arr(_)) => Ok(v),
            _ => Err(bad_param("exclude_json", "expected an array of triples")),
        })
        .transpose()?;
    if let Some(value) = literal.as_ref().or_else(|| param(params, "exclude")) {
        match value {
            Value::Arr(rows) => {
                for row in rows {
                    match row.arr() {
                        [Value::Str(a), Value::Str(s), Value::Str(why)]
                            if !a.trim().is_empty() && !s.trim().is_empty() =>
                        {
                            exclude.push((a.trim().to_string(), s.clone(), why.clone()));
                        }
                        _ => return Err(bad_param("exclude", "expected three strings")),
                    }
                }
            }
            Value::Str(_) => {}
            _ => return Err(bad_param("exclude", "expected text or triples")),
        }
    }
    for item in param(params, "exclude")
        .and_then(Value::str)
        .unwrap_or("")
        .split(';')
        .filter(|p| !p.trim().is_empty())
    {
        let mut parts = item.splitn(3, '|');
        match (parts.next(), parts.next(), parts.next()) {
            (Some(a), Some(s), why) if !a.trim().is_empty() && !s.trim().is_empty() => {
                let reason = why.unwrap_or("").trim();
                exclude.push((a.trim().into(), s.into(), reason.into()))
            }
            _ => return Err(bad_param("exclude", item)),
        }
    }
    Ok(exclude)
}

/// The internal standards of the Data view, `[analyte, standard]` with literal names: analyte `""` = every analyte without a pair of its own,
/// standard `""` = none for that analyte.
fn pairs(rows: &[Value]) -> Result<Vec<(String, String)>> {
    rows.iter()
        .map(|row| match row.arr() {
            [Value::Str(a), Value::Str(is)] if !(a.trim().is_empty() && is.trim().is_empty()) => {
                Ok((a.trim().to_string(), is.trim().to_string()))
            }
            _ => Err(bad_param("istd", "expected pairs of names")),
        })
        .collect()
}

pub(super) fn settings(params: &[(String, Value)]) -> Result<Settings> {
    let text = |n: &str, d: &'static str| {
        param(params, n)
            .and_then(|v| v.str())
            .unwrap_or(d)
            .trim()
            .to_string()
    };
    let signal = text("signal", "area");
    if signal != "area" && signal != "height" {
        return Err(bad_param("signal", &signal));
    }
    // which area: the one of the table (manual, the default) or the automatic one beside it (`peak table --columns auto`)
    let area = text("area", "manual");
    if !(area == "manual" || area == "auto" && signal == "area") {
        return Err(bad_param("area", &area));
    }
    let model = match text("model", "linear").as_str() {
        "linear" => Model::Linear,
        "quadratic" => Model::Quadratic,
        m => return Err(bad_param("model", m)),
    };
    let by_batch = match text("batches", "together").as_str() {
        "together" => false,
        "separate" => true,
        b => return Err(bad_param("batches", b)),
    };
    let w = text("weight", "1/x");
    let weight = Weight::parse(&w).ok_or_else(|| bad_param("weight", &w))?;
    let zero = match param(params, "zero").map(|v| (v.bool(), v.str().map(str::trim))) {
        None => false,
        Some((Some(b), _)) => b,
        Some((_, Some("true"))) => true,
        Some((_, Some("false"))) => false,
        Some((_, s)) => return Err(bad_param("zero", s.unwrap_or("not a boolean"))),
    };
    let is = text("istd", "");
    // The browser selects one literal label. CLI strings retain their A|B;C|D syntax.
    let istd = if let Some(label) = alternative(params, "istd", "istd_literal")? {
        vec![(String::new(), label.trim().to_string())]
    } else if let Some(Value::Arr(rows)) = param(params, "istd") {
        pairs(rows)?
    } else if let Some(Value::Obj(fields)) = param(params, "istd") {
        match fields.as_slice() {
            [(key, Value::Str(name))] if key == "literal" && !name.trim().is_empty() => {
                vec![(String::new(), name.trim().to_string())]
            }
            _ => return Err(bad_param("istd", "expected a literal name")),
        }
    } else if is.is_empty() {
        Vec::new()
    } else if is.contains('|') {
        let mut v = Vec::new();
        for pair in is.split(';').map(str::trim).filter(|p| !p.is_empty()) {
            match pair.split_once('|') {
                Some((a, s)) if !a.trim().is_empty() && !s.trim().is_empty() => {
                    v.push((a.trim().to_string(), s.trim().to_string()))
                }
                _ => return Err(bad_param("istd", pair)),
            }
        }
        v
    } else {
        vec![(String::new(), is)]
    };
    let exclude = exclusions(params)?;
    let states = match param(params, "states").and_then(|v| v.str()) {
        None => states::accepted("quant.curve", &[]),
        Some(list) => states::parse(list).map_err(|w| bad_param("states", w))?,
    };
    Ok(Settings {
        by_height: signal == "height",
        auto_area: area == "auto",
        model,
        weight,
        zero,
        istd,
        exclude,
        states,
        by_batch,
        spikes: super::curve::recovery::spikes(params)?,
    })
}

impl Settings {
    /// The start of `calibration/1`: the format and the signal, and `"area": "auto"` when the line is fitted on the automatic areas.
    pub(super) fn head_json(&self) -> String {
        let signal = if self.by_height { "height" } else { "area" };
        let area = if self.auto_area {
            ",\"area\":\"auto\""
        } else {
            ""
        };
        format!("{{\"format\":\"calibration/1\",\"signal\":\"{signal}\"{area}")
    }
    /// The user's reason for leaving this analyte in this sample out (`*` = every analyte), when they did.
    pub(super) fn user_excluded(&self, a: &str, s: &str) -> Option<String> {
        let hit = self
            .exclude
            .iter()
            .find(|(ea, es, _)| (ea == a || ea == "*") && es == s);
        hit.map(|(_, _, why)| why.clone())
    }

    /// The samples the user left out for exactly this analyte, with their reasons (for an analyte that is not fitted).
    pub(super) fn exclusions_of(&self, a: &str) -> Vec<(String, String)> {
        let hits = self.exclude.iter().filter(|(ea, _, _)| ea == a);
        hits.map(|(_, s, why)| (s.clone(), why.clone())).collect()
    }
}

/// Only the historical pipe syntax of `exclude` allowed padding. Exact sample names win.
pub(super) fn trim_excluded(
    params: &[(String, Value)],
    set: &mut Settings,
    resp: &[Resp],
    stds: &[Std],
) {
    let piped = |(k, v): &(String, Value)| k == "exclude" && v.str().is_some_and(|s| !s.is_empty());
    if !params.iter().any(piped) {
        return;
    }
    for (_, sample, _) in &mut set.exclude {
        if !resp.iter().any(|r| r.sample == *sample) && !stds.iter().any(|s| s.sample == *sample) {
            *sample = sample.trim().to_owned();
        }
    }
}

#[test]
fn exclusion_triples_keep_literal_separators() {
    let raw = r#"[[" A|B "," std;1 "," a; b|c "]]"#;
    let v = mzlab_core::json::parse(raw.as_bytes()).unwrap();
    for (key, value) in [("exclude", v), ("exclude_json", Value::Str(raw.into()))] {
        let cfg = settings(&[(key.into(), value)]).unwrap();
        let expected: (String, String, String) =
            ("A|B".into(), " std;1 ".into(), " a; b|c ".into());
        assert_eq!(cfg.exclude, vec![expected]);
    }
}

#[test]
fn literal_standard_is_distinct_from_analyte_mapping() {
    let v = mzlab_core::json::parse(br#"{"literal":" A|B;C "}"#).unwrap();
    for (key, value) in [("istd", v), ("istd_literal", Value::Str(" A|B;C ".into()))] {
        let cfg = settings(&[(key.into(), value)]).unwrap();
        assert_eq!(cfg.istd, vec![(String::new(), "A|B;C".into())]);
    }
    let legacy = settings(&[("istd".into(), Value::Str("A|B".into()))]).unwrap();
    assert_eq!(legacy.istd, vec![("A".into(), "B".into())]);
    let empty = mzlab_core::json::parse(br#"{"literal":" "}"#).unwrap();
    assert!(settings(&[("istd".into(), empty)]).is_err());
}

#[test]
fn pairs_of_names_give_each_analyte_its_own_standard() {
    let v = mzlab_core::json::parse(br#"[[""," D3;x "],["A|1","D7"],["B",""]]"#).unwrap();
    let cfg = settings(&[("istd".into(), v)]).unwrap();
    let pair = |a: &str, s: &str| (a.to_string(), s.to_string());
    assert_eq!(
        cfg.istd,
        [pair("", "D3;x"), pair("A|1", "D7"), pair("B", "")]
    );
    for bad in [r#"[["",""]]"#, r#"[["A"]]"#, r#"["A","B"]"#] {
        let v = mzlab_core::json::parse(bad.as_bytes()).unwrap();
        assert!(settings(&[("istd".into(), v)]).is_err(), "{bad}");
    }
}
