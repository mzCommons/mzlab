//! `--background SPEC` of `trace xic`, `trace chrom` and `peak table`: the background correction of a chromatogram trace of the Data view
//! (`mzlab_core::trace_fondo`, the function the site calls through wasm). The parameters (defaults filled in) and the levels it found are logged.
use mzlab_core::error::{Error, Result};
use mzlab_core::trace_fondo::Fondo;
use mzlab_core::trace_fondo_spec::{correct_samples, parse_spec};

/// The SPEC after `--background`.
pub fn parse(it: &mut impl Iterator<Item = String>) -> std::result::Result<Fondo, String> {
    parse_spec(&it.next().ok_or(
        "--background needs a SPEC (auto | poly | arpls | mean:A-B | median:A-B | line:A-B,C-D)",
    )?)
}

/// `--background` of a trace command: the correction, or none. It cannot go with `--ions` (the ion scale is of the raw intensities).
pub fn flag(p: &crate::extract::Parsed, ions: bool) -> std::result::Result<Option<Fondo>, String> {
    let bg = p.get("--background").map(parse_spec).transpose()?;
    if bg.is_some() && ions {
        return Err(
            "--background changes the intensities, --ions scales the raw ones: use one".into(),
        );
    }
    Ok(bg)
}

fn usage(m: String) -> Error {
    Error::new("err.cli.usage").with("message", m)
}

/// The list of samples with the background taken off every trace (unchanged without a SPEC); one `background:` line per trace goes to `warn`.
pub fn correct(files: String, fo: Option<&Fondo>, warn: &mut String) -> Result<String> {
    let Some(fo) = fo else { return Ok(files) };
    let (text, log) = correct_samples(&files, fo).map_err(usage)?;
    *warn += &format!(
        "background: {}\n",
        mzlab_core::trace_fondo_spec::params_json(fo)
    );
    for l in log {
        *warn += &format!("background: {l}\n");
    }
    Ok(text)
}

/// One trace answer (`trace xic`, `trace chrom`) with the background taken off its whole run (before any `--rt` cut, as the page does):
/// its points are the corrected values, `evidence.background` holds the parameters and what was found, and a line goes to `note`.
pub(crate) fn answer(
    mut a: crate::trace_cmd::Answer,
    fo: Option<&Fondo>,
    id: &str,
    note: &mut String,
) -> Result<crate::trace_cmd::Answer> {
    use mzlab_core::json::Out;
    use mzlab_core::trace_fondo::apply;
    let Some(fo) = fo else { return Ok(a) };
    if a.schema == "uvband/1" {
        return Err(usage(
            "--background does not apply to uv:auto (a band, not a trace)".into(),
        ));
    }
    let bad = || Error::new("error.badIndex");
    let col = |k| -> Result<Vec<f64>> {
        let t = crate::extract::tokens(&a.text, k).ok_or_else(bad)?;
        t.iter()
            .map(|v| v.trim().parse().map_err(|_| bad()))
            .collect()
    };
    let (x, y) = (col("rt").or_else(|_| col("t"))?, col("y")?);
    let params = mzlab_core::trace_fondo_spec::params_json(fo);
    let Some(c) = apply(&x, &y, fo) else {
        *note += &format!("background: {id}: no background applied (trace too short), left raw\n");
        a.evidence += &format!(",\"background\":{{\"params\":{params},\"applied\":false}}");
        return Ok(a);
    };
    let mut o = Out::default();
    o.raw("{\"rt\":")
        .floats(&x)
        .raw(",\"y\":")
        .floats(&c.y)
        .raw("}");
    let found = match (c.baseline, c.levels) {
        (Some((lo, hi)), _) => {
            format!(
                "\"baseline_min\":{},\"baseline_max\":{}",
                crate::extract::jnum(lo),
                crate::extract::jnum(hi)
            )
        }
        (_, Some((l, l2))) => format!(
            "\"level\":{},\"level2\":{}",
            crate::extract::jnum(l),
            l2.map_or("null".to_string(), crate::extract::jnum)
        ),
        _ => String::new(),
    };
    a.evidence += &format!(",\"background\":{{\"params\":{params},\"applied\":true,{found}}}");
    *note += &format!("background: {id}: {params} {found}\n");
    a.text = o.0;
    Ok(a)
}

#[cfg(test)]
#[path = "background_flag_tests.rs"]
mod tests;
