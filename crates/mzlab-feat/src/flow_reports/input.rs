//! Join attrib/1 to samples/1 before sorting. Cell positions belong to the
//! original file vector, never to the order of samples or of the display.
use super::*;
use crate::attrib::{self, keys};
use mzlab_core::{
    samples::{self, Cell, Sample},
    sortc,
};

#[derive(Default)]
pub(super) struct Prepared {
    pub json: String,
    pub source: String,
    pub limits: String,
    pub sources: Vec<(&'static str, String)>,
    pub available: Vec<&'static str>,
    pub usable: bool,
    pub incomplete: bool,
    /// What every extra table of the request offers too, and whether one of them is incomplete.
    pub tables: Option<(Vec<&'static str>, bool)>,
}

struct File<'a> {
    uid: &'a str,
    index: usize,
    sample: &'a Sample,
    reason: &'static str,
}

fn column<'a>(s: &'a Sample, map: &Value, name: &str) -> &'a str {
    let col = map.get(name).and_then(Value::str).unwrap_or(name);
    match s.extra_of(col) {
        Some(Cell::Text(t)) => t,
        _ => "",
    }
}

pub(super) fn file_uid(s: &Sample) -> String {
    keys::file_uid(&crate::samples::Sample {
        file: s.file.clone(),
        sha256: s.sha256.clone(),
        sample_id: s.sample_id.clone(),
        series: s.series.clone(),
        blank_kind: None,
        kind: s.kind.clone(),
        time_min: s.time_min,
        replicate: s.replicate,
        group: s.group.clone(),
        conc: s.conc,
        unit: s.unit.clone(),
        order: s.order,
        istd: s.istd,
        note: s.note.clone(),
        condition: String::new(),
        reinjection: s.reinjection,
    })
}

fn join<'a>(a: &'a Value, s: &'a [Sample]) -> Result<Vec<File<'a>>> {
    let files = array(a, "files")?;
    if files.len() != s.len() {
        return Err(bad());
    }
    let mut samples: Vec<_> = s.iter().map(|x| (file_uid(x), x)).collect();
    sortc::slice_by(&mut samples, |a, b| a.0.cmp(&b.0));
    let mut out = Vec::new();
    for (index, f) in files.iter().enumerate() {
        let uid = key(f, "file_uid")?;
        let i = samples
            .binary_search_by(|x| x.0.as_str().cmp(uid))
            .map_err(|_| bad())?;
        let sample = samples[i].1;
        if key(f, "file")? != sample.file {
            return Err(bad());
        }
        out.push(File {
            uid,
            index,
            sample,
            reason: "",
        });
    }
    // Prefer originals, then earliest order. A lone reinjection can stand in.
    sortc::slice_by(&mut out, |a, b| {
        let k = |f: &File| (f.sample.reinjection, f.sample.order);
        k(a).cmp(&k(b)).then(a.uid.cmp(b.uid))
    });
    let mut seen = Vec::new();
    for f in &mut out {
        let s = f.sample;
        f.reason = match s.role() {
            "blank" => "blank",
            "sample" if s.sample_id.trim().is_empty() => "missing_sample",
            "sample" if seen.contains(&samples::vial(&s.sample_id, s.reinjection)) => "technical",
            "sample" => {
                seen.push(samples::vial(&s.sample_id, s.reinjection));
                ""
            }
            _ => "control",
        };
    }
    sortc::slice_by(&mut out, |a, b| a.uid.cmp(b.uid));
    if out.windows(2).any(|w| w[0].uid == w[1].uid) {
        return Err(bad());
    }
    Ok(out)
}

// Retain the old, shared projection for its hash. Only the files section
// needs a second representation. The row matrix is built and hashed once.
#[derive(Default)]
struct Extra {
    prefix: Out,
    copied: usize,
    keys: [Out; 3],
}

const FIELDS: [&str; 3] = ["method", "instrument", "qc_kind"];

