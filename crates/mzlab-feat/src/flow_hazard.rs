//! The text of `annot.hazard@1` (`tiers`): each named identity of an `annot/1` text gets its acute and chronic aquatic hazard record (T1 to T5), read from the
//! snapshots the plan gives (`compound_registry.csv`, `registry_members.csv` and, when present, `ecotox_curated.csv`, `ecotox_structures.csv`, `ecotox_values.csv`,
//! `ecosar_endpoints.csv`). No network. `flow run` (`mzlab-cli`) and the browser (`attributio-all` .wasm) run this one function.

use crate::attributio::tox::hazard::{coverage, record, HazardData, HazardRecord};
use crate::attributio::tox::snapshot::{
    read_curated, read_ecosar, read_ecotox_values, read_identity_members, read_overrides,
    read_registry,
};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, write_value, Out, Value};

/// The snapshot files of the step, in the order the block of the output lists them; the first two are required.
const SNAPSHOTS: [&str; 6] = [
    "compound_registry.csv",
    "registry_members.csv",
    "ecotox_curated.csv",
    "ecotox_structures.csv",
    "ecotox_values.csv",
    "ecosar_endpoints.csv",
];

/// The parameters of the step.
pub struct Params {
    /// The campaign whose registry members name the identities; empty: every campaign.
    pub campaign: String,
}

impl Params {
    /// From the resolved parameters of the step.
    pub fn from_params(p: &[(String, Value)]) -> Params {
        let campaign = p
            .iter()
            .find(|(k, _)| k == "campaign")
            .and_then(|(_, v)| v.str())
            .unwrap_or("")
            .trim()
            .to_string();
        Params { campaign }
    }

    /// The same from the parameters as JSON (the browser).
    pub fn from_json(text: &str) -> Result<Params> {
        match json::parse(text.as_bytes())? {
            Value::Obj(o) => Ok(Params::from_params(&o)),
            _ => Ok(Params::from_params(&[])),
        }
    }
}

fn load(files: &[(&str, &[u8])]) -> Result<HazardData> {
    let find = |name: &str| files.iter().find(|(n, _)| *n == name).map(|(_, b)| *b);
    let text = |name: &str| -> Result<Option<String>> {
        find(name)
            .map(|b| {
                String::from_utf8(b.to_vec()).map_err(|_| {
                    Error::new("err.flow.hazard.snapshot")
                        .with("file", name)
                        .with("reason", "not UTF-8")
                })
            })
            .transpose()
    };
    let need = |name: &str| -> Result<String> {
        text(name)?.ok_or_else(|| Error::new("err.flow.hazard.missing").with("file", name))
    };
    let bad = |name: &str, e: &dyn std::fmt::Debug| {
        Error::new("err.flow.hazard.snapshot")
            .with("file", name)
            .with("reason", format!("{e:?}"))
    };
    let mut d = HazardData {
        registry: read_registry(&need(SNAPSHOTS[0])?).map_err(|e| bad(SNAPSHOTS[0], &e))?,
        members: read_identity_members(&need(SNAPSHOTS[1])?).map_err(|e| bad(SNAPSHOTS[1], &e))?,
        ..HazardData::default()
    };
    if let Some(t) = text(SNAPSHOTS[2])? {
        d.curated = read_curated(&t).map_err(|e| bad(SNAPSHOTS[2], &e))?;
    }
    if let Some(t) = text(SNAPSHOTS[3])? {
        d.overrides = read_overrides(&t).map_err(|e| bad(SNAPSHOTS[3], &e))?;
    }
    if let Some(t) = text(SNAPSHOTS[4])? {
        d.values = read_ecotox_values(&t).map_err(|e| bad(SNAPSHOTS[4], &e))?;
    }
    if let Some(t) = text(SNAPSHOTS[5])? {
        d.ecosar = read_ecosar(&t).map_err(|e| bad(SNAPSHOTS[5], &e))?;
    }
    Ok(d)
}

