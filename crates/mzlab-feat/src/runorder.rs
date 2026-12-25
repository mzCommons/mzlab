//! The text of `qc.run_order@1`: the facts of the injection sequence of the sample table (`samples/1`) per batch: the count of each role, the largest gap between two QC injections,
//! the blanks and the distinct standard levels, plus `warn.qc.runorder.*` keys. It reports facts and never a verdict. Bytes in, text out: `flow run` (`mzlab-cli`) and the browser module
//! `flowtab` (`mzlab-feat-wasm`) both call it, so they write the same `runorder/1` bytes.

use crate::drift::batches_of;
use crate::samples::Sample;
use crate::sortc::SortC;
use mzlab_core::design::{self, DEFAULT_BATCH};
use mzlab_core::error::Result;
use mzlab_core::json::{parse, Out, Value};
use mzlab_core::samples;

const QC_GAP: &str = "warn.qc.runorder.qc_gap";
const NO_QC: &str = "warn.qc.runorder.no_qc";
const NO_BLANK: &str = "warn.qc.runorder.no_blank_batch";
const STD_LEVELS: &str = "warn.qc.runorder.std_levels";
const ORDER_MISSING: &str = "warn.qc.runorder.order_missing";
const ORDER_DUPLICATE: &str = "warn.qc.runorder.order_duplicate";
const GROUP_IS_BATCH: &str = "warn.qc.runorder.groupIsBatch";
const GROUPS_IN_BLOCKS: &str = "warn.qc.runorder.groupsInBlocks";
/// The keys in the order the warnings of a batch are listed.
const KEY_ORDER: [&str; 8] = [
    ORDER_MISSING,
    ORDER_DUPLICATE,
    NO_QC,
    QC_GAP,
    NO_BLANK,
    STD_LEVELS,
    GROUP_IS_BATCH,
    GROUPS_IN_BLOCKS,
];

/// The limits of the step.
struct Limits {
    qc_every_max: u32,
    std_levels_min: u32,
    blank_per_batch: bool,
}

fn limits_of(params: &[(String, Value)]) -> Limits {
    let param = |name: &str| params.iter().find(|(k, _)| k == name).map(|(_, v)| v);
    let whole = |name: &str, default: u32| {
        param(name)
            .and_then(Value::f64)
            .filter(|x| *x >= 0.0 && x.fract() == 0.0 && *x < 4e9)
            .map_or(default, |x| x as u32)
    };
    Limits {
        qc_every_max: whole("qc_every_max", 10),
        std_levels_min: whole("std_levels_min", 2),
        blank_per_batch: param("blank_per_batch")
            .and_then(Value::bool)
            .unwrap_or(true),
    }
}

/// One warning: its key, the batch it concerns (empty for the whole table), the number it measured and the files involved.
struct Warning {
    key: &'static str,
    batch: String,
    value: Option<u32>,
    files: Vec<String>,
    /// The condition(s) a design warning is about; empty for the others (not written then).
    condition: String,
}

/// The samples of the file with the files that gave no usable injection order (they are set to 1 so the reader accepts them, and left out of every order check).
fn read_samples(bytes: &[u8]) -> Result<(Vec<samples::Sample>, Vec<bool>)> {
    let mut doc = parse(bytes)?;
    let mut missing = Vec::new();
    if let Value::Obj(fields) = &mut doc
        && let Some((_, Value::Arr(items))) = fields.iter_mut().find(|(k, _)| k == "samples")
    {
        for item in items {
            let Value::Obj(f) = item else {
                missing.push(false);
                continue;
            };
            let usable = f
                .iter()
                .find(|(k, _)| k == "injection_order")
                .and_then(|(_, v)| v.f64())
                .is_some_and(|x| x >= 1.0 && x.fract() == 0.0 && x < 4e9);
            if !usable {
                f.retain(|(k, _)| k != "injection_order");
                f.push(("injection_order".into(), Value::Num(1.0)));
            }
            missing.push(!usable);
        }
    }
    Ok((samples::from_value(&doc)?, missing))
}

/// The identity `batches_of` matches a file of the design by: its name and SHA-256.
fn sample_of(c: &samples::Sample) -> Sample {
    Sample {
        file: c.file.clone(),
        sha256: c.sha256.clone(),
        kind: c.role().to_string(),
        time_min: c.time_min,
        replicate: c.replicate,
        group: c.series.clone(),
        conc: c.conc,
        unit: c.unit.clone(),
        order: c.order,
        istd: c.istd,
        note: c.note.clone(),
        condition: String::new(),
        reinjection: c.reinjection,
        sample_id: c.sample_id.clone(),
    }
}

