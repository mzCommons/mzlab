//! The ion mobility and the CCS of the rows of a feature table (`row-mobility/1`, `docs/agenti/mobility-map.md`). The table says which ion to read in which
//! file (`ask`), `mzlab_core::mobility_rows` reads the files, and `join` makes the document. It lives beside the table, never in the `.mzfeat`, like the tags;
//! the `mobility` key of the view spec carries it and the exports get its columns.

use std::collections::BTreeMap;

use mzlab_core::ccs::Curve;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, round, Out, Value};

use crate::aligned::{Aligned, CELL_DETECTED};
use crate::norm::measured;
use crate::samples::Sample;

pub const SCHEMA: &str = "row-mobility/1";

/// The mobility at the apex of a row, the width at half height and the CCS (A2), as far as they are known.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Row {
    pub mob: f64,
    pub width: Option<f64>,
    pub ccs: Option<f64>,
}

/// The mobility of the rows of a view: the unit (`k0` or `ms`) and the values by row id.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mobility {
    unit: String,
    rows: BTreeMap<u32, Row>,
}

fn write_row(j: &mut Out, r: &Row) {
    j.raw("{\"mob\":").num(r.mob);
    for (name, v) in [(",\"width\":", r.width), (",\"ccs\":", r.ccs)] {
        j.raw(name);
        match v {
            Some(v) => j.num(v),
            None => j.raw("null"),
        };
    }
}

impl Mobility {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
    pub fn of(&self, id: u32) -> Option<&Row> {
        self.rows.get(&id)
    }
    /// The columns of an export: the first one carries the unit in its name.
    pub fn head(&self) -> [String; 3] {
        [
            format!("mobility_{}", self.unit),
            "mobility_width".into(),
            "ccs".into(),
        ]
    }
    /// The cells of `head` for row `id`, already rounded by the engine.
    pub fn cells(&self, id: u32) -> [Option<f64>; 3] {
        self.of(id)
            .map_or([None; 3], |r| [Some(r.mob), r.width, r.ccs])
    }
    /// The `mobility` key of a view spec: only what a view shows, so the digest does not follow the rest of the document.
    pub fn to_json(&self) -> String {
        let mut j = Out::default();
        j.raw("{\"rows\":{");
        for (n, (id, r)) in self.rows.iter().enumerate() {
            j.raw(if n > 0 { ",\"" } else { "\"" })
                .raw(&id.to_string())
                .raw("\":");
            write_row(&mut j, r);
            j.raw("}");
        }
        j.raw("},\"unit\":").str(&self.unit).raw("}");
        j.0
    }
    /// From a `row-mobility/1` document or the object of `to_json`; `error.badView` for any other shape.
    pub fn from_value(v: &Value) -> Result<Mobility> {
        let bad = || Error::new("error.badView");
        let unit = v.get("unit").and_then(Value::str);
        let unit = unit.filter(|u| ["k0", "ms"].contains(u)).ok_or_else(bad)?;
        let mut rows = BTreeMap::new();
        for (k, r) in v.get("rows").ok_or_else(bad)?.entries() {
            let num = |name: &str| r.get(name).and_then(Value::f64);
            let row = Row {
                mob: num("mob").ok_or_else(bad)?,
                width: num("width"),
                ccs: num("ccs"),
            };
            rows.insert(k.parse().map_err(|_| bad())?, row);
        }
        Ok(Mobility {
            unit: unit.into(),
            rows,
        })
    }
}

/// What to read for a row: the file with its tallest area, the time window of the peak there and the charge (0 = not known).
#[derive(Clone, Copy)]
pub(crate) struct Ask {
    pub file: usize,
    pub rt: (f64, f64),
    pub z: u32,
}

