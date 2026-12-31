//! `rt.predict@1`: the candidates (`candidates/1`) checked against the retention times of the campaign's own standards, with our own Crippen descriptors
//! (`logp_window`) or a regression forest (`forest`). Written beside each hit: the predicted RT, the residual and, with a window, `rt_ok`; optionally the direction
//! of the RT change against a parent. With `lc_gradient` the window is fitted on the organic fraction (%B) the compound has met, so `rt_pred` and `rt_resid` are
//! then in %B (`rt_unit`). Evidence only: a hit is never added, a level never set. Called by `flow run` and by the `.wasm` `attributio` (the same bytes).

use crate::attributio::ms2_engine::rtpredict::RtModel;
use crate::attributio::review::rtlogp::{
    calibrate, check, check_terms, organic_fraction, CalPoint, LogPValues, MIN_N,
};
use crate::hypo::Dir;
use crate::lcenv::Lc;
use crate::sortc::SortC;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, round, Out, Value};
use std::collections::HashMap;

/// Keys this step writes; a hit that already has one gets it replaced.
const OWN: [&str; 8] = [
    "rt_unit",
    "rt_pred",
    "rt_resid",
    "rt_ok",
    "score_terms",
    "delta_logp",
    "rt_dir",
    "rt_dir_agrees",
];

fn bad(key: &'static str) -> Error {
    Error::new(key)
}

/// The parameters of the step, as `flow run` resolves them and the page merges them with the defaults.
type Params<'a> = &'a [(String, Value)];

fn param<'a>(job: Params<'a>, name: &str) -> Option<&'a Value> {
    job.iter().find(|(k, _)| k == name).map(|p| &p.1)
}

/// A number parameter; 0 when it is absent (the descriptor gives every one a default).
fn num(job: Params, name: &str) -> f64 {
    param(job, name).and_then(Value::f64).unwrap_or(0.0)
}

/// The rows of a CSV (`,`, `;` or tab) as two columns: the ones named `a` and `b` in the header, else the first two. A first row whose second field is not a
/// number is a header.
fn pairs(text: &str, a: &str, b: &str) -> Vec<(String, f64)> {
    let mut rows = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let Some(first) = rows.next() else {
        return Vec::new();
    };
    let sep = [';', '\t']
        .into_iter()
        .find(|c| first.contains(*c))
        .unwrap_or(',');
    let cells = |l: &str| {
        l.split(sep)
            .map(|c| c.trim().trim_matches('"').to_string())
            .collect::<Vec<_>>()
    };
    let head = cells(first);
    let header = head.get(1).is_none_or(|c| c.parse::<f64>().is_err());
    let at = |name: &str| head.iter().position(|c| c.eq_ignore_ascii_case(name));
    let (i, j) = if header {
        (at(a).unwrap_or(0), at(b).unwrap_or(1))
    } else {
        (0, 1)
    };
    let body: Vec<String> = if header {
        Vec::new()
    } else {
        vec![first.to_string()]
    };
    body.iter()
        .map(String::as_str)
        .chain(rows)
        .filter_map(|l| {
            let c = cells(l);
            Some((c.get(i)?.clone(), c.get(j)?.parse().ok()?))
        })
        .collect()
}

fn text_of(job: Params, name: &str) -> String {
    param(job, name)
        .and_then(Value::str)
        .unwrap_or("")
        .trim()
        .to_string()
}

/// The %B profile of `lc_gradient` (`t:%B;t:%B;...`, minutes and percent, ascending t) and the dwell time; none when the parameter is empty.
struct Gradient {
    points: Vec<Vec<f64>>,
    dwell: f64,
}

impl Gradient {
    /// The organic fraction a compound eluting at `rt` has met.
    fn at(&self, rt: f64) -> f64 {
        organic_fraction(rt, &self.points, self.dwell)
    }
}

fn gradient_of(job: Params) -> Result<Option<Gradient>> {
    let text = text_of(job, "lc_gradient");
    if text.is_empty() {
        return Ok(None);
    }
    let pair = |s: &str| -> Option<Vec<f64>> {
        let (a, b) = s.split_once(':')?;
        Some(vec![a.trim().parse().ok()?, b.trim().parse().ok()?])
    };
    let points: Option<Vec<Vec<f64>>> = text.split(';').map(pair).collect();
    match points {
        Some(p) if p.len() >= 2 && p.windows(2).all(|w| w[0][0] < w[1][0]) => Ok(Some(Gradient {
            points: p,
            dwell: num(job, "lc_dwell_min"),
        })),
        _ => Err(bad("err.flow.rtpredict.gradient")),
    }
}

