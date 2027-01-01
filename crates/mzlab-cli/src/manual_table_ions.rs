//! `peak table --ions [--scan-type K] [--set NAME=VALUE...]`: the ion-scale request of the table (`mzlab_core::manint::table_text_ions`). Per sample it
//! says the scan type (named, or the one the source implies: the SIM / MRM channels of a file, the `ion_scale` of a `trace xic --ions` trace) and the
//! method values (`--set` wins over the `method/1` of the file), per trace the factor the trace brought. The factor of each row is worked out by the
//! engine and written in its columns; the lines here are the log of the automatic choices.

use mzlab_core::ionfill::Exposure;
use mzlab_core::ionscale::{Facts, ScanKind};
use mzlab_core::json::Out;

use crate::raw_xic_ions::{fill_from_method, parse_facts};

/// The scan type named and the method values given with `--set`.
pub(crate) type IonAsk = (Option<ScanKind>, Facts);

/// `--ions [--scan-type K] [--set NAME=VALUE...]`; a scan type or a method value without `--ions` is a usage error.
pub(crate) fn parse_flags(
    ions: bool,
    scan_type: Option<&str>,
    sets: &[String],
    table: bool,
) -> Result<Option<IonAsk>, String> {
    if !ions {
        if scan_type.is_some() || !sets.is_empty() {
            return Err("err.cli.peaktable.needsIons".into());
        }
        return Ok(None);
    }
    if !table {
        return Err("--ions goes with the table, not --auto or --shifts".into());
    }
    let kind = match scan_type {
        None => None,
        Some(v) => Some(ScanKind::parse(v).ok_or("--scan-type needs ems, epi, q1, sim or other")?),
    };
    let given: Vec<&str> = sets.iter().flat_map(|v| v.split(',')).collect();
    Ok(Some((kind, parse_facts(&given)?)))
}

/// What the call knows of the ion scale of one sample.
pub(crate) struct Scale {
    pub kind: Option<ScanKind>,
    pub from: String,
    pub facts: Facts,
    /// Per trace, the seconds one point accumulates ions when the trace brought them, and what each scan has of them when their fill time changes.
    pub seconds: Vec<Option<f64>>,
    pub own: Vec<Option<Exposure>>,
    /// The same for every trace of the sample (a full-scan file).
    pub exposure: Option<Exposure>,
    /// No scan can be counted: the ion cells stay empty.
    pub uncounted: bool,
    /// The `choices` lines of the method values read from the file.
    pub log: Vec<String>,
}

/// What the scans of a full-scan sample say of its ion scale: the scan type and the factor `trace xic --ions` works out for level 1 (`level_ion_scale`).
pub(crate) struct Full {
    kind: ScanKind,
    named: bool,
    facts: Facts,
    seconds: Option<f64>,
    exposure: Option<Exposure>,
    uncounted: bool,
    traces: usize,
    log: Vec<String>,
}

/// What a sample read from a file gives the ion scale: the `method/1` of the file and, for a sample with scans that are not SIM, their scale.
pub(crate) struct Read {
    method: mzlab_core::error::Result<Option<String>>,
    full: Option<Full>,
}

/// The ion-scale facts of the sample `sample` of `file` (`m` is its mzML, `chroms` its chromatograms). A sample with scans of level 1 that are not SIM
/// (or any scans when `--scan-type` names one) has the factor of `trace xic --ions`, the same for each of its channels (`ion_source` = trace); a file of
/// SIM / MRM chromatograms alone keeps the scan type `sim`. A sample whose scans cannot be read says so on `warn` and is taken as chromatograms alone.
pub(crate) fn read<R: mzlab_core::idxread::ReadAt>(
    ask: &IonAsk,
    file: &std::path::Path,
    sample: Option<u32>,
    m: &mut mzlab_core::mzmlhead::Mzml<R>,
    chroms: &[mzlab_core::mzmlhead::Chrom],
    name: &str,
    warn: &mut String,
) -> Read {
    let method = m.method(name, mzlab_core::method_fit::DOC_MAX as u64);
    let traces = chroms.iter().filter(|c| c.kind == "srm").count();
    let full = crate::extract::with_tmp("ions", |tmp| {
        let mut s = crate::extract::open_sample(file, sample, tmp)?;
        if !s.routes.has_scans_at(1) {
            return Ok(None);
        }
        let mut set = *ask;
        let log = fill_from_method(&mut set, &method, name);
        let (factor, kind, named) = s.routes.level_ion_scale(&set, 1)?;
        Ok((named || kind != ScanKind::Sim).then_some(Full {
            kind,
            named,
            facts: set.1,
            exposure: s.routes.exposure(1, factor.as_ref())?,
            uncounted: s.routes.uncounted(1, kind, factor.as_ref())?,
            seconds: factor.map(|f| f.seconds),
            traces,
            log,
        }))
    });
    Read {
        method,
        full: full.unwrap_or_else(|e| {
            *warn += &format!(
                "warning: {name}: the scans could not be read ({}); the channels are taken as SIM / MRM chromatograms\n",
                e.key
            );
            None
        }),
    }
}

