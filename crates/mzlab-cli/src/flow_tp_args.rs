//! The TP option shared by `flow auto` and `flow batch`: the flags `--tp`, `--tp-adduct`, `--tp-max`, `--tp-profile`, `--tp-confirmed` and the look-up of the molecule in the local
//! catalog (no network). The records go into `Options`, so the core compiles the same plan for both commands.

use mzlab_core::error::Error;
use mzlab_core::flow::auto::Options;
use mzlab_core::flow::auto_tp::{Candidate, PolymerReq, TpRequest};
use mzlab_core::json::{self, Value};

use crate::Outcome;

const RULES: &[u8] = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");

fn tp_mut(o: &mut Options) -> &mut TpRequest {
    o.tp.get_or_insert_with(TpRequest::default)
}

fn polymer_mut(o: &mut Options) -> &mut PolymerReq {
    tp_mut(o).polymer.get_or_insert_with(PolymerReq::default)
}

/// A `--tp*` flag: `None` when `flag` is not one; else the result of reading it (`value` gives the word after the flag, when the flag has one).
pub(super) fn flag(
    o: &mut Options,
    flag: &str,
    value: impl FnOnce() -> Result<String, String>,
) -> Option<Result<(), String>> {
    // a run has one molecule: a second value would silently replace the first
    let twice = |set: bool| {
        if set {
            Err(format!("{flag} was given twice: a run has one molecule and one value for each of its options"))
        } else {
            Ok(())
        }
    };
    let tp = |set: fn(&TpRequest) -> bool| twice(o.tp.as_ref().is_some_and(set));
    let polymer = |set: fn(&PolymerReq) -> bool| {
        twice(
            o.tp.as_ref()
                .and_then(|t| t.polymer.as_ref())
                .is_some_and(set),
        )
    };
    let given = match flag {
        "--tp" => tp(|t| !t.query.is_empty()),
        "--tp-adduct" => tp(|t| !t.adduct.is_empty()),
        "--tp-max" => tp(|t| t.max_per_generation != 0),
        "--tp-profile" => tp(|t| !t.profile.is_empty()),
        "--tp-phase" => tp(|t| !t.phase.is_empty()),
        "--tp-column" => tp(|t| !t.column.is_empty()),
        "--tp-gradient" => tp(|t| !t.gradient.is_empty()),
        "--tp-n" => polymer(|p| !p.n.is_empty()),
        "--tp-unit" => polymer(|p| !p.unit.is_empty()),
        "--tp-ends" => polymer(|p| !p.ends.is_empty()),
        "--tp-loss" => polymer(|p| !p.loss.is_empty()),
        _ => Ok(()),
    };
    if let Err(e) = given {
        return Some(Err(e));
    }
    Some(match flag {
        "--tp" => value().map(|v| tp_mut(o).query = v),
        "--tp-adduct" => value().map(|v| tp_mut(o).adduct = v),
        "--tp-max" => value().and_then(|v| {
            let n = v.parse::<u32>().ok().filter(|n| (1..=1000).contains(n));
            n.map(|n| tp_mut(o).max_per_generation = n)
                .ok_or_else(|| "--tp-max needs a whole number from 1 to 1000".to_string())
        }),
        "--tp-profile" => value().map(|v| tp_mut(o).profile = v),
        "--tp-phase" => value().and_then(|v| {
            let v = v.trim().to_ascii_lowercase();
            ["auto", "reversed", "hilic", "other", "unknown"]
                .contains(&v.as_str())
                .then(|| tp_mut(o).phase = v)
                .ok_or_else(|| "--tp-phase is auto, reversed, hilic, other or unknown".to_string())
        }),
        "--tp-column" => value().map(|v| tp_mut(o).column = v),
        "--tp-gradient" => value().map(|v| tp_mut(o).gradient = v),
        // a polymer: `--tp` holds the repeat unit as SMILES with two open ends (or its name with `--tp-unit`), `--tp-n` the chain lengths
        "--tp-n" => value().map(|v| polymer_mut(o).n = v),
        "--tp-unit" => value().map(|v| polymer_mut(o).unit = v),
        "--tp-ends" => value().map(|v| polymer_mut(o).ends = v),
        "--tp-loss" => value().map(|v| polymer_mut(o).loss = v),
        "--tp-confirmed" => {
            tp_mut(o).roles_confirmed = true;
            Ok(())
        }
        _ => return None,
    })
}

/// The pump program of the first of `files` whose own method holds one, as `t:%B;...` (minutes, percent of the organic channel), when the option gives none: the
/// RT pillar checks the phase against it. A file without a method, or a method that is not read, gives nothing and is not an error.
pub(super) fn read_gradient(o: &mut Options, files: &[std::path::PathBuf]) {
    let Some(t) = o.tp.as_mut().filter(|t| t.gradient.is_empty()) else {
        return;
    };
    for file in files.iter().take(3) {
        let m = crate::idx_cache::joining(|| {
            crate::method_cmd::run(vec![file.to_string_lossy().into_owned()])
        });
        if m.code != 0 {
            continue;
        }
        if let Some(g) = json::parse(&m.stdout).ok().and_then(|d| gradient_text(&d)) {
            t.gradient = g;
            return;
        }
    }
}

/// Words that name an organic eluent.
const ORGANIC: [&str; 7] = [
    "acn",
    "acetonitrile",
    "meoh",
    "methanol",
    "isopropanol",
    "ipa",
    "thf",
];

/// Does the eluent of a channel name an organic solvent? A name that says water or a buffer first is not.
fn organic(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    let word = |w: &str| {
        n.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|x| x == w)
    };
    ORGANIC.iter().any(|w| word(w))
        && !n.contains("h2o")
        && !n.contains("h20")
        && !n.contains("water")
}

