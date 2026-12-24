//! The `--traces PATH...` of `peak table`: the JSON list of samples the page sends to the engine, passed on byte for byte, or the answers of
//! `trace xic` / `trace chrom` (`trace-set/1`, `trace/1`, one sample per document, one channel per trace), so the XICs of a target list in
//! many full-scan files are integrated in one call. Any other shape is refused: an empty table must never come from a misread file.

use mzlab_core::error::{Error, Result};
use mzlab_core::ionfill::Exposure;
use mzlab_core::ionscale::ScanKind;
use mzlab_core::json::{parse, Out, Value};

fn list(v: &Value) -> Option<&[Value]> {
    match v {
        Value::Arr(a) => Some(a),
        _ => None,
    }
}

fn shape(path: &str) -> Error {
    Error::new("err.cli.usage").with(
        "message",
        format!("--traces {path}: not a JSON list of samples, a trace-set/1 or a trace/1 (the output of trace xic or trace chrom)"),
    )
}

/// One `trace/1` as a transition of the list: its points, its id as the name, the m/z of an XIC as its Q1 (the channel of the table).
fn transition(o: &mut Out, t: &Value, path: &str, index: usize) -> Result<()> {
    let pts = t.get("points").and_then(list).ok_or_else(|| shape(path))?;
    // A missing coordinate cannot be replaced with a measured zero.
    for (axis, prefix) in [r#"{"rt":["#, r#"],"y":["#].iter().enumerate() {
        o.raw(prefix);
        for (i, p) in pts.iter().enumerate() {
            let pair = p.arr();
            let value = pair
                .get(axis)
                .and_then(Value::f64)
                .filter(|v| pair.len() == 2 && v.is_finite())
                .ok_or_else(|| {
                    Error::new("err.cli.traces.point")
                        .with("path", path)
                        .with("trace", index)
                        .with("point", i)
                })?;
            o.raw(if i > 0 { "," } else { "" }).raw(&value.to_string());
        }
    }
    o.raw("],\"name\":");
    o.str(t.get("id").and_then(Value::str).unwrap_or(""));
    if let Some(mz) = t
        .get("evidence")
        .and_then(|e| e.get("mz"))
        .and_then(Value::f64)
    {
        o.raw(",\"q1\":").raw(&mz.to_string());
    }
    o.raw("}");
    Ok(())
}

/// The sample of one `trace-set/1` or `trace/1` document, named by its file (and sample of a multi-sample file).
fn sample(o: &mut Out, d: &Value, path: &str) -> Result<()> {
    let schema = d.get("schema").and_then(Value::str).unwrap_or("");
    let traces = match schema {
        "trace-set/1" => d.get("traces").and_then(list).ok_or_else(|| shape(path))?,
        "trace/1" => std::slice::from_ref(d),
        _ => return Err(shape(path)),
    };
    let file = d.get("file").and_then(Value::str).unwrap_or(path);
    // the sample of a multi-sample file is a number (`trace xic --sample 2`), null for a file of one
    let name = match d.get("sample") {
        Some(Value::Str(s)) => format!("{file}#{s}"),
        Some(Value::Num(n)) => format!("{file}#{n}"),
        _ => file.to_string(),
    };
    // a thinned trace has lost points: integrating it would change the areas without a word, so it is refused
    if let Some(t) = traces
        .iter()
        .find(|t| t.get("evidence").and_then(|e| e.get("thinning")).is_some())
    {
        let id = t.get("id").and_then(Value::str).unwrap_or("");
        return Err(Error::new("err.cli.usage").with(
            "message",
            format!("--traces {path}: the trace {id} was thinned (evidence.thinning), so it has lost points; make it again with --whole (or --format csv)"),
        ));
    }
    o.raw("{\"name\":");
    o.str(&name);
    if name != file {
        o.raw(",\"source\":").str(file);
    }
    o.raw(",\"transitions\":[");
    for (i, t) in traces.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" });
        transition(o, t, path, i)?;
    }
    o.raw("]}");
    Ok(())
}

