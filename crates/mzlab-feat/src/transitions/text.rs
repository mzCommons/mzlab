//! The texts of `chrom.transitions@3`: for each sample and each row of the table, the chromatogram of the row (unit resolution: Q1 and Q3 within `mz_tol`,
//! the same polarity) integrated inside RT ± window (`peaks`, long; `table`, one row per transition with the area and apex RT of each sample), or, for the
//! rows without an RT, the candidate peaks of their channel over all samples sorted by area (`candidates`). Isobaric rows share their candidates: which
//! peak is which isomer is left to the user.

use crate::flow_src::{Data, Source};
use mzlab_core::baseline::Baseline;
use mzlab_core::csv_out::csv_cell;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;
use mzlab_core::mzml_estimate;

use super::table::{parse, Row};
use super::traces::{channels_of, Channel};
use super::whole::once;
use crate::sortc::SortC;
use mzlab_core::peak1d::{self, find_peak_basis, Found, SnrBasis};
use mzlab_core::shape_gates::{Check, ShapeGates};

/// What the step writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Peaks,
    Table,
    Candidates,
}

/// The parameters of the step (the defaults of its descriptor).
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub output: Output,
    pub mz_tol: f64,
    pub rt_window: f64,
    pub snr_min: f64,
    pub smooth: usize,
    pub min_points: usize,
    pub max_candidates: usize,
    pub group_rt: f64,
    /// What the areas are measured from: `Zero` (the default) or `Edges` (the line between the edges of the peak, what `@1` plans keep).
    pub baseline: Baseline,
    /// The trace the noise of the S/N is read on: `Raw` (the default) or `Smoothed` (the former reading).
    pub snr_basis: SnrBasis,
    /// The optional shape gates (`gates.rs`), all off by default: a peak that misses one is `bad_shape` (`forced`).
    pub gates: ShapeGates,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            output: Output::Peaks,
            mz_tol: 0.5,
            rt_window: 0.3,
            snr_min: 3.0,
            smooth: 3,
            min_points: 3,
            max_candidates: 5,
            group_rt: 0.1,
            baseline: mzlab_core::baseline::DEFAULT,
            snr_basis: SnrBasis::Raw,
            gates: ShapeGates::default(),
        }
    }
}

impl Settings {
    /// The settings of the parameters of a job; an absent one keeps its default.
    pub fn of(params: &[(String, Value)]) -> Settings {
        let d = Settings::default();
        let get = |k: &str| params.iter().find(|(n, _)| n == k).map(|(_, v)| v);
        let num = |k: &str, v: f64| get(k).and_then(Value::f64).unwrap_or(v);
        let count = |k: &str, v: usize| num(k, v as f64).max(0.0) as usize;
        let output = match get("output").and_then(Value::str) {
            Some("table") => Output::Table,
            Some("candidates") => Output::Candidates,
            _ => Output::Peaks,
        };
        Settings {
            output,
            mz_tol: num("mz_tol", d.mz_tol),
            rt_window: num("rt_window", d.rt_window),
            snr_min: num("snr_min", d.snr_min),
            smooth: count("smooth", d.smooth),
            min_points: count("min_points", d.min_points),
            max_candidates: count("max_candidates", d.max_candidates),
            group_rt: num("group_rt", d.group_rt),
            baseline: match get("baseline").and_then(Value::str) {
                Some("edges") => Baseline::Edges,
                Some("zero") => Baseline::Zero,
                _ => d.baseline,
            },
            snr_basis: get("snr_basis")
                .and_then(Value::str)
                .and_then(SnrBasis::parse)
                .unwrap_or(d.snr_basis),
            gates: super::gates::of(params).unwrap_or_default(),
        }
    }
}