/// What a hit gets: the check against the standards.
struct Verdict {
    pred: Option<f64>,
    resid: Option<f64>,
    ok: Option<bool>,
    terms: Option<mzlab_core::score_terms::ScoreTerms>,
}

/// The parent of the run: its logP and, when given, its RT.
struct Parent {
    logp: f64,
    rt: Option<f64>,
}

fn parent_of(job: Params) -> Result<Option<Parent>> {
    let smiles = text_of(job, "parent");
    if smiles.is_empty() {
        return Ok(None);
    }
    let v = LogPValues::from_smiles(&smiles).ok_or_else(|| bad("err.flow.rtpredict.parent"))?;
    let rt = param(job, "parent_rt").and_then(Value::f64);
    Ok(Some(Parent {
        logp: v.crippen.unwrap_or(0.0),
        rt,
    }))
}

/// One hit as it will be written: the object it came as, then the evidence of this step.
type Row = (usize, String, Option<f64>, String);

type Judge = Box<dyn Fn(&str, Option<f64>) -> Verdict>;

/// The check every hit goes through, from the standards: the window of `logp_window` or the forest.
fn judge_of(job: Params, algorithm: &str, standards: &[u8]) -> Result<Judge> {
    let std_rows = pairs(&String::from_utf8_lossy(standards), "smiles", "rt");
    if algorithm == "forest" {
        let model = RtModel::train(&std_rows, num(job, "seed") as u64)
            .ok_or_else(|| bad("err.flow.rtpredict.standards"))?;
        return Ok(Box::new(move |smiles, obs| {
            let pred = model.predict(smiles);
            Verdict {
                pred,
                resid: pred.zip(obs).map(|(p, o)| o - p),
                ok: None,
                terms: None,
            }
        }));
    }
    let grad = gradient_of(job)?;
    // with a gradient the fit runs on %B, whose floor is 3 %B instead of 1 min
    let (k, floor) = (
        num(job, "rt_logp_k"),
        Some(num(job, "rt_logp_floor"))
            .filter(|f| *f > 0.0)
            .unwrap_or(if grad.is_some() { 3.0 } else { 1.0 }),
    );
    let y_of = move |rt: f64| grad.as_ref().map_or(rt, |g| g.at(rt));
    let terms = param(job, "rt_logp_terms").and_then(Value::bool) == Some(true);
    let points: Vec<CalPoint> = std_rows
        .iter()
        .filter_map(|(s, rt)| {
            Some(CalPoint {
                logp: LogPValues::from_smiles(s)?,
                y: Some(y_of(*rt)),
            })
        })
        .collect();
    let model = calibrate(&points, k, floor, MIN_N);
    if model.fit.is_none() {
        return Err(bad("err.flow.rtpredict.standards")
            .with("n", model.n)
            .with("min", MIN_N));
    }
    Ok(Box::new(move |smiles, obs| {
        let Some(lv) = LogPValues::from_smiles(smiles) else {
            return Verdict {
                pred: None,
                resid: None,
                ok: None,
                terms: None,
            };
        };
        let c = check(&model, &lv, obs.map(&y_of), k, floor);
        let t = if terms {
            check_terms(&model, &lv, obs.map(&y_of))
        } else {
            None
        };
        Verdict {
            pred: c.pred,
            resid: c.resid,
            ok: c.ok,
            terms: t,
        }
    }))
}

fn flag(b: Option<bool>) -> &'static str {
    match b {
        Some(true) => "true",
        Some(false) => "false",
        None => "null",
    }
}

/// The direction of the RT change against the parent, read as a polarity by the phase of the column (`phase`, `column`, `lc_gradient`; unknown, so no direction, unless they say
/// otherwise), and whether it agrees with the change of logP. A phase that does not order by polarity gives no direction.
fn direction(o: &mut Out, job: Params, p: &Parent, delta: f64, rt: Option<f64>) {
    let Some((prt, rt)) = p.rt.zip(rt) else {
        return;
    };
    let lc = Lc::resolve(
        &text_of(job, "phase"),
        &text_of(job, "column"),
        &text_of(job, "lc_gradient"),
    );
    let seen = lc.phase.side(rt - prt, num(job, "rt_margin"));
    let name = match seen {
        Dir::MorePolar => "more_polar",
        Dir::LessPolar => "less_polar",
        Dir::Free => "free",
    };
    o.raw(",\"rt_dir\":").str(name).raw(",\"rt_dir_agrees\":");
    o.raw(flag(seen.agrees(delta, num(job, "polarity_margin"))));
}