/// The scale of a sample read from a file: the one its scans give (a full-scan sample), else its channels are SIM / MRM chromatograms, so the scan type
/// is `sim` unless named, and the dwell comes from `--set`, else from the `method/1` of the file.
pub(crate) fn of_file(ask: &IonAsk, read: &Read, name: &str) -> Scale {
    if let Some(f) = &read.full {
        return Scale {
            kind: Some(f.kind),
            from: if f.named {
                "scan type given".into()
            } else {
                "the scans of the file (as trace xic --ions)".into()
            },
            facts: f.facts,
            seconds: vec![f.seconds; f.traces],
            own: Vec::new(),
            exposure: f.exposure.clone(),
            uncounted: f.uncounted,
            log: f.log.clone(),
        };
    }
    let (named, _) = ask;
    let mut set = (Some(named.unwrap_or(ScanKind::Sim)), ask.1);
    let log = fill_from_method(&mut set, &read.method, name);
    Scale {
        kind: set.0,
        from: if named.is_some() {
            "scan type given".into()
        } else {
            "the channels of the file are SIM / MRM chromatograms".into()
        },
        facts: set.1,
        seconds: Vec::new(),
        own: Vec::new(),
        exposure: None,
        uncounted: false,
        log,
    }
}

/// The scale of a sample of supplied traces: the scan type named, else the one its `trace xic --ions` traces carry; their factors per trace.
pub(crate) fn of_traces(ask: &IonAsk, from: Option<&crate::traces_in::SampleScale>) -> Scale {
    let carried = from
        .and_then(|s| s.scan_type.as_deref())
        .and_then(ScanKind::parse);
    let (kind, why) = match (ask.0, carried) {
        (Some(k), _) => (Some(k), "scan type given"),
        (None, Some(k)) => (Some(k), "the ion_scale of the traces (trace xic --ions)"),
        (None, None) => (None, ""),
    };
    Scale {
        kind,
        from: why.into(),
        facts: ask.1,
        seconds: from.map_or(Vec::new(), |s| s.seconds.clone()),
        own: from.map_or(Vec::new(), |s| s.exposure.clone()),
        exposure: None,
        uncounted: from.is_some_and(|s| s.uncounted),
        log: Vec::new(),
    }
}

/// The scales of `--traces` samples: what each trace file carries of its own (`trace xic --ions`), else the request.
pub(crate) fn of_trace_files(
    ask: Option<&IonAsk>,
    paths: &[std::path::PathBuf],
) -> Result<Vec<Scale>, mzlab_core::error::Error> {
    let Some(a) = ask else { return Ok(Vec::new()) };
    Ok(crate::traces_in::scales(paths)?
        .iter()
        .map(|s| of_traces(a, Some(s)))
        .collect())
}

