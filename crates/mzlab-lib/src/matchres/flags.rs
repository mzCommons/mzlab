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
    let (a, b) = (res.compounds.first()?, res.compounds.get(1)?);
    let gap = a.spectra.first()?.score - b.spectra.first()?.score;
    (gap < LEAD_MARGIN).then(|| Item {
        kind: "lead",
        mz: 0.0,
        value: Some(gap),
        label: b.name.clone(),
    })
}

/// The adduct the observed precursor is: the library's when the table has it, else the polarity's default.
fn adduct_of(name: &str, pol: i8) -> Option<usize> {
    let by = |n: &str| ADDUCTS.iter().position(|a| a.0 == n);
    by(name).or_else(|| by(if pol < 0 { "[M-H]-" } else { "[M+H]+" }))
}

fn adducts(ms1: &Peaks, best: &str, prec: f64, pol: i8, tol: Tol) -> Vec<Item> {
    let Some(me) = adduct_of(best, pol) else {
        return Vec::new();
    };
    let sign = ADDUCTS[me].3;
    let neutral = (prec - ADDUCTS[me].2) / ADDUCTS[me].1;
    let top = base(ms1);
    let mut out = Vec::new();
    for (k, a) in ADDUCTS
        .iter()
        .enumerate()
        .filter(|(k, a)| *k != me && a.3 == sign)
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

/// Sets the flags of the best compound on `res`; `prec` is the observed precursor and `tol` the request's precursor window.
pub fn tag(res: &mut MatchResult, req: &Req, prec: f64, pol: i8, tol: Tol) {
    let Some(best) = res.compounds.first() else {
        return;
    };
    let mut checked = vec!["lead"];
    let mut items: Vec<Item> = lead(res).into_iter().collect();
    if let Some(ms1) = req.ms1.as_ref().filter(|_| res.hr) {
        let name = best.spectra.first().map_or("", |s| s.adduct.as_str());
        items.extend(in_source(ms1, prec, tol));
        items.extend(adducts(ms1, name, prec, pol, tol));
        checked.extend(["in_source", "adduct"]);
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
mod tests {
    use super::*;

    fn p(mz: &[f64], it: &[f64]) -> Peaks {
        Peaks {
            mz: mz.to_vec(),
            it: it.to_vec(),
        }
    }

    #[test]
    fn the_request_needs_the_switch_and_equal_lists() {
        let on = serde_json::json!({"flags": true, "ms1": {"mz": [1.0], "it": [2.0]}});
        assert!(matches!(
            parse(&on),
            Some(Ok(Req {
                ms1: Some(_),
                blank: None
            }))
        ));
        assert!(parse(&serde_json::json!({"ms1": {"mz": [1.0], "it": [2.0]}})).is_none());
        let bad = serde_json::json!({"flags": true, "blank": {"mz": [1.0, 2.0], "it": [2.0]}});
        assert_eq!(parse(&bad), Some(Err("blank")));
    }

    #[test]
    fn a_sodium_ion_of_the_same_mass_co_elutes() {
        let neutral = 300.1;
        let prec = neutral + PROTON;
        let ms1 = p(
            &[prec, neutral + ATOM_NA - ELECTRON, 500.0],
            &[1000.0, 400.0, 3.0],
        );
        let a = adducts(&ms1, "[M+H]+", prec, 1, Tol::Ppm(10.0));
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].label, "[M+Na]+");
        assert!((a[0].value.unwrap() - 0.4).abs() < 1e-9);
    }

    #[test]
    fn a_water_adduct_above_the_precursor_is_an_in_source_candidate() {
        let ms1 = p(&[250.0, 268.010565], &[10.0, 1000.0]);
        let a = in_source(&ms1, 250.0, Tol::Ppm(10.0));
        assert_eq!((a.len(), a[0].label.as_str()), (1, "H2O"));
        // a peak at the noise level does not count
        assert!(in_source(
            &p(&[250.0, 268.010565], &[1000.0, 1.0]),
            250.0,
            Tol::Ppm(10.0)
        )
        .is_empty());
    }

    #[test]
    fn the_blank_gives_its_ratio_to_the_sample() {
        let b = p(&[301.1073], &[50.0]);
        let s = p(&[301.1073], &[1000.0]);
        let i = blank(&b, Some(&s), 301.1073, Tol::Ppm(10.0)).unwrap();
        assert!((i.value.unwrap() - 0.05).abs() < 1e-9);
        assert!(blank(&b, None, 400.0, Tol::Ppm(10.0)).is_none());
        assert_eq!(blank(&b, None, 301.1073, Tol::Da(0.5)).unwrap().value, None);
    }
}