/// The level of a row (`"2a"`, `"3"`, ...) as the number the record asks for.
fn level_of(row: &Value) -> Option<i64> {
    let v = row.get("level")?;
    match v.str() {
        Some(s) => s.trim().chars().next()?.to_digit(10).map(i64::from),
        None => v.f64().map(|n| n as i64),
    }
}

fn write_record(o: &mut Out, r: &HazardRecord) {
    let s = |o: &mut Out, k: &str, v: &str| {
        o.raw(",\"").raw(k).raw("\":").str(v);
    };
    o.raw("{\"blocks\":").str(&r.blocks);
    s(o, "structure_basis", &r.structure_basis);
    s(o, "acute", &r.acute);
    s(o, "acute_tier", &r.acute_tier);
    s(o, "acute_basis", &r.acute_basis);
    s(o, "chronic", &r.chronic);
    s(o, "chronic_tier", &r.chronic_tier);
    s(o, "chronic_basis", &r.chronic_basis);
    s(o, "chronic_route", &r.chronic_route);
    s(o, "degradability", &r.degradability);
    s(o, "ecosar_classes", &r.ecosar_classes);
    o.raw(",\"log_kow\":").opt(r.log_kow);
    s(o, "caveat", &r.caveat);
    s(o, "cross_check", &r.cross_check);
    o.raw("}");
}

/// Runs the step on an `annot/1` text and the snapshot files (name, bytes); returns the `annot/1` text with the `hazard` record of every named row and the
/// `hazard` block (campaign, SHA-256 of each snapshot read, counts per category and tier).
pub fn hazard_text(p: &Params, annot: &[u8], files: &[(&str, &[u8])]) -> Result<String> {
    let d = load(files)?;
    let v = json::parse(annot)?;
    if v.get("format").and_then(Value::str) != Some("annot/1") {
        return Err(Error::new("err.flow.hazard.annot"));
    }
    let rows = v.get("rows").map(Value::arr).unwrap_or(&[]);
    let campaign = Some(p.campaign.as_str()).filter(|c| !c.is_empty());
    let records: Vec<Option<HazardRecord>> = rows
        .iter()
        .map(|row| {
            let name = row.get("name").and_then(Value::str)?.trim();
            (!name.is_empty()).then(|| record(&d, name, campaign, level_of(row)))
        })
        .collect();
    let done: Vec<HazardRecord> = records.iter().flatten().cloned().collect();
    let mut o = Out::default();
    o.raw("{");
    let mut first = true;
    for (k, val) in v.entries() {
        if matches!(k.as_str(), "rows" | "hazard") {
            continue;
        }
        o.raw(if first { "" } else { "," }).str(k).raw(":");
        first = false;
        write_value(&mut o, val);
    }
    o.raw(",\"hazard\":{\"step\":\"annot.hazard@1\",\"algorithm\":\"tiers\",\"campaign\":")
        .str(&p.campaign)
        .raw(",\"snapshots\":[");
    let mut n = 0;
    for name in SNAPSHOTS {
        let Some((_, b)) = files.iter().find(|(f, _)| *f == name) else {
            continue;
        };
        o.raw(if n > 0 { "," } else { "" })
            .raw("{\"name\":")
            .str(name)
            .raw(",\"sha256\":")
            .str(&mzlab_core::budget::sha256_hex(b))
            .raw("}");
        n += 1;
    }
    o.raw("],\"coverage\":{");
    for (i, (k, c)) in coverage(&done, None).iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .str(k)
            .raw(":")
            .int(*c as i64);
    }
    o.raw("}},\"rows\":[");
    for (k, (row, rec)) in rows.iter().zip(&records).enumerate() {
        o.raw(if k > 0 { ",{" } else { "{" });
        let mut first = true;
        for (f, val) in row.entries() {
            if f == "hazard" {
                continue;
            }
            o.raw(if first { "" } else { "," }).str(f).raw(":");
            first = false;
            write_value(&mut o, val);
        }
        o.raw(if first { "\"hazard\":" } else { ",\"hazard\":" });
        match rec {
            Some(r) => write_record(&mut o, r),
            None => {
                o.raw("null");
            }
        }
        o.raw("}");
    }
    o.raw("]}");
    Ok(o.0)
}
