//! Warning flags under the best candidate (LIB-RED-FLAGS, #4800): what argues against it, or for the molecular ion, said with a number and never as a verdict.
//! Only information: no score, order or filter changes, and no compound is hidden.
//!
//! Request: `flags: true` turns it on (off by default, so a result without it keeps its bytes). `ms1` and `blank` are `{"mz":[...],"it":[...]}`: the peaks of the
//! survey scan next to the MS2 scan (the ions that co-elute) and those of a blank at the same time; absent, the checks that need them are not run.
//! Answer, written before `"query"`: `"flags":{"inchikey14","checked":[...],"items":[{"kind",...}]}` about `compounds[0]`.
//!
//! Kinds: `lead` (the best compound is ahead of the next structure by less than `LEAD_MARGIN`, the «distinct» gate of `livelli.js`), `in_source` (a heavier co-eluting
//! ion lies one common neutral loss above the precursor), `adduct` (another adduct of the same neutral mass co-elutes: it confirms the molecular ion), `blank`
//! (the precursor is in the blank). At unit resolution only `lead` and `blank` have a meaning, so the adduct and in-source checks are not run.

use serde_json::Value;

use super::MatchResult;
use crate::search::Tol;

/// A lead under this score gap is flagged: the same margin as the «distinct» rule of the identification levels.
pub const LEAD_MARGIN: f64 = 0.05;
/// A co-eluting peak weaker than this fraction of the base peak of its scan is noise, not a companion.
const MIN_REL: f64 = 0.01;
/// Neutral losses of a common in-source fragment: `(name, monoisotopic mass)`.
const LOSSES: &[(&str, f64)] = &[
    ("NH3", 17.026549),
    ("H2O", 18.010565),
    ("CO", 27.994915),
    ("CH3OH", 32.026215),
    ("CO2", 43.989829),
    ("HCOOH", 46.005479),
    ("CH3COOH", 60.021129),
];
// Atom masses (monoisotopic) and the electron: the ions are built from them, so the proton is never a second literal (`elements.rs` is the one place for it).
const ELECTRON: f64 = 5.48579909e-4;
const ATOM_H: f64 = 1.007_825_03;
const ATOM_NA: f64 = 22.989_769_28;
const ATOM_K: f64 = 38.963_706_68;
const ATOM_CL: f64 = 34.968_852_68;
const PROTON: f64 = ATOM_H - ELECTRON;
/// `(adduct, molecules of M, mass added, polarity)`: the ion m/z is `k * M + added`, a singly charged ion.
const ADDUCTS: &[(&str, f64, f64, i8)] = &[
    ("[M+H]+", 1.0, PROTON, 1),
    ("[M+NH4]+", 1.0, 14.003_074 + 4.0 * ATOM_H - ELECTRON, 1),
    ("[M+Na]+", 1.0, ATOM_NA - ELECTRON, 1),
    ("[M+K]+", 1.0, ATOM_K - ELECTRON, 1),
    ("[2M+H]+", 2.0, PROTON, 1),
    ("[M-H]-", 1.0, -PROTON, -1),
    ("[M+Cl]-", 1.0, ATOM_CL + ELECTRON, -1),
    (
        "[M+HCOO]-",
        1.0,
        12.0 + 2.0 * 15.994_914_62 + ATOM_H + ELECTRON,
        -1,
    ),
    (
        "[M+CH3COO]-",
        1.0,
        24.0 + 3.0 * ATOM_H + 2.0 * 15.994_914_62 + ELECTRON,
        -1,
    ),
    ("[2M-H]-", 2.0, -PROTON, -1),
];

/// Peaks of one scan.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Peaks {
    pub mz: Vec<f64>,
    pub it: Vec<f64>,
}

/// What the request asks for.
#[derive(Debug, Clone, PartialEq)]
pub struct Req {
    pub ms1: Option<Peaks>,
    pub blank: Option<Peaks>,
}

/// One flag.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub kind: &'static str,
    /// The m/z of the companion ion (heavier ion, adduct ion, blank peak); 0 for `lead`.
    pub mz: f64,
    /// `lead`: the score gap; `in_source` and `adduct`: the companion's intensity relative to the base peak of the survey scan; `blank`: blank intensity over the sample's at the precursor.
    pub value: Option<f64>,
    /// The loss (`in_source`), the adduct name (`adduct`) or the name of the next structure (`lead`).
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Flags {
    pub inchikey14: String,
    pub checked: Vec<&'static str>,
    pub items: Vec<Item>,
}