/// The distinct values of `v`, ascending.
fn distinct(mut v: Vec<f64>) -> Vec<f64> {
    v.sortc_by(f64::total_cmp);
    v.dedup();
    v
}

/// The facts of one batch.
struct Batch<'a> {
    name: String,
    /// The files with an injection order, in injection order.
    files: Vec<(u32, &'a samples::Sample)>,
    /// The files without a usable order.
    unordered: Vec<&'a samples::Sample>,
}

impl<'a> Batch<'a> {
    fn of_role(&self, roles: &[&str]) -> Vec<(u32, &'a samples::Sample)> {
        self.files
            .iter()
            .filter(|(_, c)| roles.contains(&c.role()))
            .copied()
            .collect()
    }

    /// The files of the roles with or without an injection order: a file without one is still in the batch.
    fn present(&self, roles: &[&str]) -> Vec<&'a samples::Sample> {
        let all = self.files.iter().map(|(_, c)| *c);
        all.chain(self.unordered.iter().copied())
            .filter(|c| roles.contains(&c.role()))
            .collect()
    }

    fn all_files(&self) -> Vec<String> {
        sorted_names(
            self.files
                .iter()
                .map(|(_, c)| c.file.clone())
                .chain(self.unordered.iter().map(|c| c.file.clone())),
        )
    }

    /// The consecutive QC pairs as (gap, first file, second file).
    fn qc_gaps(&self) -> Vec<(u32, &'a str, &'a str)> {
        let qc = self.of_role(&["qc"]);
        qc.windows(2)
            .map(|w| (w[1].0 - w[0].0, w[0].1.file.as_str(), w[1].1.file.as_str()))
            .collect()
    }

    /// The distinct levels of the standards and, when they have several units that can be converted (500 ppb, 5 ppm), the one unit the levels are in.
    /// Units that cannot be converted keep their numbers: 10 ppb and 10 nM are two levels.
    fn std_levels(&self) -> (Vec<f64>, Option<&'a str>) {
        let std: Vec<(f64, &str)> = self
            .present(&["std", "calibration"])
            .iter()
            .filter_map(|c| Some((c.conc?, c.unit.as_deref().unwrap_or(""))))
            .collect();
        let mut units: Vec<&str> = std.iter().map(|s| s.1).filter(|u| !u.is_empty()).collect();
        units.sortc(); // a tie does not depend on the order of the table
        let main = samples::main_unit(&units);
        // a level without a unit has the one of the others
        let own = |u: &'a str| if u.is_empty() { main } else { u };
        let same: Option<Vec<f64>> = std
            .iter()
            .map(|(x, u)| samples::conc_in(*x, own(u), main))
            .collect();
        if let Some(levels) = same {
            let mixed = units.iter().any(|u| *u != main);
            return (distinct(levels), mixed.then_some(main));
        }
        let mut all: Vec<(f64, &str)> = std.iter().map(|(x, u)| (*x, own(u))).collect();
        all.sortc_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(b.1)));
        all.dedup();
        (all.into_iter().map(|l| l.0).collect(), None)
    }
}

/// The warnings of the batch under the limits.
fn batch_warnings(batch: &Batch, lim: &Limits) -> Vec<Warning> {
    let mut out = Vec::new();
    let warn = |key, value, files| Warning {
        key,
        batch: batch.name.clone(),
        value,
        files,
        condition: String::new(),
    };
    if batch.present(&["qc"]).is_empty() {
        out.push(warn(NO_QC, None, batch.all_files()));
    }
    if let Some((gap, from, to)) = batch
        .qc_gaps()
        .into_iter()
        .max_by_key(|g| g.0)
        .filter(|g| g.0 > lim.qc_every_max)
    {
        out.push(warn(
            QC_GAP,
            Some(gap),
            vec![from.to_string(), to.to_string()],
        ));
    }
    if lim.blank_per_batch && batch.present(&["blank"]).is_empty() {
        out.push(warn(NO_BLANK, None, batch.all_files()));
    }
    let levels = batch.std_levels().0.len() as u32;
    if levels < lim.std_levels_min {
        let std = batch.present(&["std", "calibration"]);
        out.push(warn(
            STD_LEVELS,
            Some(levels),
            sorted_names(std.iter().map(|c| c.file.clone())),
        ));
    }
    out
}