/// The channel of `row` in a sample: Q1 (and Q3, or none for a SIM row) within `tol` and the same polarity (a channel that writes none matches); the
/// nearest when several do; on a tie the one recorded at the RT of the row (a method with time segments repeats a transition), then the first of the file.
fn channel_of<'a>(row: &Row, ch: &'a [Channel], tol: f64) -> Option<&'a Channel> {
    let off = |c: &Channel| -> Option<(f64, bool)> {
        let d1 = (c.q1 - row.q1).abs();
        let d3 = match (row.q3, c.q3) {
            (None, None) => 0.0,
            (Some(a), Some(b)) => (a - b).abs(),
            _ => return None,
        };
        let pol = c.polarity.is_none_or(|p| p == row.polarity);
        let misses = row.rt.is_some_and(
            |rt| !matches!((c.t.first(), c.t.last()), (Some(a), Some(b)) if *a <= rt && rt <= *b),
        );
        (pol && d1 <= tol && d3 <= tol).then_some((d1 + d3, misses))
    };
    let mut best: Option<((f64, bool), &Channel)> = None;
    for c in ch {
        if let Some(d) = off(c).filter(|d| best.is_none_or(|(b, _)| *d < b)) {
            best = Some((d, c));
        }
    }
    best.map(|(_, c)| c)
}

/// The peak of one row in one sample and what it is: `ok`, `edge` (the apex is the first or last point of the window), `no_peak` (none, or under the S/N or
/// the points asked), `no_trace` (no channel), `no_rt` (the row has no RT: see the candidates), `bad_shape` (a peak that missed a shape gate).
struct Cell {
    found: Option<Found>,
    flag: &'static str,
    /// The part of the trace under the baseline (counts x s) when it is not `Edges`.
    below: Option<f64>,
    /// The shape gates of the peak (empty while they are off).
    checks: Vec<Check>,
}

impl Cell {
    fn counted(&self) -> Option<&Found> {
        self.found
            .as_ref()
            .filter(|_| matches!(self.flag, "ok" | "edge"))
    }
}

/// The peak of a row in its channel with the limits this sample alone gives it; `None` without a channel or an RT.
fn search(row: &Row, c: Option<&Channel>, s: &Settings) -> Option<Found> {
    let (c, rt) = (c?, row.rt?);
    let w = row.rt_window.unwrap_or(s.rt_window);
    let mut f = find_peak_basis(&c.t, &c.y, Some(rt), w, s.smooth, s.min_points, s.snr_basis)?;
    let all = peak1d::auto(&c.t, &c.y);
    peak1d::whole(&c.t, &c.y, &all, (rt - w, rt + w), (w, s.smooth), &mut f);
    Some(f)
}

/// The cells of one row, one for each sample: the peaks are searched one by one, then the samples agree on the valleys between touching peaks.
fn row_of(row: &Row, chans: &[Option<&Channel>], s: &Settings) -> Vec<Cell> {
    let mut found: Vec<Option<Found>> = chans.iter().map(|c| search(row, *c, s)).collect();
    let mut peaks: Vec<(&Channel, &mut Found)> = (chans.iter().zip(&mut found))
        .filter_map(|(c, f)| Some(((*c)?, f.as_mut()?)))
        .filter(|(c, f)| f.ok && f.snr >= s.snr_min && !at_edge(row, c, f, s))
        .collect();
    let w = row.rt_window.unwrap_or(s.rt_window);
    super::agree::agree(&mut peaks, (w, s.smooth));
    (chans.iter().zip(found))
        .map(|(c, f)| cell(row, *c, f, s))
        .collect()
}

/// Whether the apex is the first or the last point of the window of the row: the flank of a peak outside it.
fn at_edge(row: &Row, c: &Channel, f: &Found, s: &Settings) -> bool {
    let (Some(rt), w) = (row.rt, row.rt_window.unwrap_or(s.rt_window)) else {
        return false;
    };
    // the same comparison as the search of the apex: |t - rt| <= w rounds the ends another way
    let mut inside = (c.t.iter()).filter(|t| **t >= rt - w && **t <= rt + w);
    let ends = [inside.clone().next(), inside.clone().next_back()];
    inside.nth(2).is_some() && ends.contains(&Some(&f.apex_rt))
}

