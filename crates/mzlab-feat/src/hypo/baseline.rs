//! `baseline/1`: the aquatic toxicity a structure has from being a molecule at all, for a product that no record names. From the Crippen logP of the SMILES and
//! one published equation for non-polar narcosis: no model of anyone else is bundled, nothing is downloaded and no measurement is implied. The value is a floor,
//! never a verdict: a compound that reacts with its target, or acts on one, is more toxic than this, so each structure also carries the alerts that say the floor
//! is the wrong number for it. Columns added to a table end in `_pred`, like every other prediction.

use super::biot::{col, records};
use super::ecosar_io::{csv_line, skipped_json, structures_of};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, round, Out, Value};
use mzlab_mol::{read_target, SubOptions, SubQuery};

pub const FORMAT: &str = "baseline/1";
/// The equation, its reference and what it is worth, in every provenance and in the output.
pub const MODEL: &str = "non-polar narcosis: log LC50(mol/L) = -0.846 logKow - 1.390 (Veith, Call & Brooke 1983, Can. J. Fish. Aquat. Sci. 40, 743-748; fathead minnow 96 h, n=58), Kow from the Crippen logP of the structure";
/// The columns added to a joined table.
pub const COLUMNS: [&str; 3] = [
    "baseline_fish_lc50_mg_l_pred",
    "baseline_logp_pred",
    "baseline_provenance",
];
/// Above this logP the equation is out of its acute domain (the cutoff ECOSAR states for acute endpoints).
const LOGP_MAX: f64 = 5.0;
/// Above this molecular weight uptake is taken as negligible and no aquatic QSAR of this kind is used.
const MW_MAX: f64 = 1000.0;

/// What a group says about the mode of action: `polar` narcotics are a few times more toxic than the floor, the rest can be orders more.
const POLAR: &str = "polar narcosis: a few times more toxic than this floor";
const REACTIVE: &str = "reacts or acts on a target: can be orders more toxic than this floor";

/// The groups looked for, as substructure queries (`mzlab_mol::SubQuery`), with what each one means. Short on purpose: a group here has to change how the number
/// is read, and the Verhaar classes it follows are named in `docs/agenti/baseline.md`.
const ALERTS: [(&str, &str, &str); 8] = [
    ("phenol or aryl O", "Oc1ccccc1", POLAR),
    ("aromatic N", "Nc1ccccc1", POLAR),
    ("epoxide", "C1CO1", REACTIVE),
    ("Michael acceptor", "C=CC=O", REACTIVE),
    ("organophosphorus ester", "OP(=O)O", REACTIVE),
    ("carbamate", "OC(=O)N", REACTIVE),
    ("isothiocyanate", "N=C=S", REACTIVE),
    ("nitrile", "C#N", REACTIVE),
];

/// One structure with its descriptors, its estimate and its alerts.
struct Row {
    id: String,
    smiles: String,
    logp: Option<f64>,
    mw: Option<f64>,
    mg_l: Option<f64>,
    domain: &'static str,
    alerts: Vec<(&'static str, &'static str)>,
}

/// The estimate in mg/L, or why there is none: `in` with a value, else `no_structure`, `logp_above_5` or `mw_above_1000`.
fn estimate(logp: Option<f64>, mw: Option<f64>) -> (Option<f64>, &'static str) {
    let (Some(logp), Some(mw)) = (logp, mw) else {
        return (None, "no_structure");
    };
    if logp > LOGP_MAX {
        return (None, "logp_above_5");
    }
    if mw > MW_MAX {
        return (None, "mw_above_1000");
    }
    // the equation gives mol/L; mg/L is that times the molar mass
    let mol_l = libm::pow(10.0, -0.846 * logp - 1.390);
    (Some(round(mol_l * mw * 1000.0, 4)), "in")
}

/// The groups of `ALERTS` that occur in the structure, in the order of the list.
fn alerts_of(smiles: &str) -> Vec<(&'static str, &'static str)> {
    let Ok(target) = read_target(smiles) else {
        return Vec::new();
    };
    let opts = SubOptions {
        max_matches: 1,
        ..SubOptions::default()
    };
    ALERTS
        .iter()
        .filter(|(_, query, _)| {
            SubQuery::from_text(query)
                .and_then(|q| q.matches(&target, &opts))
                .is_ok_and(|m| !m.is_empty())
        })
        .map(|(name, _, mode)| (*name, *mode))
        .collect()
}

/// «Baseline estimate ...; QSAR prediction, not a measurement; a floor ...; alerts: ...».
fn provenance(r: &Row) -> String {
    let head = match r.mg_l {
        Some(_) => "Baseline estimate".to_string(),
        None => format!("No baseline estimate ({})", r.domain),
    };
    let alerts = if r.alerts.is_empty() {
        "no group of the list".to_string()
    } else {
        r.alerts
            .iter()
            .map(|(n, m)| format!("{n} ({m})"))
            .collect::<Vec<_>>()
            .join("; ")
    };
    format!(
        "{head}; {MODEL}; QSAR prediction, not a measurement; the floor of aquatic toxicity, never the whole of it; alerts: {alerts}"
    )
}

