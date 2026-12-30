//! The texts of `table.stats@1` (`stat/1`: Welch, ANOVA, BH), `table.pca@1` (the answer of the PCA engine `api/stat/pca`) and `table.kmd@1` (Kendrick mass defect
//! and series). Bytes in, text out: `flow run` (`mzlab-cli`) and the browser module `flowtab` (`mzlab-feat-wasm`) both call them, so they write the same bytes.
//! Columns are matched to the samples file by SHA-256, else by name (`samples::columns`).

use crate::aligned::{Aligned, CELL_NA};
use crate::samples::{columns, inputs_in, samples_of, taken_by_name, with_by_name, Sample};
use crate::stat::{
    compare, comparisons_from_design, fold_reinjections, kmd_json, layout_with, leave_unscaled,
    mixed_times, pca_json, reinjection_bases, sample_injections, write_stats, StatsOpts, Warning,
};
use crate::store::{origin_from_meta, read_table};
use crate::value_state::{area_states, cell_state, counts, unscaled_files};
use mzlab_core::design;
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::states;
use mzlab_core::json::{parse, Out, Value};
use mzlab_core::samples::Injection;

fn number(params: &[(String, Value)], name: &str) -> Option<f64> {
    let found = params.iter().find(|(k, _)| k == name);
    found.and_then(|(_, v)| v.f64())
}

fn text(params: &[(String, Value)], name: &str) -> Option<String> {
    let found = params.iter().find(|(k, _)| k == name);
    found.and_then(|(_, v)| v.str()).map(String::from)
}

/// The states `table.stats` accepts: the `states` parameter, else every state a cell can have (the areas of all cells, as before the parameter).
fn accepted_states(params: &[(String, Value)]) -> Result<u8> {
    match text(params, "states") {
        None => Ok(states::accepted("table.stats", &[])),
        Some(list) => states::parse(&list).map_err(|w| {
            Error::new("error.stats.param")
                .with("name", "states")
                .with("value", w)
        }),
    }
}

/// The `reinjections` parameter: `leave_out` (default; a re-injection is not a replicate) or `mean` (one value per sample: the mean of its injections).
fn reinjections_mean(params: &[(String, Value)]) -> Result<bool> {
    match text(params, "reinjections").as_deref() {
        None | Some("leave_out") => Ok(false),
        Some("mean") => Ok(true),
        Some(w) => Err(Error::new("error.stats.param")
            .with("name", "reinjections")
            .with("value", w)),
    }
}

/// `unscaled_files` of the samples: with `mean` a sample keeps its place when one of its injections has areas (`bases`, `reinjection_bases`).
fn unscaled_samples(files: &[bool], bases: &[Option<usize>], mean: bool) -> Vec<bool> {
    let again = |b: usize| (0..files.len()).filter(move |&i| mean && bases[i] == Some(b));
    (0..files.len())
        .map(|b| files[b] && again(b).all(|i| files[i]))
        .collect()
}

/// The `stat/1` text of the comparisons of `design` on `table`.
pub fn stats_text(
    params: &[(String, Value)],
    table: &[u8],
    samples: &[u8],
    design: &[u8],
) -> Result<String> {
    let (t, meta) = read_table(table)?;
    let inputs = inputs_in(origin_from_meta(&meta), samples);
    if inputs.len() != t.n_files {
        return Err(Error::new("error.badStatInput"));
    }
    let cols = columns(&inputs, &samples_of(samples)?)?;
    let design = design::from_json(design)?;
    let mean = reinjections_mean(params)?;
    let mut lay = layout_with(&cols, &design, mean);
    let bases = reinjection_bases(&cols);
    let pairs = comparisons_from_design(&design, &lay)?;
    let accepted = accepted_states(params)?;
    let unscaled = unscaled_files(&t);
    // a cell whose state is not accepted is a missing area (0), the way an absent cell is; one that was never measured or has no factor is not available (NaN)
    let matrix: Vec<Vec<f64>> = (0..t.len())
        .map(|r| {
            let mut row: Vec<f64> = (r * t.n_files..(r + 1) * t.n_files)
                .map(|c| {
                    if unscaled[c % t.n_files] || t.state[c] == CELL_NA {
                        f64::NAN
                    } else if states::has(accepted, cell_state(t.state[c], false)) {
                        t.area[c]
                    } else {
                        0.0
                    }
                })
                .collect();
            if mean {
                fold_reinjections(&mut row, &bases);
            }
            row
        })
        .collect();
    let defaults = StatsOpts::default();
    let opts = StatsOpts {
        pseudo: number(params, "pseudocount"),
        floor: number(params, "floor").unwrap_or(defaults.floor),
    };
    let left = leave_unscaled(&mut lay, &unscaled_samples(&unscaled, &bases, mean));
    let mut out = compare(&matrix, &lay, &pairs, &opts)?;
    for (group, n) in left.into_iter().enumerate().filter(|(_, n)| *n > 0) {
        out.warnings.push(Warning {
            code: "unscaledLeftOut",
            group,
            n,
        });
    }
    out.warnings.extend(mixed_times(&cols, &lay));
    let text = write_stats(&out, &lay);
    Ok(with_by_name(text, &taken_by_name(&inputs, &cols)))
}