/// The ion table: its CSV, or with `json` the `{columns, rows}` of `to_json` plus the `ion_scale` choices; the choices are logged on `warn`.
pub(crate) fn table(
    files: &str,
    windows: &str,
    (sums, json): (bool, bool),
    scales: &[Scale],
    warn: &mut String,
    to_json: fn(&str) -> String,
    rt_ref: Option<&str>,
    ri: Option<&mzlab_core::ri::Ladder>,
) -> Result<String, mzlab_core::error::Error> {
    let doc = doc(scales);
    let csv = mzlab_core::manint::table_text_ions(files, windows, sums, &doc)?;
    let choices = mzlab_core::manint::choices_text(files, &doc)?;
    *warn += &log_lines(&choices, scales);
    if sums {
        // the ion_source cell of a `sum` row says "mixed" when its rows have different (or no) factors: no ion sum is written
        let n = csv
            .lines()
            .filter(|l| l.contains(",sum,") && l.rsplit(',').nth(1) == Some("mixed"))
            .count();
        if n > 0 {
            *warn += &format!("sum rows: {n} left the ion cells empty, their rows have different or missing factors\n");
        }
    }
    // the RT reference's column goes after the ion columns, its evidence after `ion_scale`
    let csv = super::rt::column(csv, rt_ref, ri)?;
    if !json {
        return Ok(csv);
    }
    let mut j = to_json(&csv);
    j.truncate(j.trim_end().len() - 1);
    Ok(super::rt::member(
        format!("{j},\"ion_scale\":{choices}}}\n"),
        rt_ref,
    ))
}

/// The `exposure` member of a sample or of a trace, when it has one.
fn exposure_json(o: &mut Out, e: Option<&Exposure>) {
    if let Some(e) = e {
        o.raw(",\"exposure\":{\"rt\":").floats(&e.rt);
        o.raw(",\"weight\":").floats(&e.weight).raw("}");
    }
}

/// The `ions` document of the engine (`manint_ions`), one entry per sample in the order of the files.
pub(crate) fn doc(samples: &[Scale]) -> String {
    let mut o = Out::default();
    o.raw("{\"samples\":[");
    for (i, s) in samples.iter().enumerate() {
        o.raw(if i > 0 { ",{" } else { "{" });
        let mut sep = "";
        if let Some(k) = s.kind {
            o.raw("\"scan_type\":").str(k.name());
            sep = ",";
        }
        o.raw(sep).raw("\"scan_from\":").str(&s.from);
        for (n, v) in [
            ("fill_ms", s.facts.fill_ms),
            ("dwell_ms", s.facts.dwell_ms),
            ("scan_s", s.facts.scan_s),
            ("step_da", s.facts.step_da),
            ("mass_lo", s.facts.mass_lo),
            ("mass_hi", s.facts.mass_hi),
        ] {
            if let Some(v) = v {
                o.raw(",\"").raw(n).raw("\":").num(v);
            }
        }
        o.raw(",\"traces\":[");
        for (k, t) in s.seconds.iter().enumerate() {
            o.raw(if k > 0 { "," } else { "" });
            match t {
                Some(v) => {
                    o.raw("{\"ions_per_cps\":").num(*v);
                    exposure_json(&mut o, s.own.get(k).and_then(Option::as_ref));
                    o.raw("}")
                }
                None => o.raw("null"),
            };
        }
        o.raw("]");
        exposure_json(&mut o, s.exposure.as_ref());
        if s.uncounted {
            o.raw(",\"uncounted\":true");
        }
        o.raw("}");
    }
    o.raw("]}");
    o.0
}

/// The stderr lines of the ion scale: one per sample (scan type and where it came from), the method values read, and a reminder where the factor
/// of each row is.
pub(crate) fn log_lines(choices: &str, samples: &[Scale]) -> String {
    let mut out = String::new();
    let list = mzlab_core::json::parse(choices.as_bytes()).ok();
    for (i, c) in list.iter().flat_map(|l| l.arr().iter()).enumerate() {
        let g = |k: &str| {
            c.get(k)
                .and_then(mzlab_core::json::Value::str)
                .unwrap_or("")
        };
        out += &format!(
            "ion scale: {}: {} scans ({}); the factor of each row is in ions_per_cps and ion_source (method, data = 1 / ion quantum, trace)\n",
            g("sample"),
            g("scan_type"),
            g("scan_type_from")
        );
        if let Some(why) = c.get("no_ions").and_then(mzlab_core::json::Value::str) {
            out += &format!("ion scale: {}: no ions: {why}\n", g("sample"));
        }
        for l in samples.get(i).map_or(&[][..], |s| &s.log[..]) {
            out += &format!("choice: {l}\n");
        }
    }
    out
}
