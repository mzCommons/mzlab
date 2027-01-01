//! The text of `quant.kinetics@1`: the areas of a time series (fixed RT windows, from `quant.targets`) joined to the times of `samples/1`, divided by the
//! UV area of a reference peak per file when a UV table is wired (the injection check), and a first-order decay `y = A exp(-k t)` fitted per ion and
//! series with its bootstrap interval (`mzlab_core::kinetics::fit_decay`). Every choice is logged; nothing is left out silently. Bytes in, text out:
//! `flow run` (`mzlab-cli`) and the browser module `flowcal` both call it, so they write the same bytes.

use std::collections::{BTreeMap, BTreeSet};

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;
use mzlab_core::jsonb::{text, Obj};
use mzlab_core::pace::Pace;
use mzlab_core::stats::wspearman;
use mzlab_core::tracestat::percentile;
use mzlab_feat::samples::samples_of;

use super::kinetics_fits::{fit_json, Known};
use super::kinetics_formation::{formation_json, needed};
use super::kinetics_read::{parse_areas, parse_uv, settings, stem, Area, Set, Uv};
use super::kinetics_write::{document, uv_json};

/// |Spearman rho| of the UV area against time from which the reference looks like it reacts, not like an injection check.
const UV_TREND: f64 = 0.8;

/// One file of the series: its role, series, time and what the UV reference says.
pub(super) struct File {
    pub(super) stem: String,
    pub(super) name: String,
    pub(super) kind: String,
    pub(super) series: String,
    pub(super) time: Option<f64>,
    pub(super) uv: Option<(f64, f64)>,
    pub(super) factor: Option<f64>,
    /// `None` = its areas enter the fits, else why not.
    pub(super) out: Option<&'static str>,
}

/// An automatic choice, written in the log.
#[derive(Clone)]
pub(super) struct Choice(
    pub(super) String,
    pub(super) String,
    pub(super) String,
    pub(super) String,
);

fn choice(log: &mut Vec<Choice>, key: &str, subject: &str, value: String, reason: &str) {
    log.push(Choice(key.into(), subject.into(), value, reason.into()));
}

fn median(v: &[f64]) -> f64 {
    percentile(v, 50.0)
}

/// The files of `samples/1`: sample and t0 files with a time are used, the others are listed with the reason. A t0 file with the series of some sample
/// files stays in that series; one with no such series (empty here) joins every series.
fn files_of(samples: &[u8], areas: &[Area], set: &Set, log: &mut Vec<Choice>) -> Result<Vec<File>> {
    let mut out = Vec::new();
    for s in samples_of(samples)? {
        let st = stem(&s.file);
        let (time, series, why) = match s.kind.as_str() {
            "sample" if s.time_min.is_none() => (None, s.group.clone(), Some("no_time")),
            "sample" => (s.time_min, s.group.clone(), None),
            "t0" if !set.use_t0 => (s.time_min, String::new(), Some("t0_not_used")),
            "t0" => {
                if s.time_min.is_none() {
                    choice(
                        log,
                        "t0_time",
                        &s.file,
                        "0".into(),
                        "t0 file with no time in samples",
                    );
                }
                (Some(s.time_min.unwrap_or(0.0)), s.group.clone(), None)
            }
            _ => (s.time_min, String::new(), Some("role_not_used")),
        };
        let why = why.or_else(|| (!areas.iter().any(|a| a.stem == st)).then_some("no_areas"));
        out.push(File {
            stem: st,
            name: s.file,
            kind: s.kind,
            series,
            time,
            uv: None,
            factor: None,
            out: why,
        });
    }
    let own: BTreeSet<String> = out
        .iter()
        .filter(|f| f.kind == "sample")
        .map(|f| f.series.clone())
        .collect();
    for f in out.iter_mut().filter(|f| !own.contains(&f.series)) {
        f.series.clear();
    }
    Ok(out)
}