/// The batch as a JSON object.
fn write_batch(batch: &Batch, o: &mut Out) {
    let n_files = batch.files.len() + batch.unordered.len();
    o.raw("{\"batch\":")
        .str(&batch.name)
        .raw(",\"files\":")
        .int(n_files as i64)
        .raw(",\"roles\":{");
    let mut roles: Vec<(&str, i64)> = Vec::new();
    for c in batch
        .files
        .iter()
        .map(|(_, c)| *c)
        .chain(batch.unordered.iter().copied())
    {
        match roles.iter_mut().find(|(r, _)| *r == c.role()) {
            Some(e) => e.1 += 1,
            None => roles.push((c.role(), 1)),
        }
    }
    roles.sortc_by_key(|(r, _)| samples::TYPES.iter().position(|t| t == r));
    for (k, (role, count)) in roles.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" })
            .str(role)
            .raw(":")
            .int(*count);
    }
    let end = |o: &mut Out, key: &str, v: Option<u32>| {
        o.raw(key);
        match v {
            Some(x) => o.int(x as i64),
            None => o.raw("null"),
        };
    };
    end(o, "},\"first\":", batch.files.first().map(|f| f.0));
    end(o, ",\"last\":", batch.files.last().map(|f| f.0));
    end(
        o,
        ",\"qc_gap_max\":",
        batch.qc_gaps().iter().map(|g| g.0).max(),
    );
    o.raw(",\"blanks\":");
    let blanks = batch.present(&["blank"]);
    strings(
        o,
        &blanks.iter().map(|c| c.file.clone()).collect::<Vec<_>>(),
    );
    o.raw(",\"std_levels\":[");
    let (levels, unit) = batch.std_levels();
    for (k, level) in levels.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" }).num(*level);
    }
    o.raw("]");
    if let Some(u) = unit {
        o.raw(",\"std_unit\":").str(u);
    }
    o.raw("}");
}

/// The warnings about the injection order of the whole table: files without an order, and orders shared by several files.
fn order_warnings(cs: &[samples::Sample], missing: &[bool]) -> Vec<Warning> {
    let mut out = Vec::new();
    let lost = sorted_names(
        cs.iter()
            .zip(missing)
            .filter(|(_, m)| **m)
            .map(|(c, _)| c.file.clone()),
    );
    if !lost.is_empty() {
        out.push(Warning {
            key: ORDER_MISSING,
            batch: String::new(),
            value: Some(lost.len() as u32),
            files: lost,
            condition: String::new(),
        });
    }
    let mut by_order: Vec<(u32, &str)> = cs
        .iter()
        .zip(missing)
        .filter(|(_, m)| !**m)
        .map(|(c, _)| (c.order, c.file.as_str()))
        .collect();
    by_order.sortc();
    for run in by_order.chunk_by(|a, b| a.0 == b.0).filter(|r| r.len() > 1) {
        out.push(Warning {
            key: ORDER_DUPLICATE,
            batch: String::new(),
            value: Some(run[0].0),
            files: run.iter().map(|(_, f)| f.to_string()).collect(),
            condition: String::new(),
        });
    }
    out
}

/// Facts about a design that cannot separate a condition from a batch or from the drift along the injection order (sample files only, by their
/// `series`): a condition that sits alone in one batch, and, per batch, conditions injected in contiguous blocks (as few runs of labels as the
/// conditions allow, with at least two conditions of two files). Never a verdict: the user decides.
fn design_warnings(batches: &[Batch]) -> Vec<Warning> {
    let mut out = Vec::new();
    let samples_of = |b: &Batch| -> Vec<(u32, String, String)> {
        b.files
            .iter()
            .filter(|(_, c)| c.kind == "sample")
            .map(|(o, c)| (*o, c.series.clone(), c.file.clone()))
            .collect()
    };
    let per: Vec<Vec<(u32, String, String)>> = batches.iter().map(samples_of).collect();
    let mut all: Vec<&String> = per.iter().flatten().map(|f| &f.1).collect();
    all.sortc();
    all.dedup();
    let labels = |v: &[(u32, String, String)]| {
        let mut l: Vec<&String> = v.iter().map(|f| &f.1).collect();
        l.sortc();
        l.dedup();
        l.len()
    };
    for (b, files) in batches.iter().zip(&per) {
        if labels(files) == 1 && all.len() > 1 {
            let c = &files[0].1;
            // every file of this condition is in this batch
            let elsewhere = per.iter().flatten().filter(|f| f.1 == *c).count() > files.len();
            if !elsewhere {
                out.push(Warning {
                    key: GROUP_IS_BATCH,
                    batch: b.name.clone(),
                    value: Some(files.len() as u32),
                    files: sorted_names(files.iter().map(|f| f.2.clone())),
                    condition: c.clone(),
                });
            }
        }
        let n = labels(files);
        let two = |c: &String| files.iter().filter(|f| f.1 == *c).count() >= 2;
        let enough = {
            let mut l: Vec<&String> = files.iter().map(|f| &f.1).collect();
            l.sortc();
            l.dedup();
            l.iter().filter(|c| two(c)).count() >= 2
        };
        let runs = 1 + files.windows(2).filter(|w| w[0].1 != w[1].1).count();
        if enough && n > 1 && runs == n {
            let mut names: Vec<&str> = files.iter().map(|f| f.1.as_str()).collect();
            names.dedup();
            out.push(Warning {
                key: GROUPS_IN_BLOCKS,
                batch: b.name.clone(),
                value: Some(runs as u32),
                files: files.iter().map(|f| f.2.clone()).collect(),
                condition: names.join(", "),
            });
        }
    }
    out
}