/// The list of samples for the engine from the `--traces` files, in their order.
pub(crate) fn read(paths: &[std::path::PathBuf]) -> Result<String> {
    let mut texts = Vec::new();
    for p in paths {
        let t = std::fs::read_to_string(p)
            .map_err(|e| crate::error_text::file_error(p.display(), &e))?;
        texts.push((p.display().to_string(), t));
    }
    if let [(path, t)] = texts.as_slice() {
        let v = parse(t.as_bytes()).map_err(|_| shape(path))?;
        // the page's own list (samples with their transitions), unchanged: the same bytes as before
        if list(&v).is_some_and(|a| {
            !a.is_empty()
                && a.iter()
                    .all(|s| s.get("schema").is_none() && s.get("transitions").is_some())
        }) {
            return Ok(t.clone());
        }
        if v.get("schema").is_none() && list(&v).is_none() {
            return Err(shape(path));
        }
    }
    let mut o = Out::default();
    o.raw("[");
    let mut first = true;
    for (path, t) in &texts {
        let v = parse(t.as_bytes()).map_err(|_| shape(path))?;
        let docs: Vec<&Value> = match list(&v) {
            Some(a) => a.iter().collect(),
            None => vec![&v],
        };
        for d in docs {
            o.raw(if first { "" } else { "," });
            first = false;
            sample(&mut o, d, path)?;
        }
    }
    // `[]` (or files with no document) would be an empty table
    if first {
        return Err(shape(texts.first().map_or("", |t| t.0.as_str())));
    }
    o.raw("]");
    Ok(o.0)
}

/// What one sample of `read` says about its ion scale: the scan type and, per trace, the seconds one point accumulates ions.
pub(crate) struct SampleScale {
    pub scan_type: Option<String>,
    pub seconds: Vec<Option<f64>>,
    /// Per trace, what each scan has of that factor, when it holds for one fill time and the scans have others (`ion_scale.fill_ref_ms`).
    pub exposure: Vec<Option<Exposure>>,
    /// Trap scans for which `trace xic --ions` found no factor.
    pub uncounted: bool,
}

/// The exposure of a trace of `trace xic --ions` with `fill_ref_ms`: at each point with a signal, its `ions` over its cps at the factor.
fn exposure(t: &Value) -> Option<Exposure> {
    let s = t.get("evidence")?.get("ion_scale")?;
    s.get("fill_ref_ms")?;
    let factor = s.get("ions_per_cps")?.f64()?;
    let list = |k: &str| t.get(k).map_or(&[][..], Value::arr).iter();
    let mut e = Exposure::default();
    for (p, n) in list("points").zip(list("ions")) {
        let at = |k: usize| p.arr().get(k).and_then(Value::f64);
        if let (Some(x), Some(y), Some(n)) = (at(0), at(1).filter(|y| *y > 0.0), n.f64()) {
            e.rt.push(x);
            e.weight.push(n / (y * factor));
        }
    }
    Some(e)
}

/// Whether `trace xic --ions` looked for the factor of these trap scans and found none.
fn no_count(t: &Value) -> bool {
    let Some(e) = t.get("evidence") else {
        return false;
    };
    let kind = (e.get("ion_scale_choice")).and_then(|c| c.get("scan_type").and_then(Value::str));
    matches!(e.get("ion_scale"), Some(Value::Null))
        && kind
            .and_then(ScanKind::parse)
            .is_some_and(|k| matches!(k, ScanKind::Ems | ScanKind::Epi))
}

/// The ion scale each sample of `read(paths)` brings (the `ion_scale` that `trace xic --ions` writes in the evidence of every trace), in the same order.
/// The page's own list brings none: its samples answer with empty vectors.
pub(crate) fn scales(paths: &[std::path::PathBuf]) -> Result<Vec<SampleScale>> {
    let mut out = Vec::new();
    for p in paths {
        let path = p.display().to_string();
        let t = std::fs::read_to_string(p).map_err(|e| crate::error_text::file_error(&path, &e))?;
        let v = parse(t.as_bytes()).map_err(|_| shape(&path))?;
        let docs: Vec<&Value> = match list(&v) {
            Some(a) => a.iter().collect(),
            None => vec![&v],
        };
        for d in docs {
            let traces: Vec<&Value> = match d.get("schema").and_then(Value::str) {
                Some("trace-set/1") => d.get("traces").map_or(&[][..], Value::arr).iter().collect(),
                Some("trace/1") => vec![d],
                _ => Vec::new(),
            };
            let sc = |t: &Value| t.get("evidence").and_then(|e| e.get("ion_scale")).cloned();
            let seconds = traces
                .iter()
                .map(|t| sc(t).and_then(|s| s.get("ions_per_cps").and_then(Value::f64)))
                .collect();
            let scan_type = traces.iter().find_map(|t| {
                sc(t).and_then(|s| s.get("scan_type").and_then(Value::str).map(str::to_string))
            });
            let uncounted = traces.iter().any(|t| no_count(t));
            out.push(SampleScale {
                scan_type,
                seconds,
                exposure: traces.iter().map(|t| exposure(t)).collect(),
                uncounted,
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
#[path = "traces_in_tests.rs"]
mod tests;
