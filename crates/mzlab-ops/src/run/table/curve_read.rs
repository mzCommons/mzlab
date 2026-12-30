//! The two CSV inputs of `quant.curve@1`: the integrated peaks (`chrom.transitions`, the manual integrations or one written by hand) and the
//! standards table `sample;level;concentration;unit;role`, with the parameters of the step in `curve_params.rs`. A cell that is not a number is an error with its line; nothing is guessed.

use mzlab_core::error::{Error, Result};
use mzlab_core::flow::states;

use super::quant::{delimiter, fields};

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
        let text = mzlab_core::csv_safe::decoded(bytes);
        let text = mzlab_core::csv_safe::table_rows(&text);
        let mut lines = text.split_inclusive('\n').enumerate();
        let (_, head) = lines
            .by_ref()
            .map(|(i, l)| (i, l.trim_start_matches('\u{feff}')))
            .find(|(_, l)| !l.trim().is_empty() && !l.starts_with('#'))
            .ok_or_else(|| bad("empty file".into()))?;
        let d = delimiter(head);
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
    /// the `quantifier` cell of a qualifier (`quant.targets`)
    pub(super) quantifier: Option<String>,
    pub(super) analyte: String,
    pub(super) sample: String,
    pub(super) signal: Option<f64>,
    pub(super) snr: Option<f64>,
    /// the `peak` cell when it is not `ok`: `edge` keeps the signal, any other value drops it
    pub(super) peak: Option<String>,
    /// an S/N ≤ 0 of a peak, left out of the S/N limits
    pub(super) bad_snr: Option<f64>,
    /// the peaks of this analyte in this sample when they are more than one: there is then no `signal`, since nothing says which one is the analyte
    pub(super) several: usize,
    /// the S/N as the file gives it, for any row (also one that is not a peak or has S/N ≤ 0): evidence of the state, never used in a limit
    pub(super) seen_snr: Option<f64>,
}

impl Resp {
    /// One more integrated peak of this analyte in this sample: nothing says which one is the analyte. It stays a channel of its precursor.
    fn again(&mut self) {
        self.several = self.several.max(1) + 1;
        self.ratio = Default::default();
        (self.signal, self.snr, self.bad_snr, self.seen_snr) = (None, None, None, None);
        self.peak = None;
    }
}

/// A row of the responses that is not used: (analyte or empty, sample or empty, line, reason).
pub(super) type Skipped = (String, String, usize, &'static str);

/// The channels with a peak of their own. There an unnamed row of `origin` `unmatched` (a peak the automatic integration found in one sample alone, at
/// another time: noise, another compound) is not the analyte. A row that holds no peak of a sample (`unused`) says nothing about its channel.
fn grouped<'a>(
    csv: &'a Csv,
    origin: Option<usize>,
    names: &[Option<usize>; 5],
    unused: impl Fn(&[String]) -> Option<&'static str>,
) -> Vec<&'a str> {
    (csv.rows.iter().map(|(_, f)| f))
        .filter(|f| unused(f).is_none() && cell(f, origin) != "unmatched")
        .filter_map(|f| names.iter().map(|c| cell(f, *c)).find(|v| !v.is_empty()))
        .collect()
}

/// The (name, channel) of the qualifiers that bear the name of their quantifier: a table of integrations where one name has a channel
/// with ion ratios and another without (SIM windows of one compound). Only the latter is its response.
fn qualifiers<'a>(
    csv: &'a Csv,
    names: &[Option<usize>; 5],
    integrations: bool,
) -> Vec<(&'a str, &'a str)> {
    let ratio = csv.col("ion_ratio");
    if !integrations || ratio.is_none() {
        return Vec::new();
    }
    let key = |f: &'a [String]| {
        let name = names.iter().map(|c| cell(f, *c)).find(|v| !v.is_empty());
        name.map(|n| (n, cell(f, names[3])))
    };
    let rows = csv.rows.iter().map(|(_, f)| f.as_slice());
    let judged: Vec<_> = (rows.clone().filter(|f| !cell(f, ratio).is_empty()))
        .filter_map(&key)
        .collect();
    let plain: Vec<_> = rows
        .filter_map(key)
        .filter(|k| !judged.contains(k))
        .collect();
    judged
        .iter()
        .filter(|k| plain.iter().any(|p| p.0 == k.0))
        .copied()
        .collect()
}