/// The `warn.*` keys a `stat/1` text earns: `warn.stats.nothingCompared` when it holds no comparison (a design with one unnamed group, no factor column set),
/// the step still `ok`. `flow run` and the browser (`flow_stats_warnings`) both call this, so the record says the same on both.
pub fn stats_warnings(text: &str) -> Vec<String> {
    let none = parse(text.as_bytes())
        .ok()
        .and_then(|d| d.get("comparisons").map(|c| c.arr().is_empty()));
    match none {
        Some(true) => vec!["warn.stats.nothingCompared".to_string()],
        _ => Vec::new(),
    }
}

/// The role the page gives a file (`qaqc.js`, `FROM_SAMPLES`); a file the samples do not know is a sample.
fn page_role(kind: &str) -> &'static str {
    match kind {
        "blank" => "blank",
        "dark" => "dark",
        "qc" => "qc",
        "std" | "calibration" => "standard",
        _ => "sample",
    }
}

/// The replicate group of a file: the files of the same role, condition, time and concentration; a file with none of the last three is alone.
fn group_of(s: &Sample, role: &str) -> String {
    if s.time_min.is_none() && s.conc.is_none() && s.group.is_empty() {
        return format!("#{}", s.file);
    }
    let time = s.time_min.map(|t| t.to_string()).unwrap_or_default();
    let conc = s.conc.map(|c| c.to_string()).unwrap_or_default();
    let unit = match (s.conc, &s.unit) {
        (Some(_), Some(u)) => format!("|{u}"),
        (Some(_), None) => "|".to_string(),
        _ => String::new(),
    };
    // written only when there is one, so a series without conditions keeps its names
    let condition = match s.group.as_str() {
        "" => String::new(),
        g => format!("|{g}"),
    };
    format!("{role}|{time}|{conc}{unit}{condition}")
}

/// The engine's error text (`{error, error_key, params}`) as a keyed error.
fn engine_error(body: &str) -> Error {
    let doc = parse(body.as_bytes()).ok();
    let key = doc.as_ref().and_then(|d| d.get("error_key")?.str());
    let known = [
        "err.stat.pca.few",
        "err.stat.pca.nofeatures",
        "err.stat.pca.param",
        "err.stat.blank.param",
    ];
    let key = known.into_iter().find(|k| Some(*k) == key);
    Error::new(key.unwrap_or("error.badStatInput")).with("detail", body)
}

/// The areas the PCA reads, features by files, and how many features it cannot use: a file of the PCA has no factor for them (the row is 0, so the presence
/// filter drops it). A cell in a state left out, absent or never measured is 0: the engine imputes and counts it. `bases` folds the re-injections.
fn pca_matrix(
    t: &Aligned,
    mask: Option<u8>,
    roles: &[&str],
    bases: Option<&Vec<Option<usize>>>,
) -> (Vec<Vec<f64>>, i64) {
    let used = |f: usize| !matches!(roles[f], "reinjection" | "unscaled");
    let mut partial = 0;
    let rows = (0..t.len()).map(|r| {
        let mut row: Vec<f64> = (r * t.n_files..(r + 1) * t.n_files)
            .map(|c| {
                let (a, state) = (t.area[c], t.state[c]);
                if !counts(mask, state) || state == CELL_NA || a <= 0.0 {
                    0.0
                } else {
                    a
                }
            })
            .collect();
        if let Some(b) = bases {
            fold_reinjections(&mut row, b);
        }
        if row.iter().enumerate().any(|(f, a)| used(f) && a.is_nan()) {
            partial += 1;
            row.fill(0.0);
        }
        row.iter_mut()
            .filter(|a| !a.is_finite())
            .for_each(|a| *a = 0.0);
        row
    });
    (rows.collect(), partial)
}