fn write_hit(o: &mut Out, h: &Value, v: &Verdict, windowed: bool, in_b: bool) {
    o.raw("{\"query\":")
        .str(h.get("query").and_then(Value::str).unwrap_or(""));
    for (key, val) in h
        .entries()
        .iter()
        .filter(|(k, _)| k != "query" && !OWN.contains(&k.as_str()))
    {
        o.raw(",").str(key).raw(":");
        json::write_value(o, val);
    }
    let r4 = |x: Option<f64>| x.map(|x| round(x, 4));
    if in_b {
        o.raw(",\"rt_unit\":\"%B\"");
    }
    o.raw(",\"rt_pred\":")
        .opt(r4(v.pred))
        .raw(",\"rt_resid\":")
        .opt(r4(v.resid));
    if windowed {
        o.raw(",\"rt_ok\":").raw(flag(v.ok));
    }
    if let Some(t) = &v.terms {
        o.raw(",\"score_terms\":");
        t.write(o);
    }
}

/// Queries in the order they first appear, each one's hits by smallest residual (a hit with none last), ties in file order.
fn sort_by_residual(rows: &mut [Row]) {
    let mut seen: Vec<String> = Vec::new();
    for r in rows.iter() {
        if !seen.contains(&r.1) {
            seen.push(r.1.clone());
        }
    }
    let rank = |q: &str| seen.iter().position(|s| s == q);
    let key = |r: &Row| r.2.unwrap_or(f64::INFINITY);
    rows.sortc_by(|a, b| {
        rank(&a.1)
            .cmp(&rank(&b.1))
            .then(key(a).total_cmp(&key(b)))
            .then(a.0.cmp(&b.0))
    });
}

/// Runs the step with the parameters `job` and the algorithm `algorithm` (`logp_window`, the default, or `forest`) on the candidates JSON, the standards CSV
/// (`smiles,rt`) and the optional observed RTs (`query,rt`).
pub fn rtpredict_text(
    job: Params,
    algorithm: &str,
    candidates: &[u8],
    standards: &[u8],
    queries: &[u8],
) -> Result<String> {
    let doc = json::parse(candidates).map_err(|_| bad("err.flow.rtpredict.candidates"))?;
    let hits = doc
        .get("hits")
        .map(Value::arr)
        .ok_or_else(|| bad("err.flow.rtpredict.candidates"))?;
    let observed: HashMap<String, f64> = pairs(&String::from_utf8_lossy(queries), "query", "rt")
        .into_iter()
        .collect();
    let drop = param(job, "drop_outside").and_then(Value::bool) == Some(true);
    if drop && algorithm != "logp_window" {
        return Err(bad("err.flow.rtpredict.window"));
    }
    let (judge, parent) = (judge_of(job, algorithm, standards)?, parent_of(job)?);
    let in_b = algorithm == "logp_window" && gradient_of(job)?.is_some();
    let mut rows: Vec<Row> = Vec::new();
    for (idx, h) in hits.iter().enumerate() {
        let query = h
            .get("query")
            .and_then(Value::str)
            .unwrap_or("")
            .to_string();
        let smiles = h.get("smiles").and_then(Value::str).unwrap_or("");
        let obs = observed
            .get(&query)
            .copied()
            .or_else(|| h.get("rt").and_then(Value::f64));
        let v = judge(smiles, obs);
        if drop && v.ok == Some(false) {
            continue;
        }
        let mut o = Out::default();
        let windowed = algorithm == "logp_window";
        write_hit(&mut o, h, &v, windowed, windowed && in_b);
        if let (Some(p), Some(lv)) = (&parent, LogPValues::from_smiles(smiles)) {
            let delta = lv.crippen.unwrap_or(0.0) - p.logp;
            o.raw(",\"delta_logp\":").num(round(delta, 2));
            direction(&mut o, job, p, delta, obs);
        }
        o.raw("}");
        rows.push((idx, query, v.resid.map(f64::abs), o.0));
    }
    if text_of(job, "order") == "residual" {
        sort_by_residual(&mut rows);
    }
    let mut out = Out::default();
    out.raw("{\"format\":\"candidates/1\",\"step\":\"rt.predict@1\",\"algorithm\":")
        .str(algorithm)
        .raw(",\"hits\":[");
    for (i, r) in rows.iter().enumerate() {
        out.raw(if i > 0 { "," } else { "" }).raw(&r.3);
    }
    out.raw("]}");
    Ok(out.0)
}
