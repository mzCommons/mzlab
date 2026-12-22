//! The text of `annot.level@1`: the identification level of each query from its library hits (`candidates/1`) and its candidate formulas (`formulas/1`). The rule is
//! `mzlab/web/livelli.js` (`assess`) read from the same data (`data/livelli-1.json`, profile `mzlab`), so the thresholds are never typed twice; `tests/livelli_casi.json` runs the
//! same cases through both. Level 2b is never given: the chemist decides it. Takes bytes and returns the text: `flow run` (`mzlab-cli`) and the browser (`mzlab-attributio-wasm`) run this one function.
//! Level 1 comes only from a standards file of the user (`extra`), and suspect fragments of a `screen/1` give 3a; without them every output is unchanged.

mod extra;
mod state;
mod text;

pub use extra::{Params, Std, Suspect};
pub use text::{level_text, level_text_json, level_text_with, Inputs};

use crate::sortc::SortC;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, Value};

const DATA: &str = include_str!("../../data/livelli-1.json");

/// A hit of a library on one query: the fields of `assess` (`ent` and `cos` are scores of different algorithms and are never mixed).
#[derive(Clone, Debug, Default)]
pub struct Cand {
    pub name: String,
    pub ik: String,
    pub ent: Option<f64>,
    pub cos: Option<f64>,
    pub shared: Option<f64>,
    pub dprec: Option<f64>,
    pub nlib: Option<f64>,
    /// The share of the query's intensity found in the shared peaks (`explained_share` of a `candidates/1` hit); none when the hit does not say.
    pub explained: Option<f64>,
    /// The entropy similarity without the weak unmatched peaks of the query (`entropy_denoised` of a `candidates/1` hit); none when the hit does not say.
    pub ent_denoised: Option<f64>,
}

/// A modified-cosine hit with another precursor mass: a structural analogue.
#[derive(Clone, Debug, Default)]
pub struct Analog {
    pub name: String,
    pub mcos: f64,
    pub delta: f64,
}

/// What is known of one query.
#[derive(Clone, Debug, Default)]
pub struct Evidence {
    pub cands: Vec<Cand>,
    pub analogs: Vec<Analog>,
    pub n_scans: f64,
    pub formula_unique: bool,
    /// The best hit on a standard of the user, when a standards file was given.
    pub std: Option<Std>,
    /// The suspect of `screen/1` with the most listed fragments found in the MS2 of the feature.
    pub suspect: Option<Suspect>,
}

/// A gate of the data file with its outcome.
#[derive(Clone, Debug)]
pub struct GateResult {
    pub id: String,
    pub role: String,
    pub value: Option<f64>,
    pub threshold: f64,
    pub ok: bool,
}

/// The level proposed, why, and the gates of the best hit.
#[derive(Clone, Debug)]
pub struct Assessment {
    pub level: String,
    pub why: &'static str,
    pub best: Option<Cand>,
    pub analog: Option<Analog>,
    pub gates: Vec<GateResult>,
    /// The gates of the standard, when one was matched.
    pub std_gates: Vec<GateResult>,
    pub std: Option<Std>,
    pub suspect: Option<Suspect>,
}

/// The profile `name` of the data file with the thresholds of `over` (key of `thresholds`, value) set on top.
fn profile(name: &str, over: &[(&str, f64)]) -> Result<Value> {
    let mut p = json::parse(DATA.as_bytes())?
        .get("profiles")
        .and_then(|p| p.get(name))
        .cloned()
        .ok_or_else(|| Error::new("err.flow.level.profile").with("profile", name))?;
    if let Value::Obj(o) = &mut p
        && let Some((_, Value::Obj(s))) = o.iter_mut().find(|(k, _)| k == "thresholds")
    {
        for (k, v) in over {
            match s.iter_mut().find(|(n, _)| n == k) {
                Some((_, slot)) => *slot = Value::Num(*v),
                None => s.push(((*k).to_string(), Value::Num(*v))),
            }
        }
    }
    Ok(p)
}

pub(super) fn field(c: &Cand, campo: &str) -> Option<f64> {
    match campo {
        "ent" => c.ent,
        "cos" => c.cos,
        "shared" => c.shared,
        "ppm" => c.dprec,
        "nlib" => c.nlib,
        _ => None,
    }
}