/// The time window of the peak of `row` in `file`: its width around its apex, else the range of the row in the times of the file.
pub(crate) fn window(t: &Aligned, row: usize, file: usize) -> (f64, f64) {
    let c = t.cell(row, file);
    let (apex, half) = (f64::from(t.apex_rt[c]), f64::from(t.width[c]) / 2.0);
    if apex.is_finite() && half.is_finite() {
        return (apex - half, apex + half);
    }
    let edges = (!t.meta.is_empty()).then(|| t.range_in(row, file));
    let edges = edges.filter(|e| e.0 <= e.1);
    edges.unwrap_or((t.rt[row], t.rt[row]))
}

/// `None` for a row without a peak in any file. A peak the file detected comes before one that was filled in. `z0` is the charge the user gave for the rows
/// that have none (0 = none given).
pub(crate) fn ask_of(t: &Aligned, row: usize, z0: u32) -> Option<Ask> {
    let area = |k: usize| measured(t, row, k).filter(|a| *a > 0.0);
    let rank = |k: usize| area(k).map(|a| (t.state[t.cell(row, k)] == CELL_DETECTED, a));
    let mut best: Option<(usize, (bool, f64))> = None;
    for k in 0..t.n_files {
        if let Some(r) = rank(k)
            && best.is_none_or(|(_, b)| (r.0 && !b.0) || (r.0 == b.0 && r.1 > b.1))
        {
            best = Some((k, r));
        }
    }
    let (file, _) = best?;
    let meta = (!t.meta.is_empty()).then(|| t.meta.get(row));
    let own = meta.map_or(0, |m| u32::from(m.charge.unsigned_abs()));
    Some(Ask {
        file,
        rt: window(t, row, file),
        z: if own > 0 { own } else { z0 },
    })
}

/// One ion to read: its id in the request, the row, where, and the band of mobility when it is not the whole ion.
pub(crate) type Ion = (u32, usize, Ask, Option<[f64; 2]>);

fn ask(t: &Aligned, samples: &[Sample], z0: u32) -> String {
    let asks = (0..t.len()).filter_map(|r| Some((t.id(r), r, ask_of(t, r, z0)?, t.band.of(r))));
    request(t, samples, asks.collect())
}

/// `{"files":[{"file":0,"name":...,"ions":[[id,mz,rt0,rt1,z],...]},...]}`: the `ions` of `/api/mobility` for each file that has a row to read, by
/// time: a caller that asks in parts reads each scan about once. An ion with a band has its two ends at the end (null = open).
pub(crate) fn request(t: &Aligned, samples: &[Sample], mut asks: Vec<Ion>) -> String {
    let mut per: BTreeMap<usize, Out> = BTreeMap::new();
    crate::sortc::by(&mut asks, |a, b| {
        a.2.rt.0.total_cmp(&b.2.rt.0).then(a.0.cmp(&b.0))
    });
    for (id, row, a, band) in asks {
        let j = per.entry(a.file).or_default();
        j.raw(if j.0.is_empty() { "[" } else { ",[" });
        j.int(i64::from(id));
        for v in [t.mz[row], round(a.rt.0, 6), round(a.rt.1, 6)] {
            j.raw(",").num(v);
        }
        j.raw(",").int(i64::from(a.z));
        for v in band.into_iter().flatten() {
            j.raw(",");
            if v.is_nan() {
                j.raw("null");
            } else {
                j.num(v);
            }
        }
        j.raw("]");
    }
    let mut j = Out::default();
    j.raw("{\"files\":[");
    for (n, (k, ions)) in per.iter().enumerate() {
        j.raw(if n > 0 { ",{\"file\":" } else { "{\"file\":" });
        j.int(*k as i64).raw(",\"ions\":[").raw(&ions.0);
        j.raw("],\"name\":").str(&samples[*k].file).raw("}");
    }
    j.raw("]}");
    j.0
}

pub(crate) fn bad_answers() -> Error {
    Error::new("err.request.badValue")
        .with("name", "answers")
        .with("value", "")
}

