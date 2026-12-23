//! The two CSV inputs of `quant.curve@1`: the integrated peaks (`chrom.transitions`, the manual integrations or one written by hand) and the
//! standards table `sample;level;concentration;unit;role`, and the parameters of the step. A cell that is not a number is an error with its line; nothing is guessed.

use mzlab_core::calib::{Model, Weight};
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::states;
use mzlab_core::json::Value;

use super::quant::{fields, param};

/// The state of a `peak` cell (`chrom.transitions`): `ok` and `edge` (cut at the edge of the window) were found (`detected`), `no_peak` is `absent`, any
/// other value `na`. A response is a number only in a state the `states` parameter accepts (default `detected`: `ok` and `edge`, `edge` logged, and the
/// user can leave a point out with `exclude`); any other row is no response, logged too.
use mzlab_feat::value_state::flag_state;

/// One CSV: its delimiter, lower-case header and rows with their line numbers.
pub(super) struct Csv {
    pub(super) d: char,
    pub(super) head: Vec<String>,
    pub(super) rows: Vec<(usize, Vec<String>)>,
}

impl Csv {
    pub(super) fn read(bytes: &[u8], bad: impl Fn(String) -> Error) -> Result<Csv> {
        let text = String::from_utf8_lossy(bytes);
        let mut lines = text.split_inclusive('\n').enumerate();
        let (_, head) = lines
            .by_ref()
            .map(|(i, l)| (i, l.trim_start_matches('\u{feff}')))
            .find(|(_, l)| !l.trim().is_empty() && !l.starts_with('#'))
            .ok_or_else(|| bad("empty file".into()))?;
        let d = [';', '\t', ',']
            .into_iter()
            .find(|d| head.contains(*d))
            .unwrap_or(',');
        let head: Vec<_> = fields(head, d).iter().map(|h| h.to_lowercase()).collect();
        let sample = head.iter().position(|s| s == "sample");
        // Only skip comments between records. Keep embedded CRLF and the first line number.
        let mut rows = Vec::new();
        let (mut record, mut quoted, mut start) = (String::new(), false, 0);
        for (i, mut line) in lines {
            if !quoted {
                line = line.trim_start_matches('\u{feff}');
                if line.trim().is_empty() || line.starts_with('#') {
                    continue;
                }
                start = i + 1;
            }
            let mut first = !quoted;
            for c in line.chars() {
                if c == '"' && (quoted || first) {
                    quoted = !quoted;
                    first = !quoted; // another quote immediately after a close is an escape
                } else {
                    first = !quoted && c == d;
                }
            }
            record.push_str(line);
            if !quoted {
                rows.push((start, super::quant::fields_preserving(&record, d, sample)));
                record.clear();
            }
        }
        if quoted {
            return Err(bad(format!("line {start}: unclosed quote")));
        }
        Ok(Csv { d, head, rows })
    }
    pub(super) fn col(&self, name: &str) -> Option<usize> {
        self.head.iter().position(|h| h == name)
    }
    /// A number of a cell; a decimal comma is read when the delimiter is not `,`. `Ok(None)` for an empty cell.
    pub(super) fn num(&self, s: &str) -> std::result::Result<Option<f64>, ()> {
        if s.is_empty() {
            return Ok(None);
        }
        let s = if self.d == ',' {
            s.to_string()
        } else {
            s.replace(',', ".")
        };
        s.parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(Some)
            .ok_or(())
    }
}

pub(super) fn cell(f: &[String], c: Option<usize>) -> &str {
    c.and_then(|c| f.get(c)).map(String::as_str).unwrap_or("")
}

fn row_err(file: &str, n: usize, what: &str) -> Error {
    Error::new("err.flow.curve.row")
        .with("file", file)
        .with("detail", format!("line {n}: {what}"))
}

/// One integrated peak: `signal` is `None` when the row has no peak.
pub(super) struct Resp {
    pub(super) ratio: super::curve::ratio::Ratio,
    pub(super) precursor: Option<f64>,
    pub(super) analyte: String,
    pub(super) sample: String,
    pub(super) signal: Option<f64>,
    pub(super) snr: Option<f64>,
    /// the `peak` cell when it is not `ok`: `edge` keeps the signal, any other value drops it
    pub(super) peak: Option<String>,
    /// an S/N ≤ 0 of a peak, left out of the S/N limits
    pub(super) bad_snr: Option<f64>,
    /// the S/N as the file gives it, for any row (also one that is not a peak or has S/N ≤ 0): evidence of the state, never used in a limit
    pub(super) seen_snr: Option<f64>,
}

