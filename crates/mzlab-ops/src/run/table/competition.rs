//! The text of `quant.competition@1`: the runs of a competition experiment (times and areas, or the areas of `quant.targets` joined by file) give the
//! initial rate of each run, the saturation fit of each matrix and the blank and sample difference of the scavenging rate (`kinetics::probe`).

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;
use mzlab_core::kinetics::probe::chain::{chain, read_table, Table};
use mzlab_core::kinetics::probe::contrast::Maximum;

use super::competition_write::document;
use super::kinetics_read::{parse_areas, stem, Area};
use super::quant::param;

/// The units a concentration may be in, with the factor to mol/L.
pub const CONCENTRATION: [(&str, f64); 4] = [("nM", 1e-9), ("uM", 1e-6), ("mM", 1e-3), ("M", 1.0)];
pub const TIME: [&str; 3] = ["s", "min", "h"];
pub const MAXIMUM: [&str; 2] = ["separate", "shared"];

pub(super) struct Set {
    pub(super) maximum: Maximum,
    pub(super) conc_unit: &'static str,
    pub(super) to_molar: f64,
    pub(super) time_unit: &'static str,
    /// In M-1 s-1; 0 = not given.
    pub(super) probe_k: f64,
    pub(super) probe_source: String,
    pub(super) ion: String,
    pub(super) seed: u32,
}

fn bad_param(name: &str, v: &Value) -> Error {
    Error::new("err.flow.competition.param")
        .with("name", name)
        .with("value", mzlab_core::jsonb::write(v))
}

fn chosen(
    params: &[(String, Value)],
    name: &str,
    allowed: &[&str],
    default: usize,
) -> Result<usize> {
    match param(params, name) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => allowed
            .iter()
            .position(|a| v.str() == Some(*a))
            .ok_or_else(|| bad_param(name, v)),
    }
}

fn number(params: &[(String, Value)], name: &str) -> Result<f64> {
    match param(params, name) {
        None | Some(Value::Null) => Ok(0.0),
        Some(v) => v
            .f64()
            .filter(|x| x.is_finite() && *x >= 0.0)
            .ok_or_else(|| bad_param(name, v)),
    }
}

fn string(params: &[(String, Value)], name: &str) -> String {
    param(params, name)
        .and_then(Value::str)
        .unwrap_or("")
        .trim()
        .to_string()
}

fn settings(params: &[(String, Value)]) -> Result<Set> {
    let maximum = [Maximum::Separate, Maximum::Shared][chosen(params, "maximum", &MAXIMUM, 0)?];
    let conc = CONCENTRATION[chosen(params, "conc_unit", &CONCENTRATION.map(|c| c.0), 1)?];
    let time_unit = TIME[chosen(params, "time_unit", &TIME, 1)?];
    let probe_k = number(params, "probe_k")?;
    let probe_source = string(params, "probe_source");
    // a constant with no source cannot be checked by a reader of the report
    if probe_k > 0.0 && probe_source.is_empty() {
        return Err(Error::new("err.flow.competition.source"));
    }
    Ok(Set {
        maximum,
        conc_unit: conc.0,
        to_molar: conc.1,
        time_unit,
        probe_k,
        probe_source,
        ion: string(params, "ion"),
        seed: number(params, "seed")? as u32,
    })
}

/// The areas of one ion by file: the one `ion` names, or the only one of the table.
fn areas_of(bytes: &[u8], ion: &str) -> Result<Vec<Area>> {
    let mut areas = parse_areas(bytes)?;
    let only = areas.first().map(|a| a.id.clone()).unwrap_or_default();
    let ion = if ion.is_empty() && areas.iter().all(|a| a.id == only) {
        only
    } else {
        ion.to_string()
    };
    areas.retain(|a| a.id == ion);
    if areas.is_empty() {
        return Err(bad_param("ion", &Value::Str(ion)));
    }
    Ok(areas)
}

fn table(set: &Set, runs: &[u8], areas: &[u8]) -> Result<Table> {
    let text = mzlab_core::csv_safe::decoded(runs);
    let row = |e: Error| {
        let text_of = |name: &str| {
            e.params
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| v.clone())
                .unwrap_or_default()
        };
        Error::new("err.flow.competition.runs").with(
            "detail",
            format!("line {}: {}", text_of("row"), text_of("column")),
        )
    };
    if areas.is_empty() {
        return read_table(&text, None).map_err(row);
    }
    let areas = areas_of(areas, &set.ion)?;
    let area_of = |file: &str| {
        let s = stem(file);
        areas.iter().find(|a| a.stem == s).and_then(|a| a.area)
    };
    read_table(&text, Some(&area_of)).map_err(row)
}

/// The `competition/1` text and the warnings. `areas` is empty when the runs table holds its own areas.
pub fn competition_text(
    params: &[(String, Value)],
    runs: &[u8],
    areas: &[u8],
) -> Result<(String, Vec<String>)> {
    let set = settings(params)?;
    let table = table(&set, runs, areas)?;
    if table.series.is_empty() {
        return Err(Error::new("err.flow.competition.runs").with("detail", "no run"));
    }
    // K does not depend on the probe constant: with none given the difference of K is still fitted, and no rate is reported
    let factor = if set.probe_k > 0.0 {
        set.probe_k * set.to_molar
    } else {
        1.0
    };
    let source = if set.probe_k > 0.0 {
        set.probe_source.as_str()
    } else {
        "-"
    };
    let found = chain(&table.series, set.maximum, Some((factor, source)), set.seed);
    Ok(document(&set, &table, &found))
}