/// The batch of every file: the design's when given, else the batch of the sample table, else the default one.
fn batches_for(cs: &[samples::Sample], design: Option<&[u8]>) -> Result<Vec<String>> {
    Ok(match design {
        Some(d) => {
            let named: Vec<Sample> = cs.iter().map(sample_of).collect();
            batches_of(&named, &design::from_json(d)?)
        }
        None => cs
            .iter()
            .map(|c| {
                if c.batch.is_empty() {
                    DEFAULT_BATCH.to_string()
                } else {
                    c.batch.clone()
                }
            })
            .collect(),
    })
}

/// The `runorder/1` text for the sample table `samples` (`samples/1`); the batches come from `design` (`design/1`) when it is given, else from the batch of each file, else one batch.
/// `params` are the parameters of the step.
pub fn runorder_text(
    params: &[(String, Value)],
    samples: &[u8],
    design: Option<&[u8]>,
) -> Result<String> {
    let lim = limits_of(params);
    let (cs, missing) = read_samples(samples)?;
    let batch = batches_for(&cs, design)?;
    let mut warnings = order_warnings(&cs, &missing);
    let mut names: Vec<&String> = batch.iter().collect();
    names.sortc();
    names.dedup();
    let batches: Vec<Batch> = names
        .into_iter()
        .map(|name| {
            let mine = |want: bool| {
                cs.iter()
                    .zip(&missing)
                    .zip(&batch)
                    .filter(move |((_, m), b)| *b == name && **m == want)
            };
            let mut files: Vec<(u32, &samples::Sample)> =
                mine(false).map(|((c, _), _)| (c.order, c)).collect();
            files.sortc_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.file.cmp(&b.1.file)));
            Batch {
                name: name.clone(),
                files,
                unordered: mine(true).map(|((c, _), _)| c).collect(),
            }
        })
        .collect();
    let mut o = Out::default();
    o.raw("{\"schema\":\"runorder/1\",\"params\":{\"qc_every_max\":")
        .int(lim.qc_every_max as i64);
    o.raw(",\"std_levels_min\":").int(lim.std_levels_min as i64);
    o.raw(",\"blank_per_batch\":")
        .raw(if lim.blank_per_batch { "true" } else { "false" })
        .raw("},\"batches\":[");
    for (n, b) in batches.iter().enumerate() {
        o.raw(if n > 0 { "," } else { "" });
        write_batch(b, &mut o);
        warnings.extend(batch_warnings(b, &lim));
    }
    warnings.extend(design_warnings(&batches));
    o.raw("],\"warnings\":[");
    warnings.sortc_by(|a, b| {
        a.batch
            .cmp(&b.batch)
            .then_with(|| rank(a.key).cmp(&rank(b.key)))
            .then_with(|| a.files.cmp(&b.files))
    });
    for (k, w) in warnings.iter().enumerate() {
        o.raw(if k > 0 { ",{\"key\":" } else { "{\"key\":" })
            .str(w.key)
            .raw(",\"batch\":")
            .str(&w.batch)
            .raw(",\"value\":");
        match w.value {
            Some(v) => o.int(v as i64),
            None => o.raw("null"),
        };
        o.raw(",\"files\":");
        strings(&mut o, &w.files);
        if !w.condition.is_empty() {
            o.raw(",\"condition\":").str(&w.condition);
        }
        o.raw("}");
    }
    o.raw("]}");
    Ok(o.0)
}

fn rank(key: &str) -> usize {
    KEY_ORDER
        .iter()
        .position(|k| *k == key)
        .unwrap_or(KEY_ORDER.len())
}

fn sorted_names(it: impl Iterator<Item = String>) -> Vec<String> {
    let mut v: Vec<String> = it.collect();
    v.sortc();
    v
}

fn strings(o: &mut Out, list: &[String]) {
    o.raw("[");
    for (k, s) in list.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" }).str(s);
    }
    o.raw("]");
}

#[cfg(test)]
#[path = "runorder_tests.rs"]
mod tests;