/// A row of the responses that is not used: (analyte or empty, sample or empty, line, reason).
pub(super) type Skipped = (String, String, usize, &'static str);

/// The channels with a peak of their own. There an unnamed row of `origin` `unmatched` (a peak the automatic integration found in one sample alone, at
/// another time: noise, another compound) is not the analyte. A row that holds no peak of a sample (`unused`) says nothing about its channel.
fn grouped<'a>(
    csv: &'a Csv,
    origin: Option<usize>,
    names: &[Option<usize>; 4],
    unused: impl Fn(&[String]) -> Option<&'static str>,
) -> Vec<&'a str> {
    (csv.rows.iter().map(|(_, f)| f))
        .filter(|f| unused(f).is_none() && cell(f, origin) != "unmatched")
        .filter_map(|f| names.iter().map(|c| cell(f, *c)).find(|v| !v.is_empty()))
        .collect()
}

/// The analyte of a row is `analyte`, else the user's `label`, else `name`, else `channel` (the manual integrations); rows without a sample and the
/// manual totals (sample `sum` with empty bounds) are logged and skipped. A real sum.mzML has bounds.
/// `auto_area`: the signal is the `auto_area` column of `peak table --columns auto` (a row the engine made itself, `origin` auto or unmatched, keeps its `area`).
pub(super) fn parse_responses(
    bytes: &[u8],
    (by_height, auto_area): (bool, bool),
    accepted: u8,
) -> Result<(Vec<Resp>, Vec<Skipped>)> {
    let bad = |d: String| Error::new("err.flow.curve.responses").with("detail", d);
    let csv = Csv::read(bytes, bad)?;
    let need = |n: &str| csv.col(n).ok_or_else(|| bad(format!("no column {n}")));
    let sample = need("sample")?;
    let own = need(if by_height { "height" } else { "area" })?;
    let origin = csv.col("origin");
    let signal = if auto_area { need("auto_area")? } else { own };
    let names = ["analyte", "label", "name", "channel"].map(|n| csv.col(n));
    if names.iter().all(Option::is_none) {
        return Err(bad("no column analyte, name or channel".into()));
    }
    let bounds = [csv.col("start_min"), csv.col("end_min")];
    let (snr, peak) = (csv.col("snr"), csv.col("peak"));
    let mut out: Vec<Resp> = Vec::new();
    let mut skipped: Vec<Skipped> = Vec::new();
    let unused = |f: &[String]| {
        let s = cell(f, Some(sample));
        let total = s == "sum" && bounds.iter().all(|&i| i.is_some() && cell(f, i).is_empty());
        (s.is_empty().then_some("no_sample")).or(total.then_some("sum_row"))
    };
    let matched = grouped(&csv, origin, &names, unused);
    for (n, f) in &csv.rows {
        let s = cell(f, Some(sample)).to_string();
        let name = names.iter().map(|c| cell(f, *c)).find(|v| !v.is_empty());
        if let Some(why) = unused(f) {
            skipped.push((name.unwrap_or("").to_string(), s, *n, why));
            continue;
        }
        let analyte = name
            .ok_or_else(|| row_err("responses", *n, "no analyte"))?
            .to_string();
        let named = names[..2].iter().any(|c| !cell(f, *c).is_empty());
        if cell(f, origin) == "unmatched" && !named && matched.contains(&analyte.as_str()) {
            skipped.push((analyte, s, *n, "unmatched_peak"));
            continue;
        }
        if out.iter().any(|r| r.analyte == analyte && r.sample == s) {
            return Err(Error::new("err.flow.curve.duplicate")
                .with("analyte", analyte)
                .with("sample", s));
        }
        let status = cell(f, peak);
        let is_peak = peak.is_none() || states::has(accepted, flag_state(status));
        let engine_row = auto_area && matches!(cell(f, origin), "auto" | "unmatched");
        let value = csv
            .num(cell(f, Some(if engine_row { own } else { signal })))
            .map_err(|_| row_err("responses", *n, "signal"))?;
        let sn = csv
            .num(cell(f, snr))
            .map_err(|_| row_err("responses", *n, "snr"))?;
        out.push(Resp {
            ratio: super::curve::ratio::Ratio::read(&csv, f),
            precursor: super::curve::ratio::precursor(cell(f, names[3])),
            analyte,
            sample: s,
            signal: value.filter(|_| is_peak),
            snr: sn.filter(|v| *v > 0.0 && is_peak),
            peak: (peak.is_some() && status != "ok").then(|| status.to_string()),
            bad_snr: sn.filter(|v| *v <= 0.0 && is_peak),
            seen_snr: sn,
        });
    }
    if out.is_empty() {
        return Err(bad("no row".into()));
    }
    super::curve::ratio::pair(&mut out);
    Ok((out, skipped))
}