/// The flag of a row: its `peak` cell, or `no_peak` in a table of integrations (no such column) for a window the engine carried to a sample that has no
/// peak there (`origin`): the area of the noise in it is not a response. A table with neither (`quant.targets`) says it in `state`.
fn flag_of(f: &[String], [peak, origin, state]: [Option<usize>; 3]) -> Option<&str> {
    match (peak, origin) {
        (Some(_), _) => Some(cell(f, peak)),
        (None, Some(_)) => Some(cell(f, origin)).filter(|o| *o == "no_peak"),
        _ => Some(cell(f, state)).filter(|s| !matches!(*s, "" | "detected")),
    }
}

/// The column `a`, else `b` (its name in the table of `quant.targets`).
fn either(csv: &Csv, a: &str, b: &str) -> Option<usize> {
    csv.col(a).or_else(|| csv.col(b))
}

/// The value state of a flag; the words of a `state` column are states already.
pub(super) fn state_of(flag: &str) -> &str {
    if mzlab_core::value_word::STATES.contains(&flag) {
        flag
    } else {
        flag_state(flag)
    }
}

/// The response of one row: `signal` and `own` are the columns of `parse_responses`, the second read for a row the engine made itself.
fn response(
    csv: &Csv,
    (n, f): (usize, &[String]),
    (analyte, sample): (String, String),
    [signal, own]: [usize; 2],
    accepted: u8,
    auto_area: bool,
) -> Result<Resp> {
    let flags = [csv.col("peak"), csv.col("origin"), csv.col("state")];
    let status = flag_of(f, flags);
    let is_peak = status.is_none_or(|s| states::has(accepted, state_of(s)));
    let engine_row = auto_area && matches!(cell(f, flags[1]), "auto" | "unmatched");
    let value = csv
        .num(cell(f, Some(if engine_row { own } else { signal })))
        .map_err(|_| row_err("responses", n, "signal"))?;
    let sn = csv
        .num(cell(f, either(csv, "snr", "sn")))
        .map_err(|_| row_err("responses", n, "snr"))?;
    Ok(Resp {
        ratio: super::curve::ratio::Ratio::read(csv, f),
        precursor: super::curve::ratio::precursor(cell(f, csv.col("channel"))),
        quantifier: Some(cell(f, csv.col("quantifier")))
            .filter(|q| !q.is_empty())
            .map(str::to_string),
        analyte,
        sample,
        signal: value.filter(|_| is_peak),
        snr: sn.filter(|v| *v > 0.0 && is_peak),
        peak: status.filter(|s| *s != "ok").map(str::to_string),
        bad_snr: sn.filter(|v| *v <= 0.0 && is_peak),
        several: 0,
        seen_snr: sn,
    })
}

