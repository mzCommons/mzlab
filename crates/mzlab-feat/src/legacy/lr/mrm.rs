//! Integration of the MRM files of a low-resolution series (`analyse` of mzFinder without the calibration line): the area, time and
//! S/N of every transition in every file around the time of the quantifier, and the ratio of every qualifier to the quantifier checked against the
//! median of the standards. The program gives no concentrations.

use crate::sortc::SortC;
use mzlab_core::idxread::ReadAt;
use mzlab_core::json::{round, Out};
use mzlab_core::manint::{same_compound, TOL_2021_808};
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::peakq_lr::near_idx;
use mzlab_core::peakq_lrauto::{lr_auto_integrate, LrAutoParams, LrAutoPeak};
use mzlab_core::smallint::rounded_or;
use mzlab_core::source::MzmlTraces;
use mzlab_core::srm;
use mzlab_core::Result;

use super::peak1d::{find_peak, Found};
use super::plan::FileLr;

/// Minimum S/N of a peak that counts as detected.
const SNR_MIN: f64 = 3.0;
const SMOOTH: usize = 5;
const MIN_POINTS: usize = 5;
/// Tolerance of a qualifier ratio against the standards (fraction).
pub const RATIO_TOL: f64 = 0.30;

/// Relative tolerance of a qualifier ratio by relative ion intensity (qualifier over the most intense ion), as in the historic Commission
/// Decision 2002/657/EC (not Regulation (EU) 2021/808, which sets +-40 % against comparable standards): above 50 % ±20 %, above 20-50 % ±25 %, above 10-20 % ±30 %, 10 % or less ±50 %.
pub fn eu_tol(relative: f64) -> f64 {
    match relative {
        r if r > 0.5 => 0.20,
        r if r > 0.2 => 0.25,
        r if r > 0.1 => 0.30,
        _ => 0.50,
    }
}

/// `eu_tol` of every reference ratio (`refs[n - 1]` belongs to transition `n`); the most intense ion of its precursor is the quantifier (ratio 1) unless a qualifier is above it.
fn eu_tols(refs: &[Option<f64>], qidx: &[usize]) -> Vec<Option<f64>> {
    let top = |q: usize| {
        (1..qidx.len())
            .filter(|&n| qidx[n] == q)
            .filter_map(|n| refs[n - 1])
            .fold(1.0f64, f64::max)
    };
    (1..qidx.len())
        .map(|n| refs[n - 1].map(|r| eu_tol(r / top(qidx[n]))))
        .collect()
}

/// One SRM chromatogram of a file.
#[derive(Debug, Clone, Default)]
pub struct Trace {
    pub q1: f64,
    pub q3: f64,
    pub ce: Option<f64>,
    pub name: String,
    /// +1 or -1, 0 when the file does not say.
    pub pol: i8,
    pub rt: Vec<f64>,
    pub y: Vec<f64>,
}

/// One MRM file with its role and time.
#[derive(Debug, Clone, Default)]
pub struct MrmFile {
    pub name: String,
    pub label: String,
    pub kind_type: String,
    pub time: Option<f64>,
    pub traces: Vec<Trace>,
}

/// The SRM traces of the mzML `m` of file `f`; `scans_end` is where its last scan ends (0 without scans). The site and the app read the file the same way.
pub fn file_from_mzml<R: ReadAt>(f: &FileLr, m: &mut Mzml<R>, scans_end: u64) -> Result<MrmFile> {
    Ok(file_from_traces(
        f,
        srm::leggi(&mut MzmlTraces::new(m, scans_end))?,
    ))
}

/// The file `f` with the traces read from it (`srm::leggi`, or `srm::spacchetta` of the bytes a worker sent).
pub fn file_from_traces(f: &FileLr, traces: Vec<srm::Trace>) -> MrmFile {
    MrmFile {
        name: f.name.clone(),
        label: f.label.clone(),
        kind_type: f.kind_type.clone(),
        time: f.time,
        traces: traces
            .into_iter()
            .map(|t| Trace {
                q1: t.q1,
                q3: t.q3,
                ce: t.ce,
                name: t.name,
                pol: t.pol,
                rt: t.t,
                y: t.y,
            })
            .collect(),
    }
}