/// `lc.gradient` of a `file_method/1` document as `t:%B;...`, %B being the organic channel: when the method names the eluent of channel A as organic and
/// the one of B as not, the points are 100 - B. None under two points with a %B.
fn gradient_text(doc: &Value) -> Option<String> {
    let lc = doc.get("lc")?;
    let eluent = |ch: &str| {
        lc.get("eluents")
            .map_or(&[][..], |e| e.arr())
            .iter()
            .find(|e| e.get("channel").and_then(Value::str) == Some(ch))
            .and_then(|e| e.get("name")?.str())
            .map(organic)
    };
    let flip = eluent("A") == Some(true) && eluent("B") == Some(false);
    let pts: Vec<String> = lc
        .get("gradient")?
        .arr()
        .iter()
        .filter_map(|p| {
            let b = p.get("B_pct")?.f64()?;
            Some(format!(
                "{}:{}",
                p.get("t_min")?.f64()?,
                if flip { 100.0 - b } else { b }
            ))
        })
        .collect();
    (pts.len() >= 2).then(|| pts.join(";"))
}

/// The records of the local catalog that answer the typed text exactly (`mol find`, score 0); a formula typed finds no record, it stays a formula.
fn candidates_of(query: &str) -> Result<Vec<Candidate>, Outcome> {
    let o = crate::plain::mol_find_cmd::run(vec![query.into(), "--set".into(), "limit=50".into()]);
    if o.code != 0 {
        return Err(o);
    }
    let doc = json::parse(&o.stdout).map_err(|e| Outcome::fail_error(&e))?;
    let text = |h: &Value, k: &str| h.get(k).and_then(|v| v.str()).unwrap_or("").to_string();
    let typed: String = query.chars().filter(|c| !c.is_whitespace()).collect();
    Ok(doc
        .get("hits")
        .map(|h| h.arr())
        .unwrap_or_default()
        .iter()
        .filter(|h| matches!(h.get("score"), Some(Value::Num(n)) if *n == 0.0))
        .filter(|h| text(h, "formula") != typed)
        .map(|h| Candidate {
            id: text(h, "id"),
            name: text(h, "name"),
            formula: text(h, "formula"),
            smiles: text(h, "smiles"),
            synonyms: vec![query.to_string()],
        })
        .collect())
}

/// The chains of the polymer of the option, to stop on a cell that cannot be read.
fn check_polymer(t: &TpRequest) -> Result<(), Outcome> {
    use mzlab_core::flow::auto_tp::{resolve, Parent};
    let Parent::Polymer(p) = resolve(t) else {
        return Ok(());
    };
    let spec = mzlab_feat::hypo::chains::PolymerSpec {
        name: p.name,
        smiles: p.smiles,
        unit: p.unit,
        n: p.n,
        ends: p.ends,
        loss: p.loss,
    };
    spec.chains()
        .map(|_| ())
        .map_err(|e| Outcome::fail_error(&e))
}

/// The molecule and the gradient of the method of the files, for the plan (`resolve` and `read_gradient`).
pub(super) fn prepare(o: &mut Options, files: &[std::path::PathBuf]) -> Result<(), Outcome> {
    resolve(o)?;
    read_gradient(o, files);
    Ok(())
}

/// Puts the records of the typed molecule into the option (nothing without `--tp`).
pub(super) fn resolve(o: &mut Options) -> Result<(), Outcome> {
    let Some(t) = o.tp.as_mut() else {
        return Ok(());
    };
    if t.query.is_empty() {
        return Err(Outcome::fail_error(&Error::new("err.cli.usage").with(
            "message",
            "--tp needs the molecule: name, synonym, formula or SMILES",
        )));
    }
    if !t.profile.is_empty() {
        // a name the rule file does not have, or a frozen one, stops here and not in the middle of a run
        mzlab_feat::hypo::Rules::parse_profile(RULES, Some(&t.profile))
            .map_err(|e| Outcome::fail_error(&e))?;
    }
    if t.polymer.is_some() {
        // the cells are read now, so a chain length that cannot be read stops before the plan and not in the middle of a run
        return check_polymer(t);
    }
    t.candidates = candidates_of(&t.query)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(a: &str, b: &str) -> Value {
        let e = format!(
            "[{{\"channel\":\"A\",\"name\":\"{a}\"}},{{\"channel\":\"B\",\"name\":\"{b}\"}}]"
        );
        json::parse(format!("{{\"lc\":{{\"gradient\":[{{\"t_min\":0,\"B_pct\":80}},{{\"t_min\":15,\"B_pct\":0}}],\"eluents\":{e}}}}}").as_bytes()).unwrap()
    }

    /// A HILIC method as Agilent writes it: water with a buffer in A, acetonitrile in B, B falling.
    #[test]
    fn the_gradient_is_the_organic_channel_whichever_channel_it_is() {
        assert_eq!(
            gradient_text(&doc("H2O, 5mM AmOAc", "ACN")).as_deref(),
            Some("0:80;15:0")
        );
        assert_eq!(
            gradient_text(&doc("Acetonitrile", "Water + 0.1% FA")).as_deref(),
            Some("0:20;15:100")
        );
        assert_eq!(
            gradient_text(&doc("buffer", "eluent B")).as_deref(),
            Some("0:80;15:0")
        );
        let none =
            json::parse(b"{\"lc\":{\"gradient\":[{\"t_min\":0,\"B_pct\":null}],\"eluents\":[]}}")
                .unwrap();
        assert_eq!(gradient_text(&none), None);
    }
}

#[cfg(test)]
#[path = "flow_tp_args_once_tests.rs"]
mod once_tests;