/// The answers by file, and why a file has none.
pub(crate) type Got = BTreeMap<usize, Vec<Value>>;
type Answers = (Got, BTreeMap<usize, String>);

pub(crate) fn by_file(n_files: usize, answers: &[Value]) -> Result<Answers> {
    let bad = bad_answers;
    // a file can answer in parts
    let mut got: BTreeMap<usize, Vec<Value>> = BTreeMap::new();
    let mut missing: BTreeMap<usize, String> = BTreeMap::new();
    for a in answers {
        let k = a.get("file").and_then(Value::f64).ok_or_else(bad)? as usize;
        if k >= n_files {
            return Err(bad());
        }
        match a.get("answer").and_then(Value::str) {
            Some(text) => {
                let v = parse(text.as_bytes()).map_err(|_| bad())?;
                if v.get("schema").and_then(Value::str) != Some("mobility-rows/1") {
                    return Err(bad());
                }
                got.entry(k).or_default().push(v);
            }
            None => {
                let why = a.get("error").and_then(Value::str).ok_or_else(bad)?;
                missing.insert(k, why.into());
            }
        }
    }
    missing.retain(|k, _| !got.contains_key(k));
    Ok((got, missing))
}

/// What the files answered: the unit, `[gas, temp, ppm]`, the CCS calibration of the files that have one, why a file gave nothing and each row of an answer with its file.
pub(crate) struct Read<'a> {
    pub unit: String,
    pub set: [f64; 3],
    pub curves: BTreeMap<usize, Curve>,
    pub missing: BTreeMap<usize, String>,
    pub rows: Vec<(usize, u32, Row, &'a [Value])>,
}

pub(crate) fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::str).unwrap_or("").to_string()
}

pub(crate) fn read<'a>(got: &'a Got, mut missing: BTreeMap<usize, String>) -> Result<Read<'a>> {
    // the unit of the document is that of the first file, whatever the order of the answers
    let Some(first) = got.values().flatten().next() else {
        return Err(Error::new("err.mobility.none"));
    };
    let unit = text(first, "unit");
    let set = ["gas", "temp", "ppm"].map(|k| first.get(k).and_then(Value::f64).unwrap_or(0.0));
    let (mut rows, mut curves) = (Vec::new(), BTreeMap::new());
    for (k, v) in got.iter().flat_map(|(k, g)| g.iter().map(move |v| (k, v))) {
        // a column has one unit: a file with the other one is said, not mixed in
        if text(v, "unit") != unit {
            missing.insert(*k, "unit".into());
            continue;
        }
        if let Some(c) = v.get("calibration").and_then(Curve::read) {
            curves.insert(*k, c);
        }
        for r in v.get("rows").map_or(&[][..], Value::arr) {
            let c = r.arr();
            let at = |i: usize| c.get(i).and_then(Value::f64);
            let (Some(id), Some(mob)) = (at(0), at(1)) else {
                return Err(bad_answers());
            };
            let (width, ccs) = (at(2), at(3));
            let more = c.get(4..).unwrap_or(&[]);
            rows.push((*k, id as u32, Row { mob, width, ccs }, more));
        }
    }
    Ok(Read {
        unit,
        set,
        curves,
        missing,
        rows,
    })
}

/// The document from the answers of the files. A row of a file that could not be read, or with no signal in its window, has no values and is counted.
fn join(t: &Aligned, samples: &[Sample], z0: u32, answers: &[Value]) -> Result<String> {
    let (got, missing) = by_file(t.n_files, answers)?;
    let a = read(&got, missing)?;
    // Insert directly to avoid a temporary sorted copy in the table WASM.
    let mut found = BTreeMap::new();
    for row in &a.rows {
        found.insert(row.1, row.2);
    }
    Ok(document(t, samples, z0, &a, &found, ""))
}