#[derive(Debug, Clone)]
struct Ion {
    area: f64,
    height: f64,
    rt: Option<f64>,
    snr: f64,
    detected: bool,
    left: Option<f64>,
    right: Option<f64>,
}

/// The names of the transitions: `Q1>Q3`, then ` #2`, ` #3` for the next ones of the same masses (one per time window).
fn keys(head: &[Trace]) -> Vec<String> {
    let of = |t: &Trace| format!("{}>{}", g(t.q1), g(t.q3));
    (0..head.len())
        .map(|i| {
            let k = of(&head[i]);
            match head[..i].iter().filter(|o| of(o) == k).count() {
                0 => k,
                n => format!("{k} #{}", n + 1),
            }
        })
        .collect()
}

/// Whether two channels are the same transition: masses, polarity and compound.
fn same_channel(a: &Trace, b: &Trace) -> bool {
    a.q1 == b.q1 && a.q3 == b.q3 && a.pol * b.pol >= 0 && same_compound(&a.name, &b.name)
}

/// The trace of `f` for the transition `head[i]`: the n-th of its channel when a file has the same transition in more than one time window.
fn trace_of<'a>(f: &'a MrmFile, head: &[Trace], i: usize) -> Option<&'a Trace> {
    let n = head[..i]
        .iter()
        .filter(|o| same_channel(o, &head[i]))
        .count();
    f.traces.iter().filter(|t| same_channel(t, &head[i])).nth(n)
}

/// `f"{v:g}"` for an m/z.
fn g(v: f64) -> String {
    super::labels::g(round(v, 4))
}

fn ion_of(f: Option<Found>) -> Ion {
    let det = f.is_some_and(|p| p.ok && p.snr >= SNR_MIN);
    let pick = |v: fn(&Found) -> f64| f.filter(|_| det).map_or(0.0, |p| v(&p));
    Ion {
        area: pick(|p| p.area),
        height: pick(|p| p.height),
        rt: f.filter(|_| det).map(|p| p.apex_rt),
        snr: f.map_or(0.0, |p| p.snr),
        detected: det,
        left: f.map(|p| p.left),
        right: f.map(|p| p.right),
    }
}

/// The peak of the automatic integration (the engine of the Data view and of `peak table --auto`) that holds the time `at`.
fn auto_peak(t: &Trace, at: f64) -> Option<LrAutoPeak> {
    let (a, b) = (*t.rt.first()?, *t.rt.last()?);
    lr_auto_integrate(&t.rt, &t.y, a, b, LrAutoParams::default())
        .peaks
        .into_iter()
        .find(|p| t.rt[p.lo] <= at && at <= t.rt[p.hi])
}

/// Mean of the five points outside `i` (`up`: after it, else before it): the level the line of a window taken from another transition stands on.
fn level(y: &[f64], i: usize, up: bool) -> f64 {
    let part = if up {
        &y[i..(i + 5).min(y.len())]
    } else {
        &y[i.saturating_sub(4)..=i]
    };
    part.iter().sum::<f64>() / part.len().max(1) as f64
}