fn cell(row: &Row, c: Option<&Channel>, mut found: Option<Found>, s: &Settings) -> Cell {
    let Some(c) = c.filter(|_| row.rt.is_some()) else {
        let flag = if c.is_none() { "no_trace" } else { "no_rt" };
        return Cell {
            found: None,
            flag,
            below: None,
            checks: Vec::new(),
        };
    };
    let below = found.as_mut().and_then(|f| measured(c, f, s.baseline));
    let checks = found
        .as_ref()
        .map_or(Vec::new(), |f| super::gates::checks(&s.gates, c, f));
    let flag = match &found {
        None => "no_peak",
        Some(f) if !f.ok || f.snr < s.snr_min => "no_peak",
        Some(f) => {
            if checks.iter().any(|c| !c.pass) {
                "bad_shape"
            } else if at_edge(row, c, f, s) {
                "edge"
            } else {
                "ok"
            }
        }
    };
    Cell {
        found,
        flag,
        below,
        checks,
    }
}

/// A peak's area measured against `base` in place of the one `find_peak` gives; the part under the line, `None` for `Edges`.
fn measured(c: &Channel, f: &mut Found, base: Baseline) -> Option<f64> {
    let (area, below) = peak1d::area_against(&c.t, &c.y, f, base)?;
    f.area = area;
    Some(below)
}

/// The parts of one jagged peak that `peak1d::peaks` may give for each candidate asked, before `whole::once` joins them.
const PARTS: usize = 10;

/// Up to `s.max_candidates` peaks of a channel, highest first (`peak1d::peaks`), each one whole and once.
fn candidates(c: &Channel, s: &Settings) -> Vec<Found> {
    let mut v = peak1d::peaks_basis(
        &c.t,
        &c.y,
        s.smooth,
        s.min_points,
        s.snr_min,
        s.max_candidates.saturating_mul(PARTS),
        s.snr_basis,
    );
    let auto = peak1d::auto(&c.t, &c.y);
    let all = (f64::NEG_INFINITY, f64::INFINITY);
    v.iter_mut().for_each(|f| {
        peak1d::whole(&c.t, &c.y, &auto, all, (s.rt_window, s.smooth), f);
        measured(c, f, s.baseline);
    });
    once(v, s.max_candidates)
}

/// The trailing column that states the baseline of the areas, in every output and for every mode, so a result always says what it was measured from.
const BASE_HEAD: &str = ",baseline";

fn base_cell(s: &Settings) -> String {
    format!(",{}", s.baseline.name())
}

fn opt(v: Option<f64>, digits: usize) -> String {
    v.map_or(String::new(), |x| format!("{x:.digits$}"))
}

/// The columns that describe a row in every output.
fn row_cells(r: &Row) -> String {
    let pol = if r.polarity < 0 { "-" } else { "+" };
    format!(
        "{},{},{:.4},{},{pol},{},{}",
        csv_cell(&r.name, ','),
        csv_cell(&r.isomer_group, ','),
        r.q1,
        opt(r.q3, 4),
        opt(r.rt, 3),
        opt(r.rt_window, 3)
    )
}

const ROW_HEAD: &str = "name,isomer_group,q1,q3,polarity,rt,rt_window";

fn peaks_text(rows: &[Row], cells: &[(String, Vec<Cell>)], s: &Settings) -> String {
    let gates = if s.gates.on() { super::gates::HEAD } else { "" };
    let mut out = format!(
        "sample,{ROW_HEAD},apex_rt,area,height,snr,fwhm_s,peak{BASE_HEAD},below,state{gates}\n"
    );
    for (sample, v) in cells {
        for (r, c) in rows.iter().zip(v) {
            let f = c.found.as_ref();
            out += &format!(
                "{},{},{},{},{},{},{},{}",
                csv_cell(sample, ','),
                row_cells(r),
                opt(f.map(|f| f.apex_rt), 3),
                opt(f.map(|f| f.area), 1),
                opt(f.map(|f| f.height), 1),
                opt(f.map(|f| f.snr), 1),
                opt(f.map(|f| f.fwhm), 1),
                c.flag
            );
            // `below` stays empty against the edge line: `find_peak` clips what lies under it to 0
            out += &format!("{},{}", base_cell(s), opt(c.below, 1));
            // the value-state word beside the `peak` flag, appended after the older columns
            out += &format!(",{}", crate::value_state::flag_state(c.flag));
            if s.gates.on() {
                out += &super::gates::cells(&c.checks);
            }
            out.push('\n');
        }
    }
    out
}