/// The first block of the InChIKey, else the name without punctuation: two hits with the same key are one structure.
pub(super) fn key(c: &Cand) -> String {
    let k: String = c.ik.chars().take(14).collect::<String>().to_uppercase();
    if !k.is_empty() {
        return k;
    }
    let n: String = c
        .name
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    format!("n:{n}")
}

/// The name without the adduct some sources append («… [M+H]+»), case and punctuation; empty for a record with no real name.
fn name_key(name: &str) -> String {
    let mut w: Vec<&str> = name.split_whitespace().collect();
    let adduct = |t: &str| {
        let t = t.strip_prefix('[').unwrap_or(t).as_bytes();
        t.len() >= 2 && (t[0] == b'M' || t[0] == b'm') && (t[1] == b'+' || t[1] == b'-')
    };
    if w.len() > 1 && w.last().is_some_and(|t| adduct(t)) {
        w.pop();
    }
    let n: String = w
        .concat()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    if n.starts_with("unknown") || n == "na" || n == "null" {
        String::new()
    } else {
        n
    }
}

/// One compound: the same first InChIKey block, or the same name (`name_key`); libraries disagree on keys and spelling. JS twin: `same` of livelli.js.
pub(super) fn same(a: &Cand, b: &Cand) -> bool {
    let block = |c: &Cand| c.ik.chars().take(14).collect::<String>().to_uppercase();
    let x = block(a);
    if !x.is_empty() && x == block(b) {
        return true;
    }
    let n = name_key(&a.name);
    !n.is_empty() && n == name_key(&b.name)
}

/// Lead of the first hit over the first one of another compound (infinite when there is none).
fn margin(list: &[Cand], campo: &str) -> Option<f64> {
    let first = list.first()?;
    Some(match list.iter().skip(1).find(|c| !same(first, c)) {
        Some(o) => field(first, campo)? - field(o, campo)?,
        None => f64::INFINITY,
    })
}

pub(super) fn threshold(p: &Value, name: &str) -> f64 {
    p.get("thresholds")
        .and_then(|s| s.get(name))
        .and_then(Value::f64)
        .unwrap_or(f64::NAN)
}

pub(super) fn gate(p: &Value, g: &Value, vals: &dyn Fn(&str) -> Option<f64>) -> GateResult {
    let text = |k: &str| g.get(k).and_then(Value::str).unwrap_or("");
    let mut thr = threshold(p, text("threshold"));
    if let Some(r) = g.get("reduced") {
        let below = r.get("less_than").and_then(Value::f64).unwrap_or(0.0);
        let field = r.get("if_field").and_then(Value::str).unwrap_or("");
        if vals(field).is_some_and(|v| v < below) {
            thr = threshold(p, r.get("threshold").and_then(Value::str).unwrap_or(""));
        }
    }
    let value = vals(text("field")).filter(|v| !v.is_nan());
    let seen = value.map(|v| {
        if g.get("absolute").and_then(Value::bool) == Some(true) {
            v.abs()
        } else {
            v
        }
    });
    let ok = seen.is_some_and(|v| {
        if text("op") == "<=" {
            v <= thr
        } else {
            v >= thr
        }
    });
    GateResult {
        id: text("id").to_string(),
        role: text("role").to_string(),
        value: seen,
        threshold: thr,
        ok,
    }
}

/// The level that the evidence of one query reaches in `profile` (`mzlab`, or `lr` for unit resolution).
pub fn assess(e: &Evidence, name: &str) -> Result<Assessment> {
    assess_with(e, name, &[])
}

