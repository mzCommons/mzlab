//! The files of `export.fbmn_bundle@1`: what GNPS feature-based molecular networking (FBMN) takes as input, written from the feature table of the plan: the quantification table
//! (`row ID`, `row m/z`, `row retention time` and one `<file>.mzML Peak area` column per file), the MS/MS spectra as MGF (one per feature, `FEATURE_ID` and `SCANS` = the row ID) and, when
//! `features.group` ran, the supplementary pairs of ion identity networking (`ID1,ID2,EdgeType,Score,Annotation`). Bytes in, text out: `flow run` (`mzlab-cli`) and the browser module
//! `flowtab` (`mzlab-feat-wasm`) call the same function, so both write the same bytes. The step adds no identity and removes no row.
//! Formats: GNPS documentation, "Feature-based molecular networking with MZmine" and "Ion identity molecular networking" (the quantification table, `SCANS` = feature ID, the pairs file).

use crate::export::{fix, sig8};
use crate::store_read::{input_names, read_table};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, Out, Value};
use std::collections::HashMap;
use std::fmt::Write;

/// The warning when no spectrum of the MGF belongs to a row of the table: GNPS cannot network a file without spectra.
pub const WARN_NO_SPECTRA: &str = "warn.flow.fbmn.noSpectra";
/// The warning when an edge could not be written as it is (a score the pairs file needs, or a row that is not in the table).
pub const WARN_EDGES: &str = "warn.flow.fbmn.edges";
/// The warning when a record of the MGF never ended (or began inside another): it is dropped and the others stay.
pub const WARN_MGF: &str = "warn.flow.fbmn.mgf";
const PAIRS_HEADER: &str = "ID1,ID2,EdgeType,Score,Annotation\n";

/// The three files and the counts behind them.
pub struct Made {
    pub quant: String,
    pub mgf: String,
    pub pairs: String,
    pub warnings: Vec<&'static str>,
    /// Rows with a spectrum, spectra left out (no row of the table, or a second one of a row), edges written.
    pub with_spectrum: usize,
    pub spectra_left_out: usize,
    pub edges: usize,
}

/// One MGF record kept for a row: the precursor intensity that decides which one stays, and its lines.
struct Kept {
    intensity: f64,
    lines: Vec<String>,
}

/// A text field of a CSV: quoted when it holds a comma, a quote or a line break.
fn cell(s: &str) -> String {
    let s = &*mzlab_core::csv_safe::safe_cell(s);
    let s: String = s
        .chars()
        .map(|c| if matches!(c, '\r' | '\n') { ' ' } else { c })
        .collect();
    if s.contains([',', '"']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

fn stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |p| p.0)
}

/// The quantification table. An empty cell would be read as a missing value by GNPS, so a file with no peak has 0.
fn quant_text(table: &[u8], ids: &mut Vec<u32>) -> Result<String> {
    let (t, meta) = read_table(table)?;
    let names = input_names(&meta);
    let mut out = String::from("row ID,row m/z,row retention time");
    for k in 0..t.n_files {
        let n = names
            .get(k)
            .map_or(format!("file{}", k + 1), |n| stem(n).to_string());
        let _ = write!(out, ",{}", cell(&format!("{n}.mzML Peak area")));
    }
    out.push('\n');
    for r in 0..t.len() {
        ids.push(t.id(r));
        let _ = write!(out, "{},{},{}", t.id(r), fix(t.mz[r], 5), fix(t.rt[r], 4));
        for k in 0..t.n_files {
            match crate::norm::measured(&t, r, k) {
                Some(a) => {
                    out.push(',');
                    out.push_str(&sig8(a));
                }
                None => out.push_str(",0"),
            }
        }
        out.push('\n');
    }
    Ok(out)
}

/// The value of `KEY=` in a header line of a record.
fn header<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.strip_prefix(key)?.strip_prefix('=')
}

/// The precursor intensity of a record: `PRECURSOR_INTENSITY`, or the second number of `PEPMASS` (an MGF of an earlier version or of another program).
fn precursor_intensity(lines: &[String]) -> f64 {
    let of = |key: &str, n: usize| {
        let v = lines.iter().find_map(|l| header(l, key))?;
        v.split_whitespace().nth(n)?.parse::<f64>().ok()
    };
    of("PRECURSOR_INTENSITY", 0)
        .or_else(|| of("PEPMASS", 1))
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
}