fn peaks(v: &Value, key: &str) -> Result<Option<Peaks>, ()> {
    let Some(p) = v.get(key).filter(|p| !p.is_null()) else {
        return Ok(None);
    };
    let list = |k: &str| -> Result<Vec<f64>, ()> {
        p.get(k)
            .and_then(Value::as_array)
            .ok_or(())?
            .iter()
            .map(|x| x.as_f64().filter(|n| n.is_finite()).ok_or(()))
            .collect()
    };
    let (mz, it) = (list("mz")?, list("it")?);
    if mz.len() != it.len() {
        return Err(());
    }
    Ok(Some(Peaks { mz, it }))
}

/// `None` when the request does not turn the flags on; `Some(Err(name))` for a `ms1` or `blank` that is not `{mz, it}` of equal length.
pub fn parse(v: &Value) -> Option<Result<Req, &'static str>> {
    if !v.get("flags").and_then(Value::as_bool).unwrap_or(false) {
        return None;
    }
    Some(match (peaks(v, "ms1"), peaks(v, "blank")) {
        (Ok(ms1), Ok(blank)) => Ok(Req { ms1, blank }),
        (Err(()), _) => Err("ms1"),
        (_, Err(())) => Err("blank"),
    })
}

/// The peak of `p` within `win` of `mz` with the highest intensity: `(m/z, intensity)`.
fn nearest(p: &Peaks, mz: f64, win: f64) -> Option<(f64, f64)> {
    p.mz.iter()
        .zip(&p.it)
        .filter(|(m, _)| (**m - mz).abs() <= win)
        .map(|(m, i)| (*m, *i))
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

fn base(p: &Peaks) -> f64 {
    p.it.iter().copied().fold(0.0, f64::max)
}

fn lead(res: &MatchResult) -> Option<Item> {
    let mut eligible = res.compounds.iter().filter_map(|c| {
        c.spectra
            .iter()
            .find(|s| s.charge.status() != "mismatch")
            .map(|s| (c, s))
    });
    let (_, x) = eligible.next()?;
    let (b, y) = eligible.next()?;
    // an entropy and a modified cosine have no gap between them
    if x.score_kind != y.score_kind {
        return None;
    }
    let gap = x.score - y.score;
    (gap < LEAD_MARGIN).then(|| Item {
        kind: "lead",
        mz: 0.0,
        value: Some(gap),
        label: b.name.clone(),
    })
}

/// The adduct the observed precursor is: the library's, also written `M+Na` or `[M+Na]1+`, else (the library names none) the polarity's default. `None` when no polarity is stated either, and for an
/// adduct the table does not hold (`[M-H2O+H]+`): its neutral mass is not known, and taking it for the default one would name ions of another mass.
fn adduct_of(name: &str, pol: i8) -> Option<usize> {
    let default = match pol {
        0 => "",
        p if p < 0 => "[M-H]-",
        _ => "[M+H]+",
    };
    let name = if name.trim().is_empty() {
        default
    } else {
        name.trim()
    };
    let body = |n: &str| -> String {
        let n = n.trim_start_matches('[');
        let n = n.split(']').next().unwrap_or(n);
        match n {
            "M+FA-H" | "M+HCOOH-H" => "M+HCOO".into(),
            "M+Hac-H" | "M+HAc-H" | "M+CH3COOH-H" => "M+CH3COO".into(),
            _ => n.into(),
        }
    };
    // two or more charges: another mass
    let tail = name.split(']').nth(1).unwrap_or("");
    if !matches!(tail, "" | "+" | "-" | "1+" | "1-") {
        return None;
    }
    let want = body(name);
    ADDUCTS.iter().position(|a| body(a.0) == want)
}

/// The other adducts of the neutral mass that `ion` (an m/z read as `name`) stands for; the peak of the observed precursor `prec` is not one of them.
fn adducts(ms1: &Peaks, name: &str, (ion, prec): (f64, f64), pol: i8, tol: Tol) -> Vec<Item> {
    let Some(me) = adduct_of(name, pol) else {
        return Vec::new();
    };
    let sign = ADDUCTS[me].3;
    let neutral = (ion - ADDUCTS[me].2) / ADDUCTS[me].1;
    let own = |a: &(&str, f64, f64, i8)| {
        let at = a.1 * neutral + a.2;
        (at - prec).abs() <= tol.window(at).max(5e-4)
    };
    let top = base(ms1);
    let mut out = Vec::new();
    for (k, a) in ADDUCTS
        .iter()
        .enumerate()
        .filter(|(_, a)| a.3 == sign && !own(a))
    {
        let at = a.1 * neutral + a.2;
        if let Some((m, i)) =
            nearest(ms1, at, tol.window(at).max(5e-4)).filter(|(_, i)| *i >= MIN_REL * top)
        {
            out.push(Item {
                kind: "adduct",
                mz: m,
                value: Some(i / top),
                label: ADDUCTS[k].0.to_string(),
            });
        }
    }
    out
}

fn in_source(ms1: &Peaks, prec: f64, tol: Tol) -> Vec<Item> {
    let top = base(ms1);
    let mut out = Vec::new();
    for (name, loss) in LOSSES {
        let at = prec + loss;
        if let Some((m, i)) =
            nearest(ms1, at, tol.window(at).max(5e-4)).filter(|(_, i)| *i >= MIN_REL * top)
        {
            out.push(Item {
                kind: "in_source",
                mz: m,
                value: Some(i / top),
                label: (*name).to_string(),
            });
        }
    }
    out
}

fn blank(b: &Peaks, ms1: Option<&Peaks>, prec: f64, tol: Tol) -> Option<Item> {
    let win = tol.window(prec).max(5e-4);
    let (m, i) = nearest(b, prec, win).filter(|(_, i)| *i > 0.0)?;
    let sample = ms1
        .and_then(|s| nearest(s, prec, win))
        .map(|(_, s)| s)
        .filter(|s| *s > 0.0);
    Some(Item {
        kind: "blank",
        mz: m,
        value: sample.map(|s| i / s),
        label: String::new(),
    })
}

/// Sets the flags of the best compound on `res`; `prec` is the observed precursor and `tol` the request's precursor window. `moved` is the precursor searched when
/// the request read the ion as another adduct (`adduct`): the m/z of the polarity's default one, whatever the library spectrum is written as.
pub fn tag(res: &mut MatchResult, req: &Req, (prec, moved): (f64, Option<f64>), pol: i8, tol: Tol) {
    let Some(best) = res.compounds.first() else {
        return;
    };
    let mut checked = vec!["lead"];
    let mut items: Vec<Item> = lead(res).into_iter().collect();
    if let Some(ms1) = req.ms1.as_ref().filter(|_| res.hr) {
        let name = best.spectra.first().map_or("", |s| s.adduct.as_str());
        items.extend(in_source(ms1, prec, tol));
        let (name, ion) = moved.map_or((name, prec), |m| ("", m));
        checked.push("in_source");
        if adduct_of(name, pol).is_some() {
            items.extend(adducts(ms1, name, (ion, prec), pol, tol));
            checked.push("adduct");
        }
    }
    if let Some(b) = &req.blank {
        items.extend(blank(b, req.ms1.as_ref(), prec, tol));
        checked.push("blank");
    }
    res.flags = Some(Flags {
        inchikey14: best.inchikey14.clone(),
        checked,
        items,
    });
}

fn s(x: &str) -> String {
    serde_json::to_string(x).unwrap_or_else(|_| "\"\"".into())
}

/// `,"flags":{...}` written before `"query"`; empty when the request did not ask or there was no compound.
pub fn json(f: &Option<Flags>) -> String {
    let Some(f) = f else { return String::new() };
    let checked: Vec<String> = f.checked.iter().map(|c| s(c)).collect();
    let items: Vec<String> = f
        .items
        .iter()
        .map(|i| {
            let v = i.value.map_or("null".to_string(), |v| format!("{v}"));
            format!(
                "{{\"kind\":{},\"mz\":{},\"value\":{v},\"label\":{}}}",
                s(i.kind),
                i.mz,
                s(&i.label)
            )
        })
        .collect();
    format!(
        ",\"flags\":{{\"inchikey14\":{},\"checked\":[{}],\"items\":[{}]}}",
        s(&f.inchikey14),
        checked.join(","),
        items.join(",")
    )
}

#[cfg(test)]
#[path = "flags_tests.rs"]
mod tests;