/// The UV reference per file: the peak nearest to the reference RT (given, else the median apex of the largest peak of each used file) and its factor
/// against the median area of the used files. Returns the reference RT and the median area, `None` without a UV table.
fn uv_factors(
    files: &mut [File],
    uv: &[Uv],
    set: &Set,
    log: &mut Vec<Choice>,
) -> Option<(f64, f64)> {
    if uv.is_empty() {
        return None;
    }
    let used = |f: &File| f.out.is_none();
    let rt_ref = if set.uv_rt > 0.0 {
        set.uv_rt
    } else {
        let tops: Vec<f64> = files
            .iter()
            .filter(|f| used(f))
            .filter_map(|f| {
                uv.iter()
                    .filter(|p| p.stem == f.stem)
                    .max_by(|a, b| a.area.total_cmp(&b.area))
                    .map(|p| p.rt)
            })
            .collect();
        let m = if tops.is_empty() {
            f64::NAN
        } else {
            median(&tops)
        };
        choice(
            log,
            "uv_rt",
            "",
            format!("{m}"),
            "median apex of the largest UV peak of each used file",
        );
        m
    };
    for f in files.iter_mut().filter(|f| f.out.is_none()) {
        let near = uv
            .iter()
            .filter(|p| p.stem == f.stem && (p.rt - rt_ref).abs() <= set.uv_rt_tol);
        f.uv = near
            .min_by(|a, b| (a.rt - rt_ref).abs().total_cmp(&(b.rt - rt_ref).abs()))
            .map(|p| (p.rt, p.area));
    }
    let areas: Vec<f64> = files
        .iter()
        .filter(|f| used(f))
        .filter_map(|f| f.uv.map(|u| u.1))
        .collect();
    let reference = if areas.is_empty() {
        f64::NAN
    } else {
        median(&areas)
    };
    for f in files.iter_mut().filter(|f| f.out.is_none()) {
        f.factor =
            f.uv.map(|u| u.1 / reference)
                .filter(|v| v.is_finite() && *v > 0.0);
        if f.factor.is_none() && set.normalise {
            f.out = Some("no_uv_peak");
        }
    }
    Some((rt_ref, reference))
}

/// One point of an ion in a series, with everything that decided its use.
pub(super) struct Pt {
    pub(super) id: String,
    pub(super) series: String,
    pub(super) file: usize,
    pub(super) area: Option<f64>,
    pub(super) state: String,
    pub(super) y: Option<f64>,
    pub(super) out: Option<&'static str>,
}

/// The points of every ion and series, ion by ion: each ion has the same number of them.
fn points(files: &[File], areas: &[Area], ids: &[String], series: &[String], set: &Set) -> Vec<Pt> {
    let mut out = Vec::new();
    let by_key: BTreeMap<(&str, &str), &Area> = areas
        .iter()
        .map(|a| ((a.id.as_str(), a.stem.as_str()), a))
        .collect();
    for id in ids {
        for sr in series {
            for (k, f) in files.iter().enumerate().filter(|(_, f)| {
                f.series == *sr
                    || (f.kind == "t0" && f.series.is_empty() && f.out != Some("t0_not_used"))
            }) {
                if f.kind != "sample" && f.kind != "t0" {
                    continue;
                }
                let a = by_key.get(&(id.as_str(), f.stem.as_str()));
                let area = a.and_then(|a| a.area);
                let scale = if set.normalise {
                    f.factor.unwrap_or(1.0)
                } else {
                    1.0
                };
                let (y, why) = match (area, f.out) {
                    (_, Some(w)) => (None, Some(w)),
                    // nothing was measured there (`na`): not a zero, whatever `missing` says
                    (None, None) if a.is_some_and(|a| a.state == "na") => {
                        (None, Some("not_measured"))
                    }
                    (None, None) if set.zero_missing => (Some(0.0), None),
                    (None, None) => (None, Some("no_peak")),
                    (Some(v), None) => (Some(v / scale), None),
                };
                out.push(Pt {
                    id: id.clone(),
                    series: sr.clone(),
                    file: k,
                    area,
                    state: a.map(|a| a.state.clone()).unwrap_or_default(),
                    y,
                    out: why,
                });
            }
        }
    }
    out
}