impl Extra {
    fn append(&mut self, o: &Out, f: &File, map: &Value) {
        let s = f.sample;
        let data = s.file_data.as_ref();
        for (i, k) in FIELDS.iter().enumerate() {
            let from_file = match *k {
                "method" => data.map(|d| d.method.as_str()),
                "instrument" => data.map(|d| d.instrument.as_str()),
                _ => None,
            };
            let v = from_file
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| column(s, map, k));
            if !v.is_empty() {
                self.prefix
                    .raw(&o.0[self.copied..])
                    .raw(",")
                    .str(k)
                    .raw(":")
                    .str(v);
                self.copied = o.0.len();
                self.keys[i].str(f.uid).raw(":").str(v).raw(",");
            }
        }
    }

    fn finish(self, o: &mut Out, p: &mut Prepared) {
        if self.copied > 0 {
            o.0.replace_range(..self.copied, &self.prefix.0);
        }
        for (k, bytes) in FIELDS.into_iter().zip(self.keys) {
            if !bytes.0.is_empty() {
                p.sources.push((k, sha256_hex(bytes.0.as_bytes())));
            }
        }
    }
}

fn metadata(o: &mut Out, p: &mut Prepared, files: &[File], map: &Value) -> Extra {
    let mut extra = Extra::default();
    let mut order = Vec::new();
    o.raw(r#","files":["#);
    for (i, f) in files.iter().enumerate() {
        let s = f.sample;
        comma(o, i);
        o.raw(r#"{"file_uid":"#)
            .str(f.uid)
            .raw(r#","file":"#)
            .str(&s.file)
            .raw(r#","sample":"#)
            .str(&s.sample_id)
            .raw(r#","group":"#)
            .str(&s.group)
            .raw(r#","role":"#)
            .str(s.role())
            .raw(r#","batch":"#)
            .str(&s.batch)
            .raw(r#","order":"#)
            .int(s.order.into())
            .raw(r#","injection":"#)
            .str(match column(s, map, "injection") {
                "" => f.uid,
                k => k,
            })
            .raw(r#","reinjection":"#)
            .raw(if s.reinjection { "true" } else { "false" })
            .raw(r#","blank_kind":"#)
            .str(s.blank_kind.as_deref().unwrap_or(""))
            .raw(r#","matrix":"#)
            .str(&s.matrix)
            .raw(r#","sample_exclusion":"#)
            .str(f.reason);
        if f.reason == "missing_sample" {
            p.incomplete = true;
        }
        if f.reason.is_empty() {
            p.available.push("sample");
        }
        if s.kind == "blank" && s.blank_kind.as_deref() != Some("wash") {
            p.available.push("blank");
        }
        if matches!(s.kind.as_str(), "qc" | "pool") {
            p.available.push("qc");
        }
        for k in ["aliquot", "pair", "campaign"] {
            o.raw(",").str(k).raw(":").str(column(s, map, k));
        }
        extra.append(o, f, map);
        o.raw("}");
        order.push((&s.batch, s.order));
    }
    o.raw("]");
    sortc::slice_ord(&mut order);
    if !order.is_empty() && order.iter().all(|x| x.1 > 0) && !order.windows(2).any(|w| w[0] == w[1])
    {
        p.available.push("order");
    }
    for k in ["aliquot", "pair", "campaign", "group"] {
        let present = |s: &Sample| {
            if k == "group" {
                !s.group.is_empty()
            } else {
                !column(s, map, k).is_empty()
            }
        };
        if p.available.contains(&"sample")
            && files
                .iter()
                .filter(|f| f.reason.is_empty())
                .all(|f| present(f.sample))
        {
            p.available.push(k);
        }
    }
    extra
}

fn id(v: &Value) -> Result<u32> {
    let x = field(v, "id")?.f64().ok_or_else(bad)?;
    if x != f64::from(x as u32) {
        return Err(bad());
    }
    Ok(x as u32)
}

fn signal(o: &mut Out, p: &mut Prepared, c: &Value, f: &File) -> Result<()> {
    let state = key(c, "state")?;
    if !attrib::STATES.contains(&state) {
        return Err(bad());
    }
    let acquired = matches!(state, "detected" | "targeted" | "filled" | "absent");
    let area = match field(c, "area")? {
        Value::Null => None,
        Value::Num(v) if v.is_finite() && acquired && state != "absent" => Some(*v),
        _ => return Err(bad()),
    };
    let reason = match state {
        _ if acquired && state != "absent" && area.is_none() => "missing",
        "detected" | "absent" => "",
        other => other,
    };
    p.usable |= acquired && (state == "absent" || area.is_some());
    p.incomplete |= !acquired || reason == "missing";
    o.raw(r#"{"file_uid":"#)
        .str(f.uid)
        .raw(r#","acquisition":"#)
        .str(if acquired { "acquired" } else { state })
        .raw(r#","signal":"#)
        .str(state)
        .raw(r#","area":"#)
        .opt(area)
        .raw(r#","detection_exclusion":"#)
        .str(reason)
        .raw("}");
    Ok(())
}

fn quantity(v: &Value) -> Result<bool> {
    let validity = key(v, "validity")?;
    let censor = key(v, "censor")?;
    if !matches!(validity, "valid" | "invalid" | "missing")
        || !matches!(censor, "none" | "below_detection" | "below_quantification")
    {
        return Err(bad());
    }
    for k in ["unit", "method_version", "limit_source"] {
        key(v, k)?;
    }
    if validity != "valid" {
        key(v, "exclusion")?;
    }
    if validity == "valid" && censor == "none" {
        field(v, "value")?
            .f64()
            .filter(|n| n.is_finite())
            .ok_or_else(bad)?;
    }
    for k in ["lod", "loq"] {
        field(v, k)?
            .f64()
            .filter(|n| n.is_finite() && *n >= 0.)
            .ok_or_else(bad)?;
    }
    if field(v, "lod")?.f64() > field(v, "loq")?.f64() {
        return Err(bad());
    }
    Ok(validity == "valid")
}

fn checked_rows<'a>(a: &'a Value, bg: &Value) -> Result<Vec<(&'a str, &'a Value)>> {
    let mut rows = array(a, "rows")?
        .iter()
        .map(|r| Ok((key(r, "row_uid")?, r)))
        .collect::<Result<Vec<_>>>()?;
    sortc::slice_by(&mut rows, |a, b| a.0.cmp(b.0));
    for (uid, tag) in bg.entries() {
        if rows.binary_search_by_key(&uid.as_str(), |r| r.0).is_err() || key(tag, "source").is_err()
        {
            return Err(bad());
        }
    }
    Ok(rows)
}

fn rows(
    o: &mut Out,
    p: &mut Prepared,
    a: &Value,
    files: &[File],
    q: &Value,
    bg: &Value,
) -> Result<()> {
    let rows = checked_rows(a, bg)?;
    let mut measures = array(a, "measures")?
        .iter()
        .map(|m| Ok((id(m)?, array(m, "cells")?)))
        .collect::<Result<Vec<_>>>()?;
    sortc::slice_by(&mut measures, |a, b| a.0.cmp(&b.0));
    if rows.len() != measures.len()
        || rows.windows(2).any(|w| w[0].0 == w[1].0)
        || measures.windows(2).any(|w| w[0].0 == w[1].0)
    {
        return Err(bad());
    }
    let mut used = vec![false; rows.len()];
    let mut matched = 0;
    let mut covered = 0;
    let mut required = 0;
    o.raw(r#","rows":["#);
    for (i, (uid, r)) in rows.into_iter().enumerate() {
        let row = id(r)?;
        let j = measures
            .binary_search_by_key(&row, |m| m.0)
            .map_err(|_| bad())?;
        if used[j] || measures[j].1.len() != files.len() {
            return Err(bad());
        }
        used[j] = true;
        comma(o, i);
        o.raw(r#"{"row_uid":"#)
            .str(uid)
            .raw(r#","id":"#)
            .int(row.into())
            .raw(r#","evidence":"#)
            .str(key(r, "evidence")?)
            .raw(r#","level":"#)
            .raw(&value_text(field(r, "level")?))
            .raw(r#","name":"#)
            .raw(&value_text(r.get("name").unwrap_or(&Value::Null)))
            .raw(r#","cells":["#);
        let quant = q.get(uid);
        if let Some(v) = quant {
            matched += 1;
            if !matches!(v, Value::Obj(_)) {
                return Err(bad());
            }
        }
        let mut hits = 0;
        for (k, f) in files.iter().enumerate() {
            comma(o, k);
            signal(o, p, &measures[j].1[f.index], f)?;
            if f.reason.is_empty() {
                required += 1;
            }
            if let Some(v) = quant.and_then(|v| v.get(f.uid)) {
                hits += 1;
                if quantity(v)? && f.reason.is_empty() {
                    covered += 1;
                }
            }
        }
        if quant.is_some_and(|v| v.entries().len() != hits) {
            return Err(bad());
        }
        o.raw("]}");
    }
    if matched != q.entries().len() {
        return Err(bad());
    }
    if covered > 0 && covered == required {
        p.available.push("limits");
    }
    o.raw("]");
    Ok(())
}

/// One attribution table with its own samples: the request itself, or an entry of its `tables`.
pub(super) fn project(req: &Value, prov: &str) -> Result<Prepared> {
    let a = field(req, "attrib")?;
    if key(a, "schema")? != attrib::SCHEMA {
        return Err(bad());
    }
    let samples = samples::from_value(field(req, "samples")?)?;
    let files = join(a, &samples)?;
    let empty = Value::Obj(vec![]);
    let map = req.get("columns").unwrap_or(&empty);
    let q = req.get("quantities").unwrap_or(&empty);
    if !matches!(q, Value::Obj(_)) || !matches!(map, Value::Obj(_)) {
        return Err(bad());
    }
    for (k, v) in map.entries() {
        if !matches!(k.as_str(), "injection" | "aliquot" | "pair" | "campaign")
            || v.str().is_none_or(|s| s.trim().is_empty())
        {
            return Err(bad());
        }
    }
    let mut p = Prepared::default();
    let mut o = Out::default();
    o.raw(r#"{"schema":"#)
        .str(VERSION)
        .raw(r#","provenance":"#)
        .str(prov)
        .raw(r#","columns":"#)
        .raw(&value_text(map));
    let bg = req.get("known_background").unwrap_or(&empty);
    if !matches!(bg, Value::Obj(_)) {
        return Err(bad());
    }
    let extra = metadata(&mut o, &mut p, &files, map);
    rows(&mut o, &mut p, a, &files, q, bg)?;
    // Hash only the selected metadata. Free notes and unused columns do not invalidate a node.
    p.source = sha256_hex(o.0.as_bytes());
    extra.finish(&mut o, &mut p);
    if !bg.entries().is_empty() {
        let evidence = value_text(bg);
        p.sources
            .push(("known_background", sha256_hex(evidence.as_bytes())));
        o.raw(r#","known_background":"#).raw(&evidence);
    }
    let quantities = value_text(q);
    p.limits = sha256_hex(quantities.as_bytes());
    o.raw(r#","quantities":"#).raw(&quantities).raw("}");
    p.json = o.0;
    Ok(p)
}

pub(super) fn prepare(req: &Value) -> Result<Prepared> {
    let prov = field(req, "provenance")?;
    if !matches!(key(prov, "schema")?, "prov/1" | "run-report/2") {
        return Err(bad());
    }
    let prov = sha256_hex(value_text(prov).as_bytes());
    let mut p = project(req, &prov)?;
    super::tables::add(&mut p, req, &prov)?;
    Ok(p)
}

/// The rows of the inputs by `row_uid`, the last one for a repeated id. Rows go in one by one: collecting a map sorts them first, and each
/// report that did so carried a sort of its own in the `.wasm` (5 KB each).
pub(super) fn rows_by_uid(inputs: &Value) -> Result<std::collections::BTreeMap<&str, &Value>> {
    let mut out = std::collections::BTreeMap::new();
    for r in array(inputs, "rows")? {
        out.insert(key(r, "row_uid")?, r);
    }
    Ok(out)
}

#[cfg(test)]
#[path = "input_states_tests.rs"]
mod states_tests;