/// `assess` with thresholds of the profile replaced (`thresholds` keys, as the Flow parameters do).
pub fn assess_with(e: &Evidence, name: &str, over: &[(&str, f64)]) -> Result<Assessment> {
    let p = profile(name, over)?;
    let score = p
        .get("gates")
        .map(Value::arr)
        .unwrap_or(&[])
        .iter()
        .find(|g| g.get("id").and_then(Value::str) == Some("score"))
        .and_then(|g| g.get("field").and_then(Value::str))
        .unwrap_or("ent")
        .to_string();
    let mut list: Vec<Cand> = e
        .cands
        .iter()
        .filter(|c| field(c, &score).is_some())
        .cloned()
        .collect();
    list.sortc_by(|a, b| cmp_opt(field(b, &score), field(a, &score)));
    let without = p
        .get("without_proofs")
        .and_then(Value::str)
        .unwrap_or("0")
        .to_string();
    let mut res = Assessment {
        level: without.clone(),
        why: "none",
        best: list.first().cloned(),
        analog: None,
        gates: Vec::new(),
        std_gates: Vec::new(),
        std: None,
        suspect: None,
    };
    if let Some(s) = &e.std
        && extra::by_standard(&p, s, &mut res)
    {
        return Ok(res);
    }
    if by_best(&p, e, &list, &score, &mut res) {
        return Ok(res);
    }
    // a suspect never lifts a level above 3 and is out of the capped (unit resolution) profile
    if p.get("cap").is_none() && extra::by_suspect(&p, e, &mut res) {
        return Ok(res);
    }
    let min = threshold(&p, "analog_mcos_min");
    let top = e.analogs.iter().fold(None, |t: Option<&Analog>, a| {
        t.filter(|t| t.mcos >= a.mcos).or(Some(a))
    });
    if let Some(a) = top.filter(|a| a.mcos >= min) {
        res.level = "3b".into();
        res.why = "analogo";
        res.analog = Some(a.clone());
        return Ok(res);
    }
    if e.formula_unique && without == "5" {
        res.level = "4".into();
        res.why = "formula";
        return Ok(res);
    }
    res.why = if res.best.is_some() { "none" } else { "empty" };
    Ok(res)
}

/// The level the best library hit reaches on its own: true when it decides (2a, the cap, 3a), with the gates in `res`.
fn by_best(p: &Value, e: &Evidence, list: &[Cand], score: &str, res: &mut Assessment) -> bool {
    let Some(best) = list.first() else {
        return false;
    };
    let lead = margin(list, score);
    let vals = |f: &str| match f {
        "nScans" => Some(e.n_scans),
        "margin" => lead,
        f => field(best, f),
    };
    res.gates = p
        .get("gates")
        .map(Value::arr)
        .unwrap_or(&[])
        .iter()
        .map(|g| gate(p, g, &vals))
        .collect();
    let bad: Vec<&GateResult> = res.gates.iter().filter(|g| !g.ok).collect();
    if bad.is_empty() {
        let cap = p.get("cap").and_then(Value::str);
        res.level = cap.unwrap_or("2a").to_string();
        res.why = if cap.is_some() { "tetto" } else { "2a" };
        return true;
    }
    if !bad.iter().any(|g| g.role == "source") {
        res.level = "3a".into();
        res.why = "confirm";
        return true;
    }
    let prov = p.get("provisional");
    let from = prov.and_then(|v| v.get("field")).and_then(Value::str);
    let at = prov
        .and_then(|v| v.get("threshold"))
        .and_then(Value::str)
        .map_or(f64::NAN, |s| threshold(p, s));
    let provisional = from.and_then(|f| field(best, f)).is_some_and(|v| v >= at);
    let why = if provisional {
        "provvisorio"
    } else if few_peaks(p, best) {
        "few_peaks"
    } else if noisy(p, best, &bad) {
        "noisy"
    } else {
        return false;
    };
    res.level = "3a".into();
    res.why = why;
    true
}

/// 3a for a match under weak noise (rule of `noisyMatch` in `livelli.js`): the entropy is the only source gate that fails, and it passes `noisy_entropy_min`
/// without the weak unmatched peaks of the query; never 2a. Without the number or the threshold the rule does not apply.
fn noisy(p: &Value, b: &Cand, bad: &[&GateResult]) -> bool {
    bad.iter().all(|g| g.role != "source" || g.id == "score")
        && b.ent_denoised
            .is_some_and(|v| v >= threshold(p, "noisy_entropy_min"))
}