/// The spectra: one record per row of the table, the most intense precursor when a row has several (the first on a tie), written in the order of the table.
/// Returns the MGF text, how many rows have a spectrum, how many records were left out and how many of them never ended.
fn mgf_text(mgf: &[u8], ids: &[u32]) -> (String, usize, usize, usize) {
    let known: HashMap<u32, usize> = ids.iter().enumerate().map(|(k, &i)| (i, k)).collect();
    let mut best: Vec<Option<Kept>> = (0..ids.len()).map(|_| None).collect();
    let (mut left_out, mut in_record, mut damaged) = (0usize, false, 0usize);
    let mut lines: Vec<String> = Vec::new();
    for line in String::from_utf8_lossy(mgf).lines() {
        let line = line.trim_end();
        if line == "BEGIN IONS" {
            // a record that never ended is dropped and counted
            damaged += usize::from(in_record);
            in_record = true;
            lines.clear();
        } else if line == "END IONS" && in_record {
            in_record = false;
            let id = lines
                .iter()
                .find_map(|l| header(l, "FEATURE_ID"))
                .and_then(|v| v.trim().parse::<u32>().ok());
            let intensity = precursor_intensity(&lines);
            match id.and_then(|i| known.get(&i).map(|&k| (i, k))) {
                Some((i, k)) => {
                    let mut rec = vec!["BEGIN IONS".to_string()];
                    // `SCANS` is the key GNPS joins on: the row ID, whatever scan the spectrum came from
                    let mut written = false;
                    for l in lines.iter().filter(|l| header(l, "SCANS").is_none()) {
                        // the m/z alone: mzmine and MS-DIAL lose the precursor of a `PEPMASS` with two numbers
                        match header(l, "PEPMASS").and_then(|v| v.split_whitespace().next()) {
                            Some(mz) => rec.push(format!("PEPMASS={mz}")),
                            None => rec.push(l.clone()),
                        }
                        if header(l, "MSLEVEL").is_some() && !written {
                            rec.push(format!("SCANS={i}"));
                            written = true;
                        }
                    }
                    if !written {
                        rec.insert(1, format!("SCANS={i}"));
                    }
                    rec.push("END IONS".to_string());
                    match &best[k] {
                        Some(b) if b.intensity >= intensity => left_out += 1,
                        old => {
                            left_out += usize::from(old.is_some());
                            best[k] = Some(Kept {
                                intensity,
                                lines: rec,
                            });
                        }
                    }
                }
                None => left_out += 1,
            }
        } else if in_record {
            lines.push(line.to_string());
        }
    }
    damaged += usize::from(in_record);
    left_out += damaged;
    let mut out = String::new();
    let mut n = 0;
    for rec in best.into_iter().flatten() {
        n += 1;
        for l in rec.lines {
            out.push_str(&l);
            out.push('\n');
        }
    }
    (out, n, left_out, damaged)
}

/// The pairs file of `ionnet/1` (the edges with the column names GNPS reads). GNPS wants a number in `Score`: an edge that proves nothing by a score (`null`) is written 0.
/// Returns the text, the edges written and whether one needed a change.
fn pairs_text(groups: &[u8], ids: &[u32]) -> Result<(String, usize, bool)> {
    let v = json::parse(groups).map_err(|_| Error::new("err.flow.fbmn.groups"))?;
    let Some(Value::Arr(edges)) = v.get("edges") else {
        return Err(Error::new("err.flow.fbmn.groups"));
    };
    let known: std::collections::HashSet<u32> = ids.iter().copied().collect();
    let (mut out, mut n, mut changed) = (String::from(PAIRS_HEADER), 0usize, false);
    for e in edges {
        // a row ID is a whole number: 1.9 is not row 1
        let id = |k: &str| {
            e.get(k)
                .and_then(Value::f64)
                .filter(|x| x.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(x))
                .map(|x| x as u32)
        };
        let (Some(a), Some(b)) = (id("ID1"), id("ID2")) else {
            changed = true;
            continue;
        };
        if !known.contains(&a) || !known.contains(&b) {
            changed = true;
            continue;
        }
        let score = match e
            .get("Score")
            .and_then(Value::f64)
            .filter(|s| s.is_finite())
        {
            Some(s) => fix(s, 4),
            None => {
                changed = true;
                "0".to_string()
            }
        };
        let kind = e.get("EdgeType").and_then(Value::str).unwrap_or("");
        let note = e.get("Annotation").and_then(Value::str).unwrap_or("");
        let _ = writeln!(out, "{a},{b},{},{score},{}", cell(kind), cell(note));
        n += 1;
    }
    Ok((out, n, changed))
}

/// The three files for `table` (the bytes of a `.mzfeat`), the MGF of `spectra.ms2` made with that table, and the `ionnet/1` text of `features.group` when the plan has one.
pub fn bundle(table: &[u8], mgf: &[u8], groups: Option<&[u8]>) -> Result<Made> {
    let mut ids = Vec::new();
    let quant = quant_text(table, &mut ids)?;
    let (mgf, with_spectrum, spectra_left_out, damaged) = mgf_text(mgf, &ids);
    let (pairs, edges, changed) = match groups {
        Some(g) => pairs_text(g, &ids)?,
        None => (PAIRS_HEADER.to_string(), 0, false),
    };
    let mut warnings = Vec::new();
    if with_spectrum == 0 {
        warnings.push(WARN_NO_SPECTRA);
    }
    if damaged > 0 {
        warnings.push(WARN_MGF);
    }
    if changed {
        warnings.push(WARN_EDGES);
    }
    Ok(Made {
        quant,
        mgf,
        pairs,
        warnings,
        with_spectrum,
        spectra_left_out,
        edges,
    })
}

/// The files as one JSON text for the page: `{"quant","mgf","pairs","warnings"}`. An empty `groups` means the plan has none.
pub fn bundle_json(table: &[u8], mgf: &[u8], groups: &[u8]) -> Result<String> {
    let m = bundle(table, mgf, (!groups.is_empty()).then_some(groups))?;
    let mut o = Out::default();
    o.raw("{\"quant\":").str(&m.quant);
    o.raw(",\"mgf\":").str(&m.mgf);
    o.raw(",\"pairs\":").str(&m.pairs);
    o.raw(",\"warnings\":[");
    for (k, w) in m.warnings.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" }).str(w);
    }
    o.raw("]}");
    Ok(o.0)
}

#[cfg(test)]
#[path = "flow_fbmn_tests.rs"]
mod tests;
