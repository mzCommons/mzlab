//! `peak table --rt-ref MZ@RT[:SPAN]`: the internal RT reference of the windows (`mzlab_core::manint_rtref`). Each sample's channel of the reference
//! ion gives its shift, its windows move by it, the table gains the last column `rt_shift_min` and `--json` the member `rt_ref` (the evidence of each
//! sample); one stderr line per sample says what the reference showed. The same core calls as `api/manint?rtref=` of the site and the app.

use mzlab_core::error::Result;
use mzlab_core::manint_rtref::{column_text, evidence_json, measure_all};
use mzlab_core::ri::Ladder;
use mzlab_core::rtref::Spec;

/// The value of the flag; a bad spec is a usage error (exit 2) worded by its key.
pub(super) fn flag(t: &str) -> std::result::Result<Spec, String> {
    Spec::parse(t).map_err(|e| {
        e.params
            .iter()
            .fold(format!("--rt-ref: {}", e.key), |a, (k, v)| {
                format!("{a} {k}={v}")
            })
    })
}

/// The evidence of every sample of `files`, its lines on `warn`.
pub(super) fn measure(files: &str, spec: Spec, warn: &mut String) -> Result<String> {
    let refs = measure_all(files, spec)?;
    for r in &refs {
        *warn += &format!("{}\n", r.shift.line(&r.file));
        if let Some(k) = r.shift.warning() {
            let text = crate::error_text::catalog_text(k).unwrap_or_default();
            *warn += &format!("warning: {}: {text} ({k})\n", r.file);
        }
    }
    if refs.iter().all(|r| r.channel.is_none()) {
        *warn += &format!(
            "hint: no sample has a channel within {} Da of m/z {}: the reference must be one of the channels (a SIM ion, a transition by its Q1, an XIC given with --traces)\n",
            mzlab_core::manint_rtref::MATCH_DA,
            spec.mz
        );
    }
    Ok(evidence_json(&refs))
}

/// The windows text moved by the reference of each sample, and the evidence (both unchanged without `--rt-ref`); the text is checked first.
pub(super) fn prepare(
    spec: Option<Spec>,
    files: &str,
    name: &str,
    text: String,
    warn: &mut String,
) -> Result<(String, Option<String>)> {
    let Some(spec) = spec else {
        return Ok((text, None));
    };
    mzlab_core::manint::windows_doc(name, &text, &[], None)?;
    let ev = measure(files, spec, warn)?;
    Ok((
        mzlab_core::manint_rtref::windows_text(&text, &ev)?,
        Some(ev),
    ))
}

/// The answer of the table without the ion scale: the CSV with the column, or its `--json` with the member.
pub(super) fn finish(
    csv: String,
    json: bool,
    ev: Option<&str>,
    ri: Option<&Ladder>,
) -> Result<String> {
    let csv = column(csv, ev, ri)?;
    Ok(if json {
        member(super::one::csv_to_json(&csv), ev)
    } else {
        csv
    })
}

/// The CSV with the columns `rt_shift_min` (`--rt-ref`) and `ri` (`--alkanes`), each only with its option.
pub(super) fn column(csv: String, ev: Option<&str>, ri: Option<&Ladder>) -> Result<String> {
    let csv = match ev {
        Some(e) => column_text(&csv, e)?,
        None => csv,
    };
    match ri {
        Some(l) => l.column_text(&csv),
        None => Ok(csv),
    }
}

/// The `--json` answer with the member `rt_ref` (unchanged without a reference).
pub(super) fn member(json: String, ev: Option<&str>) -> String {
    match ev {
        Some(e) => {
            let body = json.trim_end();
            format!("{},\"rt_ref\":{e}}}\n", &body[..body.len() - 1])
        }
        None => json,
    }
}