/// The rows of a structures table, each with its descriptors, estimate and alerts.
fn rows_of(structures: &[(String, String)]) -> Vec<Row> {
    structures
        .iter()
        .map(|(id, smiles)| {
            // the heaviest component of a salt or a mixture carries the structure
            let d = smiles
                .split('.')
                .filter_map(|p| Some(mzlab_mol::Mol::from_smiles(p).ok()?.descriptors()))
                .filter(|d| d.mw.is_some())
                .max_by(|a, b| a.mw.partial_cmp(&b.mw).unwrap());
            let (logp, mw) = d.map_or((None, None), |d| {
                (Some(round(d.logp, 2)), d.mw.map(|m| round(m, 2)))
            });
            let (mg_l, domain) = estimate(logp, mw);
            Row {
                id: id.clone(),
                smiles: smiles.clone(),
                logp,
                mw,
                mg_l,
                domain,
                alerts: alerts_of(smiles),
            }
        })
        .collect()
}

fn num_or_null(o: &mut Out, v: Option<f64>) {
    match v {
        Some(x) => o.num(x),
        None => o.raw("null"),
    };
}

fn row_json(o: &mut Out, r: &Row) {
    o.raw("{\"id\":")
        .str(&r.id)
        .raw(",\"smiles\":")
        .str(&r.smiles)
        .raw(",\"logp\":");
    num_or_null(o, r.logp);
    o.raw(",\"mw\":");
    num_or_null(o, r.mw);
    o.raw(",\"fish_96h_lc50_mg_l\":");
    num_or_null(o, r.mg_l);
    o.raw(",\"domain\":").str(r.domain).raw(",\"alerts\":[");
    for (i, (name, mode)) in r.alerts.iter().enumerate() {
        o.raw(if i > 0 { ",{\"group\":" } else { "{\"group\":" })
            .str(name)
            .raw(",\"means\":")
            .str(mode)
            .raw("}");
    }
    o.raw("],\"provenance\":").str(&provenance(r)).raw("}");
}

/// The table with the three columns added (matched on the ID column), and the structure IDs that matched no row.
fn join(table: &str, id: Option<&str>, rows: &[Row]) -> Result<(String, Vec<String>)> {
    let recs = records(table);
    let Some((_, head)) = recs.first() else {
        return Err(Error::new("error.baseline.empty"));
    };
    let norm = |s: &str| {
        s.chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase()
    };
    let ic = match id {
        Some(n) => head.iter().position(|h| norm(h) == norm(n)),
        None => col(head, super::ecosar_io::ID_NAMES),
    };
    let Some(ic) = ic else {
        return Err(Error::new("error.baseline.table_id"));
    };
    if head.iter().any(|h| COLUMNS.contains(&h.trim())) {
        return Err(Error::new("error.baseline.exists"));
    }
    let mut out = csv_line(
        &head
            .iter()
            .cloned()
            .chain(COLUMNS.map(String::from))
            .collect::<Vec<_>>(),
    );
    let mut matched = Vec::new();
    for (_, f) in &recs[1..] {
        let mut row = f.clone();
        row.resize(head.len(), String::new());
        let name = row[ic].trim().to_string();
        let r = rows.iter().find(|r| r.id == name);
        if r.is_some() {
            matched.push(name);
        }
        let cell = |v: Option<f64>| v.map_or(String::new(), |x| Out::default().num(x).0.clone());
        row.push(
            r.and_then(|r| r.mg_l)
                .map_or(String::new(), |x| cell(Some(x))),
        );
        row.push(
            r.and_then(|r| r.logp)
                .map_or(String::new(), |x| cell(Some(x))),
        );
        row.push(r.map_or(String::new(), provenance));
        out += &csv_line(&row);
    }
    let unmatched = rows
        .iter()
        .filter(|r| !matched.contains(&r.id))
        .map(|r| r.id.clone())
        .collect();
    Ok((out, unmatched))
}

/// `baseline/1` for a structures table (a SMILES column, an optional ID column); with `table` the same values joined to its rows as the three `COLUMNS`.
pub fn baseline_json(structures: &str, table: Option<&str>, id: Option<&str>) -> Result<String> {
    let (kept, skipped, rows) = structures_of(
        structures,
        [
            "error.baseline.empty",
            "error.baseline.columns",
            "error.baseline.none",
        ],
    )?;
    let list = rows_of(&kept);
    let mut o = Out::default();
    o.raw("{\"format\":")
        .str(FORMAT)
        .raw(",\"model\":")
        .str(MODEL)
        .raw(",\"kind\":\"prediction\",\"rows\":")
        .int(rows as i64)
        .raw(",");
    skipped_json(&mut o, &skipped);
    o.raw(",\"structures\":[");
    for (i, r) in list.iter().enumerate() {
        if i > 0 {
            o.raw(",");
        }
        row_json(&mut o, r);
    }
    o.raw("]");
    if let Some(t) = table {
        let (text, unmatched) = join(t, id, &list)?;
        o.raw(",\"table\":").str(&text).raw(",\"unmatched\":[");
        for (i, u) in unmatched.iter().enumerate() {
            if i > 0 {
                o.raw(",");
            }
            o.str(u);
        }
        o.raw("]");
    }
    o.raw("}");
    Ok(o.0)
}

/// The route of the CLI (`mol baseline`), the molkit `.wasm` (`baseline`) and the app (`feat/grafo`, kind `baseline`): a request
/// `{"structures": TABLE, "table"?: TABLE, "id"?: COLUMN}` gives the same bytes everywhere.
pub fn baseline_text(request: &str) -> Result<String> {
    let bad = || Error::new("error.baseline.request");
    let v = parse(request.as_bytes()).map_err(|_| bad())?;
    let text = |k: &str| v.get(k).and_then(Value::str);
    let structures = text("structures").ok_or_else(bad)?;
    baseline_json(structures, text("table"), text("id"))
}