/// The series with at least one used sample file, in the order of the samples.
fn series_of(files: &[File]) -> Vec<String> {
    let mut series: Vec<String> = Vec::new();
    for f in files
        .iter()
        .filter(|f| f.kind == "sample" && f.out.is_none())
    {
        if !series.contains(&f.series) {
            series.push(f.series.clone());
        }
    }
    series
}

/// The ions to fit: the `ids` parameter, or every id of the areas, in the order of the table.
fn ids_of(areas: &[Area], set: &Set) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let extra = needed(set);
    for a in areas {
        if seen.insert(&a.id)
            && (set.ids.is_empty() || set.ids.contains(&a.id) || extra.contains(&a.id))
        {
            ids.push(a.id.clone());
        }
    }
    ids
}

/// The `kinetics-series/1` JSON and the `warn.flow.kinetics.*` keys of the conditions met.
pub fn kinetics_text(
    params: &[(String, Value)],
    areas: &[u8],
    samples: &[u8],
    uv: &[u8],
) -> Result<(String, Vec<String>)> {
    kinetics_text_told(params, areas, samples, uv, &mut |_, _| {})
}

/// `kinetics_text` that calls `tell(done, total)` as the ions are fitted, at most once per 1 %; the same text.
pub fn kinetics_text_told(
    params: &[(String, Value)],
    areas: &[u8],
    samples: &[u8],
    uv: &[u8],
    tell: &mut dyn FnMut(usize, usize),
) -> Result<(String, Vec<String>)> {
    let job = prepare(params, areas, samples, uv)?;
    Ok(job.write(Known::default(), tell))
}

/// The step up to its fits: everything read, joined and scaled (`kinetics_fits.rs`); `finish` writes the text.
pub struct Job {
    pub(super) set: Set,
    pub(super) files: Vec<File>,
    pub(super) series: Vec<String>,
    pub(super) ids: Vec<String>,
    pub(super) pts: Vec<Pt>,
    areas: Vec<Area>,
    uvp: Vec<Uv>,
    uv_ref: Option<(f64, f64)>,
    log: Vec<Choice>,
}

pub fn prepare(params: &[(String, Value)], areas: &[u8], samples: &[u8], uv: &[u8]) -> Result<Job> {
    let mut set = settings(params)?;
    let areas = parse_areas(areas)?;
    let uvp = if uv.iter().all(|b| b.is_ascii_whitespace()) {
        Vec::new()
    } else {
        parse_uv(uv)?
    };
    let mut log: Vec<Choice> = Vec::new();
    set.resolve(&areas)?;
    for id in &set.absent {
        choice(
            &mut log,
            "id_not_in_areas",
            "",
            id.clone(),
            "asked for in ids or products, no row of the areas has it",
        );
    }
    let mut files = files_of(samples, &areas, &set, &mut log)?;
    let series = series_of(&files);
    if series.is_empty() {
        return Err(Error::new("err.flow.kinetics.samples")
            .with("detail", "no sample with a time and areas"));
    }
    let uv_ref = uv_factors(&mut files, &uvp, &set, &mut log);
    let ids = ids_of(&areas, &set);
    let pts = points(&files, &areas, &ids, &series, &set);
    Ok(Job {
        set,
        files,
        series,
        ids,
        pts,
        areas,
        uvp,
        uv_ref,
        log,
    })
}

impl Job {
    /// The text and the warnings from the fits of `needed`, one each.
    pub fn finish(self, fits: Vec<Value>) -> Result<(String, Vec<String>)> {
        let known = Known::new(&self.needed(), fits)?;
        Ok(self.write(known, &mut |_, _| {}))
    }