/// One row of the standards table; `analyte` empty = every analyte.
pub(super) struct Std {
    pub(super) sample: String,
    pub(super) analyte: String,
    pub(super) level: String,
    pub(super) conc: Option<f64>,
    pub(super) unit: String,
    pub(super) role: &'static str,
    pub(super) dilution: f64,
}

fn role_of(s: &str) -> Option<&'static str> {
    match s.to_lowercase().as_str() {
        "standard" | "std" | "calibration" | "cal" => Some("standard"),
        "qc" => Some("qc"),
        "sample" | "unknown" | "" => Some("sample"),
        "blank" => Some("blank"),
        _ => None,
    }
}

/// The standards: the CSV, or a `samples/1` document (the sample table of the Data view) written as that CSV for the samples of the responses,
/// in their order (`mzlab_core::samples::standards`).
pub(super) fn standards_of(bytes: &[u8], resp: &[Resp]) -> Result<(Vec<Std>, Vec<String>)> {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}');
    if !text.trim_start().starts_with('{') {
        return Ok((parse_standards(bytes)?, Vec::new()));
    }
    let samples = mzlab_core::samples::from_json(text.as_bytes())?;
    let mut names: Vec<String> = Vec::new();
    for r in resp {
        if !names.contains(&r.sample) {
            names.push(r.sample.clone());
        }
    }
    let (csv, missing) = mzlab_core::samples::standards::standards_with_notes(&samples, &names);
    Ok((parse_standards(csv.as_bytes())?, missing))
}

fn parse_standards(bytes: &[u8]) -> Result<Vec<Std>> {
    let bad = |d: String| Error::new("err.flow.curve.standards").with("detail", d);
    let csv = Csv::read(bytes, bad)?;
    let sample = csv
        .col("sample")
        .ok_or_else(|| bad("no column sample".into()))?;
    let conc = csv
        .col("concentration")
        .ok_or_else(|| bad("no column concentration".into()))?;
    let [analyte, level, unit, role, dil] =
        ["analyte", "level", "unit", "role", "dilution"].map(|n| csv.col(n));
    let mut out: Vec<Std> = Vec::new();
    for (n, f) in &csv.rows {
        let r = cell(f, role);
        let role = role_of(r).ok_or_else(|| Error::new("err.flow.curve.role").with("role", r))?;
        let s = Std {
            sample: cell(f, Some(sample)).to_string(),
            analyte: cell(f, analyte).to_string(),
            level: cell(f, level).to_string(),
            conc: csv
                .num(cell(f, Some(conc)))
                .map_err(|_| row_err("standards", *n, "concentration"))?,
            unit: cell(f, unit).to_string(),
            role,
            dilution: csv
                .num(cell(f, dil))
                .map_err(|_| row_err("standards", *n, "dilution"))?
                .unwrap_or(1.0),
        };
        if s.sample.is_empty() {
            return Err(row_err("standards", *n, "sample"));
        }
        if s.role == "standard" && s.conc.is_none_or(|c| c < 0.0) {
            return Err(row_err("standards", *n, "concentration of a standard"));
        }
        if s.dilution <= 0.0 {
            return Err(row_err("standards", *n, "dilution"));
        }
        if out
            .iter()
            .any(|o| o.sample == s.sample && o.analyte == s.analyte)
        {
            return Err(Error::new("err.flow.curve.duplicate")
                .with("analyte", s.analyte)
                .with("sample", s.sample));
        }
        out.push(s);
    }
    if out.is_empty() {
        return Err(bad("no row".into()));
    }
    Ok(out)
}

/// The resolved parameters.
pub(super) struct Settings {
    pub(super) by_height: bool,
    /// The signal is the automatic area beside the manual one (`area=auto`).
    pub(super) auto_area: bool,
    pub(super) model: Model,
    pub(super) weight: Weight,
    pub(super) zero: bool,
    /// (analyte or empty = every analyte, internal standard)
    pub(super) istd: Vec<(String, String)>,
    /// (analyte or `*`, sample, the user's reason)
    pub(super) exclude: Vec<(String, String, String)>,
    /// The value states a response may have to be used (`mzlab_core::flow::states`).
    pub(super) states: u8,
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
fn standards_preserve_multiline_units() {
    let csv = b"sample,concentration,unit,role\ns,1,\"ng\n#m\"\"L\",standard\nu,,,sample\n";
    let rows = parse_standards(csv).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows.first().unwrap().unit, "ng\n#m\"L");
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