/// Adds the files and the number of features left out for a missing factor to the answer of the engine, when there are any.
fn name_unscaled(mut text: String, unscaled: &[bool], features: i64) -> String {
    if features == 0 && !unscaled.contains(&true) {
        return text;
    }
    text.pop();
    let mut o = Out::default();
    o.raw(",\"unscaled\":[");
    for (i, f) in (0..unscaled.len()).filter(|&f| unscaled[f]).enumerate() {
        o.raw(if i > 0 { "," } else { "" }).int(f as i64);
    }
    o.raw("],\"unscaled_features\":").int(features).raw("}");
    text.push_str(&o.0);
    text
}

/// The answer of the PCA engine for the areas of `table` and the roles of `samples`. A file with no area to read is left out and a feature with no area in
/// some of the others is not used; both are named (`unscaled`, `unscaled_features`) when there are any.
pub fn pca_text(params: &[(String, Value)], table: &[u8], samples: &[u8]) -> Result<String> {
    let (t, meta) = read_table(table)?;
    let inputs = inputs_in(origin_from_meta(&meta), samples);
    if inputs.len() != t.n_files {
        return Err(Error::new("error.badStatInput"));
    }
    let cols = columns(&inputs, &samples_of(samples)?)?;
    let mean = reinjections_mean(params)?;
    let bases = reinjection_bases(&cols);
    // a re-injection is no sample of its own: left out, or folded into its first injection (`mean`)
    let unscaled = unscaled_samples(&unscaled_files(&t), &bases, mean);
    let roles: Vec<&str> = cols
        .iter()
        .zip(sample_injections(&cols))
        .zip(&unscaled)
        .map(|((s, i), u)| match (i, u) {
            (Injection::Again(_) | Injection::Untied, _) => "reinjection",
            (_, true) => "unscaled",
            _ => page_role(&s.kind),
        })
        .collect();
    let mask = area_states(params).map_err(|w| {
        Error::new("error.stats.param")
            .with("name", "states")
            .with("value", w)
    })?;
    let (matrix, partial) = pca_matrix(&t, mask, &roles, mean.then_some(&bases));
    let mut o = Out::default();
    o.raw("{\"matrix\":[");
    for (r, row) in matrix.iter().enumerate() {
        o.raw(if r > 0 { "," } else { "" }).floats(row);
    }
    o.raw("],\"roles\":[");
    for (i, r) in roles.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(r);
    }
    o.raw("],\"groups\":[");
    for (i, (s, r)) in cols.iter().zip(&roles).enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(&group_of(s, r));
    }
    o.raw("]");
    for k in [
        "factor",
        "min_detect",
        "min_intensity",
        "min_samples",
        "ncomp",
    ] {
        if let Some(v) = number(params, k) {
            o.raw(",").str(k).raw(":").num(v);
        }
    }
    for k in ["stat", "transform", "scaling"] {
        if let Some(v) = text(params, k) {
            o.raw(",").str(k).raw(":").str(&v);
        }
    }
    o.raw("}");
    let text = pca_json(o.0.as_bytes()).map_err(|e| engine_error(&e))?;
    let text = name_unscaled(text, &unscaled, partial);
    Ok(with_by_name(text, &taken_by_name(&inputs, &cols)))
}

/// The `kmd` text of the rows of `table` under the parameters of the job (`unit`, `charge`, `tol_mda`, `min_members`).
pub fn kmd_text(params: &[(String, Value)], table: &[u8]) -> Result<String> {
    let (t, _) = read_table(table)?;
    let mut o = Out::default();
    o.raw("{\"features\":[");
    for (i, (mz, rt)) in t.mz.iter().zip(&t.rt).enumerate() {
        o.raw(if i > 0 { "," } else { "" }).raw("{\"mz\":").num(*mz);
        o.raw(",\"rt\":").num(*rt).raw("}");
    }
    o.raw("]");
    for (k, key) in [
        ("tol_mda", "tolMDa"),
        ("min_members", "minMembers"),
        ("charge", "charge"),
    ] {
        let found = params.iter().find(|(n, _)| n == k);
        if let Some(v) = found.and_then(|(_, v)| v.f64()) {
            o.raw(",\"").raw(key).raw("\":").num(v);
        }
    }
    let unit = params.iter().find(|(n, _)| n == "unit");
    if let Some(u) = unit.and_then(|(_, v)| v.str()) {
        o.raw(",\"unit\":").str(u);
    }
    o.raw("}");
    kmd_json(o.0.as_bytes())
}