fn table_text(rows: &[Row], cells: &[(String, Vec<Cell>)], s: &Settings) -> String {
    let mut out = ROW_HEAD.to_string();
    for (sample, _) in cells {
        out += &format!(",{}", csv_cell(&format!("area {sample}"), ','));
    }
    for (sample, _) in cells {
        out += &format!(",{}", csv_cell(&format!("apex_rt {sample}"), ','));
    }
    out += &format!(",n_peaks,rt_mean,rt_sd{}\n", BASE_HEAD);
    for (k, r) in rows.iter().enumerate() {
        let found: Vec<Option<&Found>> = cells.iter().map(|(_, v)| v[k].counted()).collect();
        out += &row_cells(r);
        for f in &found {
            out += &format!(",{}", opt(f.map(|f| f.area), 1));
        }
        for f in &found {
            out += &format!(",{}", opt(f.map(|f| f.apex_rt), 3));
        }
        let rts: Vec<f64> = found.iter().flatten().map(|f| f.apex_rt).collect();
        let n = rts.len() as f64;
        let mean = (n > 0.0).then(|| rts.iter().sum::<f64>() / n);
        let sd = mean
            .filter(|_| n > 1.0)
            .map(|m| (rts.iter().map(|t| (t - m).powi(2)).sum::<f64>() / (n - 1.0)).sqrt());
        out += &format!(
            ",{},{},{}{}\n",
            rts.len(),
            opt(mean, 3),
            opt(sd, 3),
            base_cell(s)
        );
    }
    out
}

/// The candidates of the rows without an RT: the peaks of each sample grouped by apex RT (a gap above `group_rt` starts a new group), largest first.
fn candidates_text(rows: &[Row], samples: &[(String, Vec<Channel>)], s: &Settings) -> String {
    let mut out = format!(
        "{ROW_HEAD},candidate,apex_rt,apex_rt_min,apex_rt_max,samples,area_max,area_median{}\n",
        BASE_HEAD
    );
    for r in rows.iter().filter(|r| r.rt.is_none()) {
        let mut all: Vec<(f64, f64, usize)> = Vec::new();
        for (k, (_, ch)) in samples.iter().enumerate() {
            if let Some(c) = channel_of(r, ch, s.mz_tol) {
                all.extend(candidates(c, s).iter().map(|f| (f.apex_rt, f.area, k)));
            }
        }
        all.sortc_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        let mut groups: Vec<Vec<(f64, f64, usize)>> = Vec::new();
        for p in all {
            match groups.last_mut() {
                Some(g) if g.last().is_some_and(|q| p.0 - q.0 <= s.group_rt) => g.push(p),
                _ => groups.push(vec![p]),
            }
        }
        let mut rowsout: Vec<(f64, String)> = groups
            .iter()
            .map(|g| {
                let mut areas: Vec<f64> = g.iter().map(|p| p.1).collect();
                areas.sortc_by(|a, b| a.total_cmp(b));
                let n = areas.len();
                let median = if n % 2 == 1 {
                    areas[n / 2]
                } else {
                    (areas[n / 2 - 1] + areas[n / 2]) / 2.0
                };
                let mut who: Vec<usize> = g.iter().map(|p| p.2).collect();
                who.sortc();
                who.dedup();
                let rt = g.iter().map(|p| p.0).sum::<f64>() / n as f64;
                let max = areas[n - 1];
                let text = format!(
                    "{rt:.3},{:.3},{:.3},{},{max:.1},{median:.1}",
                    g[0].0,
                    g[n - 1].0,
                    who.len()
                );
                (max, text)
            })
            .collect();
        rowsout.sortc_by(|a, b| b.0.total_cmp(&a.0));
        for (i, (_, t)) in rowsout.iter().enumerate() {
            out += &format!("{},{},{t}{}\n", row_cells(r), i + 1, base_cell(s));
        }
    }
    out
}