/// Limits and areas of the detected ions of one file. `find_peak` stops at the first ripple of a flank, so on a jagged trace with many points it kept
/// a part of the peak, a different one for every transition, and the ratio was wrong. The limits are the ones of the automatic integration; a
/// transition too weak for it takes the window of another transition of the same precursor; without either the limits of `find_peak` stay.
fn whole_peaks(f: &MrmFile, head: &[Trace], qidx: &[usize], row: &mut [Ion]) {
    let of = |i: usize| trace_of(f, head, i);
    let found: Vec<Option<LrAutoPeak>> = (0..row.len())
        .map(|i| of(i).zip(row[i].rt).and_then(|(t, at)| auto_peak(t, at)))
        .collect();
    for i in 0..row.len() {
        let (Some(t), Some(at)) = (of(i), row[i].rt) else {
            continue;
        };
        let (lo, hi, area) = if let Some(p) = &found[i] {
            (t.rt[p.lo], t.rt[p.hi], p.area)
        } else {
            let other = (0..row.len()).filter(|&k| k != i && qidx[k] == qidx[i]);
            let window = other
                .filter_map(|k| Some((of(k)?, found[k].as_ref()?)))
                .map(|(o, p)| (o.rt[p.lo], o.rt[p.hi]))
                .find(|w| w.0 <= at && at <= w.1);
            let Some((a, b)) = window else { continue };
            let (l, r) = (near_idx(&t.rt, a), near_idx(&t.rt, b));
            let (y0, y1) = (level(&t.y, l, false), level(&t.y, r, true));
            let slope = (y1 - y0) / (t.rt[r] - t.rt[l]).max(1e-9);
            let line = |x: f64| y0 + slope * (x - t.rt[l]);
            let v = mzlab_core::baseline::integrate(&t.rt, &t.y, l, r, line);
            (t.rt[l], t.rt[r], v.area)
        };
        if area > 0.0 {
            (row[i].left, row[i].right, row[i].area) = (Some(lo), Some(hi), area * 60.0);
        }
    }
}

/// Whether two transitions can be a quantifier and a qualifier.
fn one_compound(a: &Trace, b: &Trace) -> bool {
    let meet = match (&a.rt[..], &b.rt[..]) {
        ([a0, a1], [b0, b1]) => a0 <= b1 && b0 <= a1,
        _ => true,
    };
    a.q1 == b.q1 && meet && a.pol * b.pol >= 0 && same_compound(&a.name, &b.name)
}

/// The transitions, the quantifier index of each one and the reference time of that quantifier.
type Plan = (Vec<Trace>, Vec<usize>, Vec<Option<f64>>);

/// The transitions (quantifier first: those named `quant...`, then by Q1 and Q3), the quantifier index of each one (the first transition of its compound:
/// same Q1, names that do not say two compounds, no opposite polarity, time windows that meet) and the reference time of that quantifier.
fn plan(files: &[MrmFile], rt_tol: f64) -> Option<Plan> {
    let mut head: Vec<Trace> = Vec::new();
    for f in files {
        for (i, t) in f.traces.iter().enumerate() {
            let n = (f.traces[..i].iter())
                .filter(|o| same_channel(o, t))
                .count();
            if head.iter().filter(|h| same_channel(h, t)).count() <= n {
                head.push(Trace {
                    // the first and the last time only: the window of the channel
                    rt: t
                        .rt
                        .first()
                        .into_iter()
                        .chain(t.rt.last())
                        .copied()
                        .collect(),
                    y: vec![],
                    ..t.clone()
                });
            }
        }
    }
    if head.is_empty() {
        return None;
    }
    let quant = |t: &Trace| t.name.trim().to_lowercase().starts_with("quant");
    head.sortc_by(|a, b| {
        (!quant(a), a.q1, a.q3)
            .partial_cmp(&(!quant(b), b.q1, b.q3))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let qidx: Vec<usize> = head
        .iter()
        .enumerate()
        .map(|(i, h)| head.iter().position(|o| one_compound(o, h)).unwrap_or(i))
        .collect();
    let rt_of = |q: usize| {
        files
            .iter()
            .filter_map(|f| trace_of(f, &head, q))
            .filter_map(|t| find_peak(&t.rt, &t.y, None, rt_tol, SMOOTH, MIN_POINTS))
            .fold(None::<Found>, |b, p| match b {
                Some(x) if x.height >= p.height => Some(x),
                _ => Some(p),
            })
            .map(|p| p.apex_rt)
    };
    let rts = (0..head.len()).map(|n| rt_of(qidx[n])).collect();
    Some((head, qidx, rts))
}

fn median(v: &mut [f64]) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    mzlab_core::sortc::by(v, |a, b| a.total_cmp(b));
    let n = v.len();
    Some(if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    })
}