/// The text of the document; `more` are the keys that follow `empty`.
pub(crate) fn document(
    t: &Aligned,
    samples: &[Sample],
    z0: u32,
    a: &Read,
    found: &BTreeMap<u32, Row>,
    more: &str,
) -> String {
    let mut j = Out::default();
    j.raw("{\"schema\":")
        .str(SCHEMA)
        .raw(",\"unit\":")
        .str(&a.unit);
    let set = [",\"gas\":", ",\"temp\":", ",\"ppm\":"];
    for (k, v) in set.iter().zip(a.set) {
        j.raw(k).num(v);
    }
    if !a.curves.is_empty() {
        j.raw(",\"calibrations\":{");
        for (n, (k, c)) in a.curves.iter().enumerate() {
            j.raw(if n > 0 { ",\"" } else { "\"" }).raw(&k.to_string());
            c.write(j.raw("\":"));
        }
        j.raw("}");
    }
    // the charge the user gave for the rows the table has none for: part of the result, so it is written
    j.raw(",\"z\":").int(i64::from(z0)).raw(",\"files\":[");
    for (k, s) in samples.iter().enumerate() {
        j.raw(if k > 0 { "," } else { "" }).str(&s.file);
    }
    j.raw("],\"missing\":{");
    for (n, (k, why)) in a.missing.iter().enumerate() {
        j.raw(if n > 0 { ",\"" } else { "\"" })
            .raw(&k.to_string())
            .raw("\":")
            .str(why);
    }
    j.raw("},\"rows\":{");
    let empty = write_rows(&mut j, t, z0, found);
    j.raw("},\"empty\":").int(empty).raw(more).raw("}");
    j.0
}

/// The rows that have a mobility; answers how many have none.
fn write_rows(j: &mut Out, t: &Aligned, z0: u32, found: &BTreeMap<u32, Row>) -> i64 {
    let (mut n, mut empty) = (0, 0);
    for row in 0..t.len() {
        let (a, r) = (ask_of(t, row, z0), found.get(&t.id(row)));
        let (Some(a), Some(r)) = (a, r) else {
            empty += 1;
            continue;
        };
        j.raw(if n > 0 { ",\"" } else { "\"" })
            .raw(&t.id(row).to_string())
            .raw("\":");
        n += 1;
        write_row(j, r);
        j.raw(",\"z\":").int(i64::from(a.z));
        j.raw(",\"file\":").int(a.file as i64);
        if r.ccs.is_none() {
            // why there is no CCS: nothing says the charge, or the mobility is a drift time without a calibration
            j.raw(",\"why\":")
                .str(if a.z == 0 { "charge" } else { "unit" });
        }
        j.raw("}");
    }
    empty
}

/// The route of the site (`table_mobility`), the app (`feat/table` `mobility`) and `mzlab-cli table mobility`: `req` is `{"op":"ask","z":N}`, or
/// `{"op":"join","z":N,"answers":[{"file":0,"answer":<mobility-rows/1 text>} or {"file":0,"error":<key>},...]}`. `parts` and `split` are of `row_split`.
pub fn route(t: &Aligned, samples: &[Sample], req: &str) -> Result<String> {
    let bad = |name: &str| {
        Error::new("err.request.badValue")
            .with("name", name)
            .with("value", "")
    };
    let v = parse(req.as_bytes()).map_err(|_| bad("request"))?;
    let z = v.get("z").and_then(Value::f64).unwrap_or(0.0).abs();
    if z.fract() != 0.0 || z > 1000.0 {
        return Err(bad("z"));
    }
    let list = |k: &str| v.get(k).map_or(&[][..], Value::arr);
    match v.get("op").and_then(Value::str) {
        Some("ask") => Ok(ask(t, samples, z as u32)),
        Some("join") => join(t, samples, z as u32, list("answers")),
        // the isomers (`row_split`): the ions of every file for the rows with more than one top, then the table with a row for each
        Some("parts") => crate::row_split::parts(t, samples, z as u32, list("answers")),
        _ => Err(bad("op")),
    }
}