/// The text of `chrom.transitions@3` for the table `table` (its CSV) over the mzML `files` (name, bytes) in their order. Before each file is read its
/// decoding (`mzml_estimate`, with every file, the copy the reader takes and the channels already read in memory) must fit in `cap` bytes, else
/// `error.memoryBudget` (phase `read`).
pub fn transitions_text(
    params: &[(String, Value)],
    table: &str,
    files: &[(&str, &[u8])],
    cap: usize,
) -> Result<String> {
    let mut srcs: Vec<Source> = files.iter().map(|f| (f.0, Data::Bytes(f.1))).collect();
    transitions_text_of(params, table, &mut srcs, cap)
}

/// `transitions_text` over files that are bytes or blocks (`Data`): the browser reads each file in blocks, after the estimate, and never holds one whole.
pub fn transitions_text_of(
    params: &[(String, Value)],
    table: &str,
    files: &mut [Source],
    cap: usize,
) -> Result<String> {
    let held: usize = files.iter().map(|(_, d)| d.len()).sum();
    let (mut samples, mut kept) = (Vec::new(), 0usize);
    for (name, data) in files.iter_mut() {
        let x = data.inputs()?;
        mzml_estimate::check(mzml_estimate::bytes(&x, held + data.len() + kept), cap)?;
        let size = data.len() as u64;
        let c = channels_of(data.at(), size)?;
        kept += c.iter().map(|c| 16 * c.t.len()).sum::<usize>();
        samples.push((name.to_string(), c));
    }
    channels_text(params, table, &samples)
}

/// `transitions_text` over channels already read: (sample name, channels) in the order of the samples.
pub fn channels_text(
    params: &[(String, Value)],
    table: &str,
    samples: &[(String, Vec<Channel>)],
) -> Result<String> {
    let rows = parse(table).map_err(|e| {
        let first = e.first().map_or(String::new(), |r| {
            format!("{}: {} {}", r.line, r.key, r.detail)
        });
        Error::new("err.transitions.table").with("row", first)
    })?;
    if rows.is_empty() {
        return Err(Error::new("err.transitions.empty"));
    }
    let s = Settings {
        gates: super::gates::of(params)?,
        ..Settings::of(params)
    };
    if samples.iter().all(|(_, c)| c.is_empty()) {
        return Err(Error::new("err.transitions.noChannel"));
    }
    if s.output == Output::Candidates {
        return Ok(candidates_text(&rows, samples, &s));
    }
    let mut cells: Vec<(String, Vec<Cell>)> = samples
        .iter()
        .map(|(n, _)| (n.clone(), Vec::new()))
        .collect();
    for r in &rows {
        let chans: Vec<_> = (samples.iter())
            .map(|(_, ch)| channel_of(r, ch, s.mz_tol))
            .collect();
        for (cell, (_, v)) in row_of(r, &chans, &s).into_iter().zip(&mut cells) {
            v.push(cell);
        }
    }
    Ok(match s.output {
        Output::Table => table_text(&rows, &cells, &s),
        _ => peaks_text(&rows, &cells, &s),
    })
}

/// `transitions_text` for the browser (`flowtab`): `params_json` is the step's parameters merged with its defaults, the files are packed as `manifest`
/// (JSON `[{"name","len"}]`, in the order of the plan) over their concatenated bytes `blob`; `cap` as in `transitions_text`.
pub fn transitions_packed(
    params_json: &str,
    table: &str,
    manifest: &str,
    blob: &[u8],
    cap: usize,
) -> Result<String> {
    let params = crate::flow_ms2::json_params(params_json)?;
    let bad = || Error::new("err.transitions.manifest");
    let list = mzlab_core::json::parse(manifest.as_bytes())?;
    let (mut at, mut files) = (0usize, Vec::new());
    for f in list.arr() {
        let len = f.get("len").and_then(Value::f64).ok_or_else(bad)? as usize;
        let name = f.get("name").and_then(Value::str).ok_or_else(bad)?;
        files.push((name, blob.get(at..at + len).ok_or_else(bad)?));
        at += len;
    }
    transitions_text(&params, table, &files, cap)
}