fn ion_json(o: &mut Out, i: &Ion) {
    o.raw("{\"area\":")
        .num(rounded_or(i.area, 4))
        .raw(",\"height\":")
        .num(rounded_or(i.height, 4));
    o.raw(",\"rt\":")
        .opt(i.rt.map(|v| round(v, 4)))
        .raw(",\"snr\":")
        .num(round(i.snr, 4));
    // beside the S/N: a peak that passed the S/N floor is `detected`, anything else is a covered window without one
    o.raw(",\"state\":")
        .str(crate::aligned::EVIDENCE[if i.detected { 0 } else { 3 }]);
    o.raw(",\"detected\":")
        .raw(if i.detected { "true" } else { "false" });
    o.raw(",\"left\":")
        .opt(i.left.map(|v| round(v, 4)))
        .raw(",\"right\":")
        .opt(i.right.map(|v| round(v, 4)));
    o.raw("}");
}

/// The JSON of the MRM tables, or `None` when no file has a transition. `rt_tol` in minutes.
pub fn analyse(files: &[MrmFile], rt_tol: f64) -> Option<String> {
    let (head, qidx, rts) = plan(files, rt_tol)?;
    let names = keys(&head);
    let rows: Vec<Vec<Ion>> = files
        .iter()
        .map(|f| {
            let mut row: Vec<Ion> = (0..head.len())
                .map(|i| {
                    ion_of(trace_of(f, &head, i).zip(rts[i]).and_then(|(t, c)| {
                        find_peak(&t.rt, &t.y, Some(c), rt_tol, SMOOTH, MIN_POINTS)
                    }))
                })
                .collect();
            whole_peaks(f, &head, &qidx, &mut row);
            row
        })
        .collect();
    // a qualifier is measured against the quantifier of its own precursor; a quantifier has no ratio
    let ratio = |r: &[Ion], n: usize| {
        let q = qidx[n];
        (q != n && r[q].area > 0.0 && r[n].detected).then(|| r[n].area / r[q].area)
    };
    let std: Vec<usize> = (0..files.len())
        .filter(|&k| {
            files[k].kind_type == "standard"
                && (0..head.len()).any(|n| qidx[n] == n && rows[k][n].detected)
        })
        .collect();
    let refs: Vec<Option<f64>> = (1..names.len())
        .map(|n| {
            median(
                &mut std
                    .iter()
                    .filter_map(|&k| ratio(&rows[k], n))
                    .collect::<Vec<f64>>(),
            )
        })
        .collect();
    Some(emit(
        &head,
        &names,
        (&qidx, rts[0]),
        files,
        &rows,
        &refs,
        &ratio,
    ))
}

/// `ratio_ok` of a sample: a qualifier out of tolerance fails it even when another cannot be judged (no peak, no reference).
fn verdict(ok: &[Option<bool>]) -> &'static str {
    if ok.contains(&Some(false)) {
        "false"
    } else if ok.is_empty() || ok.contains(&None) {
        "null"
    } else {
        "true"
    }
}