/// The analyte of a row is `analyte`, else the user's `label`, else `name`, else `channel` (the manual integrations), else `id` (`quant.targets`, where
/// the sample is `file` and the S/N `sn`); rows without a sample and the
/// manual totals (sample `sum` with empty bounds) are logged and skipped. A real sum.mzML has bounds.
/// Several integrated peaks of one analyte in one sample are one `Resp` without a signal (`several`).
/// `auto_area`: the signal is the `auto_area` column of `peak table --columns auto` (a row the engine made itself, `origin` auto or unmatched, keeps its `area`).
pub(super) fn parse_responses(
    bytes: &[u8],
    (by_height, auto_area): (bool, bool),
    accepted: u8,
) -> Result<(Vec<Resp>, Vec<Skipped>)> {
    let bad = |d: String| Error::new("err.flow.curve.responses").with("detail", d);
    let csv = Csv::read(bytes, bad)?;
    let need = |n: &str| csv.col(n).ok_or_else(|| bad(format!("no column {n}")));
    let sample = either(&csv, "sample", "file").ok_or_else(|| bad("no column sample".into()))?;
    let own = need(if by_height { "height" } else { "area" })?;
    let origin = csv.col("origin");
    let signal = if auto_area { need("auto_area")? } else { own };
    let names = ["analyte", "label", "name", "channel", "id"].map(|n| csv.col(n));
    if names.iter().all(Option::is_none) {
        return Err(bad("no column analyte, name, channel or id".into()));
    }
    let bounds = [csv.col("start_min"), csv.col("end_min")];
    let mut out: Vec<Resp> = Vec::new();
    let mut skipped: Vec<Skipped> = Vec::new();
    let unused = |f: &[String]| {
        let s = cell(f, Some(sample));
        let total = s == "sum" && bounds.iter().all(|&i| i.is_some() && cell(f, i).is_empty());
        (s.is_empty().then_some("no_sample")).or(total.then_some("sum_row"))
    };
    let matched = grouped(&csv, origin, &names, unused);
    let qualified = qualifiers(&csv, &names, bounds[0].is_some());
    let mut evidence = Vec::new();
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
        if qualified.contains(&(analyte.as_str(), cell(f, names[3]))) {
            evidence.push((analyte, s, super::curve::ratio::Ratio::read(&csv, f)));
            continue;
        }
        let twin = out
            .iter_mut()
            .find(|r| r.analyte == analyte && r.sample == s);
        if let Some(r) = twin {
            // a table of integrations (it has bounds) holds every peak of a channel, an isomer too; a table written by hand has one row each
            if bounds[0].is_some() {
                r.again();
                continue;
            }
            return Err(Error::new("err.flow.curve.duplicate")
                .with("analyte", analyte)
                .with("sample", s));
        }
        let cols = [signal, own];
        out.push(response(
            &csv,
            (*n, f),
            (analyte, s),
            cols,
            accepted,
            auto_area,
        )?);
    }
    if out.is_empty() {
        return Err(bad("no row".into()));
    }
    super::curve::ratio::pair(&mut out);
    super::curve::ratio::attach(&mut out, &evidence);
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
    pub(super) batch: String,
    /// of a `spike`: the matrix samples without the addition, names separated by `|`
    pub(super) unspiked: String,
    /// the matrix a standard was prepared in; empty = in solvent
    pub(super) matrix: String,
}

impl Std {
    /// A sample the table says nothing about: an unknown, without level or dilution.
    pub(super) fn unlisted(sample: &str) -> Std {
        Std {
            sample: sample.to_string(),
            analyte: String::new(),
            level: String::new(),
            conc: None,
            unit: String::new(),
            role: "sample",
            dilution: 1.0,
            batch: String::new(),
            unspiked: String::new(),
            matrix: String::new(),
        }
    }
}

fn role_of(s: &str) -> Option<&'static str> {
    match s.to_lowercase().as_str() {
        "standard" | "std" | "calibration" | "cal" => Some("standard"),
        "qc" => Some("qc"),
        "sample" | "unknown" | "" => Some("sample"),
        "blank" => Some("blank"),
        "spike" => Some("spike"),
        _ => None,
    }
}

/// The standards: the CSV, or a `samples/1` document (the sample table of the Data view) written as that CSV for the samples of the responses,
/// in their order (`mzlab_core::samples::standards`).
pub(super) fn standards_of(bytes: &[u8], resp: &[Resp]) -> Result<(Vec<Std>, Vec<String>)> {
    let text = mzlab_core::csv_safe::decoded(bytes);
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
    let [analyte, level, unit, role, dil, batch, unspiked, matrix] = [
        "analyte", "level", "unit", "role", "dilution", "batch", "unspiked", "matrix",
    ]
    .map(|n| csv.col(n));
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
            batch: cell(f, batch).to_string(),
            unspiked: cell(f, unspiked).to_string(),
            matrix: Some(cell(f, matrix).trim())
                .filter(|m| !m.eq_ignore_ascii_case("solvent"))
                .unwrap_or("")
                .to_string(),
        };
        if s.sample.is_empty() {
            return Err(row_err("standards", *n, "sample"));
        }
        if s.role == "standard" && s.conc.is_none_or(|c| c < 0.0) {
            return Err(row_err("standards", *n, "concentration of a standard"));
        }
        if s.role == "spike" && s.conc.is_none_or(|c| c <= 0.0) {
            return Err(row_err("standards", *n, "added concentration of a spike"));
        }
        if s.role == "spike" && s.unspiked.trim().is_empty() {
            return Err(row_err("standards", *n, "unspiked sample of a spike"));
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

#[test]
fn standards_preserve_multiline_units() {
    let csv = b"sample,concentration,unit,role\ns,1,\"ng\n#m\"\"L\",standard\nu,,,sample\n";
    let rows = parse_standards(csv).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows.first().unwrap().unit, "ng\n#m\"L");
}