    /// The text and the warnings; what `known` does not hold is fitted here.
    fn write(self, mut known: Known, tell: &mut dyn FnMut(usize, usize)) -> (String, Vec<String>) {
        let Job {
            set,
            files,
            series,
            ids,
            pts,
            ..
        } = &self;
        let mut log = self.log.clone();
        let mut flags: Vec<&str> = Vec::new();
        let mut fits = vec![Value::Null; ids.len() * series.len()];
        let mut pace = Pace::new(tell);
        for pass in [false, true] {
            for (i, id) in ids.iter().enumerate() {
                if !pass {
                    pace.at(i, ids.len());
                }
                let product = set.products.contains(id);
                for (j, sr) in series.iter().enumerate().filter(|_| product == pass) {
                    let own = self.own(i, sr);
                    let (v, flag) = if product {
                        formation_json(id, sr, &own, files, set, &fits, &mut log)
                    } else {
                        fit_json(id, sr, &own, files, set, &mut known)
                    };
                    fits[i * series.len() + j] = v;
                    flags.extend(flag);
                }
            }
        }
        // an id asked for that the areas do not have is a fit that says so, not a row left out
        for id in &set.absent {
            let o = Obj::new()
                .put("id", text(id))
                .put("series", text(""))
                .i("n", 0);
            fits.push(o.put("error", text("not_in_areas")).done());
            flags.push("notFitted");
        }
        let unmatched: Vec<&Area> = self
            .areas
            .iter()
            .filter(|a| !files.iter().any(|f| f.stem == a.stem))
            .collect();
        for a in &unmatched {
            choice(
                &mut log,
                "areas_not_in_samples",
                &a.stem,
                a.id.clone(),
                "file not in the samples",
            );
        }
        let warnings = warn_keys(
            pts,
            files,
            &flags,
            !unmatched.is_empty(),
            set,
            &self.uvp,
            self.uv_ref,
        );
        let uv = uv_json(set, self.uv_ref, files);
        let text = document(set, files, pts, fits, &log, uv, &warnings);
        (text, warnings)
    }
}

fn warn_keys(
    pts: &[Pt],
    files: &[File],
    flags: &[&str],
    unmatched: bool,
    set: &Set,
    uvp: &[Uv],
    uv_ref: Option<(f64, f64)>,
) -> Vec<String> {
    let used = |f: &&File| f.out.is_none();
    let off = files.iter().filter(used).any(|f| {
        f.factor
            .is_some_and(|v| (v - 1.0).abs() * 100.0 > set.uv_tol)
    });
    let (t, a): (Vec<f64>, Vec<f64>) = files
        .iter()
        .filter(used)
        .filter_map(|f| f.time.zip(f.uv.map(|u| u.1)))
        .unzip();
    let trend = t.len() >= 4 && wspearman(&t, &a, None).abs() >= UV_TREND;
    let conds = [
        (
            "warn.flow.kinetics.forced",
            pts.iter().any(|p| p.y.is_some() && p.state == "forced"),
        ),
        (
            "warn.flow.kinetics.missing",
            pts.iter().any(|p| {
                p.area.is_none() && p.out.is_none_or(|w| w == "no_peak" || w == "not_measured")
            }),
        ),
        ("warn.flow.kinetics.fewPoints", flags.contains(&"fewPoints")),
        ("warn.flow.kinetics.notFitted", flags.contains(&"notFitted")),
        ("warn.flow.kinetics.noDecay", flags.contains(&"noDecay")),
        ("warn.flow.kinetics.tooFast", flags.contains(&"tooFast")),
        ("warn.flow.kinetics.lateStart", flags.contains(&"lateStart")),
        ("warn.flow.kinetics.unmatched", unmatched),
        (
            "warn.flow.kinetics.uvMissing",
            uv_ref.is_some()
                && !uvp.is_empty()
                && files.iter().any(|f| {
                    f.out == Some("no_uv_peak") || (f.out.is_none() && f.factor.is_none())
                }),
        ),
        ("warn.flow.kinetics.uvOff", uv_ref.is_some() && off),
        ("warn.flow.kinetics.uvTrend", uv_ref.is_some() && trend),
    ];
    conds
        .iter()
        .filter(|c| c.1)
        .map(|c| c.0.to_string())
        .collect()
}