/// 3a for a short library entry (rule of `fewPeaks` in `livelli.js`): precursor in tolerance, enough of its peaks found and enough of the query's intensity explained; never 2a.
/// Without the numbers (a hit with no `library_peaks` or `explained_share`) or without the thresholds in the profile the rule does not apply.
fn few_peaks(p: &Value, b: &Cand) -> bool {
    let t = |k: &str| threshold(p, k);
    let (Some(nlib), Some(explained), Some(shared), Some(ppm)) =
        (b.nlib, b.explained, b.shared, b.dprec)
    else {
        return false;
    };
    nlib <= t("few_peaks_max")
        && shared >= t("few_shared_min")
        && shared / nlib >= t("few_share_min")
        && explained >= t("few_explained_min")
        && ppm.abs() <= t("precursor_ppm_max")
}

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::str).unwrap_or("").to_string()
}

/// The evidence of every query named by a `candidates/1` file, by query id in file order; replicate spectra whose best hit is the same entry count as scans.
pub(super) fn from_hits(docs: &[Value]) -> Vec<(String, Evidence)> {
    let mut all: Vec<(String, Evidence)> = Vec::new();
    for doc in docs {
        for h in doc.get("hits").map(Value::arr).unwrap_or(&[]) {
            // an in silico hit is a hypothesis, never library evidence
            if text(h, "source") == "insilico" {
                continue;
            }
            let id = text(h, "query");
            let n = match all.iter().position(|(q, _)| *q == id) {
                Some(n) => n,
                None => {
                    all.push((id, Evidence::default()));
                    all.len() - 1
                }
            };
            let get = |k: &str| h.get(k).and_then(Value::f64);
            let algorithm = text(h, "algorithm");
            let delta = get("precursor_delta").unwrap_or(0.0);
            let name = text(h, "name");
            if algorithm == "modified_cosine" && delta != 0.0 {
                all[n].1.analogs.push(Analog {
                    name,
                    mcos: get("score").unwrap_or(0.0),
                    delta,
                });
                continue;
            }
            let score = get("score");
            // the tree search scores its MS2 with the entropy similarity too
            let is_entropy = algorithm == "spectral_entropy" || algorithm == "tree";
            all[n].1.cands.push(Cand {
                name,
                ik: text(h, "inchikey"),
                ent: score.filter(|_| is_entropy),
                cos: score.filter(|_| !is_entropy),
                shared: get("shared"),
                dprec: get("mass_ppm"),
                nlib: get("library_peaks"),
                explained: get("explained_share"),
                ent_denoised: get("entropy_denoised"),
            });
        }
    }
    all
}

/// How many candidate formulas each feature or spectrum has in a `formulas/1` file.
pub(super) fn formula_counts(files: &[&[u8]]) -> Result<Vec<(String, usize)>> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for f in files {
        let doc = json::parse(f)?;
        let rows = doc
            .get("features")
            .or_else(|| doc.get("spectra"))
            .map(Value::arr)
            .unwrap_or(&[]);
        for r in rows {
            let id = if r.get("query").is_some() {
                text(r, "query")
            } else {
                text(r, "id")
            };
            let list = r.get("result").unwrap_or(r).get("candidates");
            let n = list.map_or(0, |c| c.arr().len());
            out.retain(|(q, _)| *q != id);
            out.push((id, n));
        }
    }
    Ok(out)
}

pub(super) fn scans_of(rows: &[(String, Evidence)], e: &Evidence) -> f64 {
    let key_of = |e: &Evidence| {
        e.cands
            .iter()
            .filter(|c| c.ent.is_some())
            .max_by(|a, b| cmp_opt(a.ent, b.ent))
            .map(key)
    };
    let mine = key_of(e);
    rows.iter()
        .filter(|(_, o)| mine.is_some() && key_of(o) == mine)
        .count()
        .max(1) as f64
}

fn cmp_opt(a: Option<f64>, b: Option<f64>) -> std::cmp::Ordering {
    a.unwrap_or(f64::NAN).total_cmp(&b.unwrap_or(f64::NAN))
}

#[test]
fn greek_letters_distinguish_competitors() {
    assert_ne!(name_key("α-acid"), name_key("β-acid"));
}

#[cfg(test)]
#[path = "margin_tests.rs"]
mod margin_tests;