/// The `ratios` object of a sample and its three verdicts: `ratio_ok` (fixed `RATIO_TOL`), `ratio_ok_eu` (`eu_tols`, the historic 2002/657 bands) and `ratio_ok_40`
/// (+-40 % of Regulation (EU) 2021/808, one band for all); closes the row.
fn ratios_json(
    o: &mut Out,
    names: &[String],
    row: &[Ion],
    (refs, tols, qidx): (&[Option<f64>], &[Option<f64>], &[usize]),
    ratio: &dyn Fn(&[Ion], usize) -> Option<f64>,
) {
    o.raw("},\"ratios\":{");
    let (mut ok, mut ok_eu, mut ok_40) = (Vec::new(), Vec::new(), Vec::new());
    let mut each = String::new();
    for n in (1..names.len()).filter(|&n| qidx[n] != n) {
        let v = ratio(row, n);
        o.raw(if o.0.ends_with('{') { "" } else { "," })
            .str(&names[n])
            .raw(":")
            .opt(v.map(|x| round(x, 4)));
        let off = |t: f64| refs[n - 1].zip(v).map(|(r, v)| (v - r).abs() / r <= t);
        let (a, e, f) = (off(RATIO_TOL), tols[n - 1].and_then(off), off(TOL_2021_808));
        ok.push(a);
        ok_eu.push(e);
        ok_40.push(f);
        // the verdicts of this qualifier as the engine decided them, on the unrounded ratio
        let w = |v: Option<bool>| v.map_or("null", |b| if b { "true" } else { "false" });
        let sep = if each.is_empty() { "" } else { "," };
        each += &format!(
            "{sep}\"{}\":{{\"fixed\":{},\"eu\":{},\"eu40\":{}}}",
            names[n],
            w(a),
            w(e),
            w(f)
        );
    }
    o.raw("},\"ratio_ok\":").raw(verdict(&ok));
    o.raw(",\"ratio_ok_eu\":").raw(verdict(&ok_eu));
    o.raw(",\"ratio_ok_40\":").raw(verdict(&ok_40));
    o.raw(",\"ratio_ok_each\":{").raw(&each).raw("}}");
}

/// Serialise the per-transition integration table.
#[allow(clippy::too_many_arguments)]
fn emit(
    head: &[Trace],
    names: &[String],
    (qidx, ref_rt): (&[usize], Option<f64>),
    files: &[MrmFile],
    rows: &[Vec<Ion>],
    refs: &[Option<f64>],
    ratio: &dyn Fn(&[Ion], usize) -> Option<f64>,
) -> String {
    let mut o = Out::default();
    let tols = eu_tols(refs, qidx);
    o.raw("{\"transitions\":[");
    for (i, h) in head.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"q1\":")
            .num(h.q1)
            .raw(",\"q3\":")
            .num(h.q3);
        o.raw(",\"ce\":")
            .opt(h.ce)
            .raw(",\"role\":")
            .str(h.name.trim())
            .raw(",\"name\":")
            .str(&names[i])
            .raw("}");
    }
    o.raw("],\"quantifier\":")
        .str(&names[0])
        .raw(",\"ref_rt\":")
        .opt(ref_rt.map(|v| round(v, 4)));
    o.raw(",\"rows\":[");
    for (k, f) in files.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" })
            .raw("{\"file\":")
            .str(&f.name)
            .raw(",\"label\":")
            .str(&f.label);
        o.raw(",\"type\":")
            .str(&f.kind_type)
            .raw(",\"time\":")
            .opt(f.time)
            .raw(",\"ion\":{");
        for (i, n) in names.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).str(n).raw(":");
            ion_json(&mut o, &rows[k][i]);
        }
        ratios_json(&mut o, names, &rows[k], (refs, &tols, qidx), ratio);
    }
    o.raw("],\"ratio_ref\":{");
    for (n, r) in refs
        .iter()
        .enumerate()
        .filter(|(n, _)| qidx[n + 1] != n + 1)
    {
        o.raw(if o.0.ends_with('{') { "" } else { "," })
            .str(&names[n + 1])
            .raw(":")
            .opt(r.map(|x| round(x, 4)));
    }
    o.raw("},\"ratio_tol\":").num(RATIO_TOL);
    o.raw(",\"ratio_tol_eu\":{");
    for (n, t) in tols
        .iter()
        .enumerate()
        .filter(|(n, _)| qidx[n + 1] != n + 1)
    {
        o.raw(if o.0.ends_with('{') { "" } else { "," })
            .str(&names[n + 1])
            .raw(":")
            .opt(*t);
    }
    o.raw("},\"ratio_tol_40\":").num(TOL_2021_808);
    o.raw(",\"calibration\":null}");
    o.0
}
