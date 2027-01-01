//! The feature table as mzTab-M 2.0 (tab separated; sections MTD, SMH/SML, SFH/SMF), written from the public specification of the format
//! (Hoffmann et al., Anal. Chem. 2019, 91, 3302; https://github.com/HUPO-PSI/mzTab). One small molecule and one feature per row of the view. It adds
//! no identity and raises no level: without the library hits and the levels of the plan every row is level 4 (unknown compound), and a row that names a hypothesis
//! only carries its adduct. With them (`export_mztab_evidence`) the rows take the names and the levels of `annot.level` and the file has the evidence section
//! (SEH/SME), one row per library hit with the reference of its spectrum. Used by the `export.mztab` step.

use crate::export::Ctx;
use crate::export_mztab_evidence::{
    comments, databases, file_format, measure, or_null, section, Evidence, Files,
};
use crate::export_write::{collect, flush, write_fix, write_sig8};
use crate::rowident::adduct_names;
use crate::value_state::cell_state;
use mzlab_core::error::Result;
use mzlab_core::json::Out;
use std::fmt::Write;

/// `null`: the value does not apply; `NaN`: it applies but was not measured.
pub(crate) const NULL: &str = "null";
const NAN: &str = "NaN";
/// The comment line that opens the file: the identification columns carry no score.
pub(crate) const COMMENT: &str =
    "This file carries quantification only; identification columns are not scored.";
/// Reliability of every small molecule in the default scheme of the format (1-4): unknown compound.
const RELIABILITY: &str = "4";

/// A field without the characters that split the lines and the fields.
pub(crate) fn clean(s: &str) -> String {
    s.chars()
        .map(|c| {
            if matches!(c, '\t' | '\r' | '\n') {
                ' '
            } else {
                c
            }
        })
        .collect()
}

/// A file name as the path of a `file:///` location.
pub(crate) fn location(name: &str) -> String {
    let mut out = String::from("file:///");
    for b in name.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub(crate) fn line(out: &mut String, cells: &[String]) {
    out.push_str(
        &cells
            .iter()
            .map(|c| clean(c))
            .collect::<Vec<_>>()
            .join("\t"),
    );
    out.push('\n');
}

/// The study variables: the files of one condition (role unless a sample, group or else series, concentration, time; `all` for a file with none) in order
/// of first appearance and the assays of each. So the mean and the variation are the ones of replicates, never of two series, two times or two levels.
fn study_variables(c: &Ctx) -> Vec<(String, Vec<usize>)> {
    let mut v: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, s) in c.samples.iter().enumerate() {
        let number = |v: Option<f64>, unit: &str| {
            let mut o = Out::default();
            if let Some(v) = v {
                o.num(v).raw(if unit.is_empty() { "" } else { " " });
                o.raw(unit);
            }
            o.0
        };
        let conc = number(s.conc, s.unit.as_deref().unwrap_or_default());
        let time = number(s.time_min.filter(|_| s.kind != "t0"), "min");
        let role = if s.kind == "sample" { "" } else { &s.kind };
        let mut name = String::new();
        for part in [role, &s.condition, &conc, &time] {
            // the group of a file read back from an mzTab-M holds the other parts already
            let known = part != s.condition && s.condition.split(", ").any(|p| p == part);
            if !part.is_empty() && !known {
                name += if name.is_empty() { "" } else { ", " };
                name += part;
            }
        }
        if name.is_empty() {
            name += "all";
        }
        match v.iter_mut().find(|(n, _)| *n == name) {
            Some((_, a)) => a.push(i),
            None => v.push((name, vec![i])),
        }
    }
    v
}

fn scan_label(sign: i8) -> &'static str {
    if sign < 0 {
        "[MS, MS:1000129, negative scan, ]"
    } else {
        "[MS, MS:1000130, positive scan, ]"
    }
}

fn scan_signs(c: &Ctx, file: usize) -> Vec<i8> {
    let t = c.table;
    let mut signs = Vec::new();
    for (r, &sign) in t.transition_polarity.iter().enumerate() {
        if sign != 0
            && t.state[t.cell(r, file)] != crate::aligned::CELL_ABSENT
            && !signs.contains(&sign)
        {
            signs.push(sign);
        }
    }
    if signs.is_empty() {
        signs.push(c.polarity);
    }
    signs
}

fn metadata(out: &mut String, c: &Ctx, svs: &[(String, Vec<usize>)], e: Option<&Evidence>) {
    let mut m = |k: &str, v: String| line(out, &["MTD".into(), k.into(), v]);
    m("mzTab-version", "2.0.0-M".into());
    m(
        "mzTab-ID",
        format!("mzlab-{}", &c.table_sha256[..c.table_sha256.len().min(16)]),
    );
    m(
        "software[1]",
        format!("[,, mzLab, {}]", env!("CARGO_PKG_VERSION")),
    );
    m(
        "quantification_method",
        "[MS, MS:1001834, LC-MS label-free quantitation analysis, ]".into(),
    );
    m(
        "small_molecule-quantification_unit",
        "[MS, MS:1001844, MS1 feature area, ]".into(),
    );
    m(
        "small_molecule_feature-quantification_unit",
        "[MS, MS:1001844, MS1 feature area, ]".into(),
    );
    m(
        "small_molecule-identification_reliability",
        "[MS, MS:1002896, compound identification confidence level, ]".into(),
    );
    databases(e, &mut m);
    let measures = e.map(|e| e.measures.as_slice()).unwrap_or_default();
    for (i, name) in measures.iter().enumerate() {
        m(&format!("id_confidence_measure[{}]", i + 1), measure(name));
    }
    for (i, s) in c.samples.iter().enumerate() {
        let n = i + 1;
        m(&format!("ms_run[{n}]-location"), location(&s.file));
        if let Some(id) = e.and_then(|e| e.id_formats[i]) {
            if let Some(f) = file_format(&s.file) {
                m(&format!("ms_run[{n}]-format"), f.into());
            }
            m(
                &format!("ms_run[{n}]-id_format"),
                format!("[MS, MS:{id} nativeID format, ]"),
            );
        }
        for (j, sign) in scan_signs(c, i).into_iter().enumerate() {
            let polarity = scan_label(sign);
            m(
                &format!("ms_run[{n}]-scan_polarity[{}]", j + 1),
                polarity.into(),
            );
        }
        m(&format!("assay[{n}]"), format!("assay_{n}"));
        m(&format!("assay[{n}]-ms_run_ref"), format!("ms_run[{n}]"));
    }
    for (j, (name, assays)) in svs.iter().enumerate() {
        let n = j + 1;
        m(&format!("study_variable[{n}]"), name.clone());
        m(
            &format!("study_variable[{n}]-assay_refs"),
            assays
                .iter()
                .map(|a| format!("assay[{}]", a + 1))
                .collect::<Vec<_>>()
                .join("|"),
        );
        m(
            &format!("study_variable[{n}]-description"),
            format!("Samples of group {name}"),
        );
    }
    m("cv[1]-label", "MS".into());
    m("cv[1]-full_name", "PSI-MS controlled vocabulary".into());
    m("cv[1]-version", "4.2.6".into());
    m(
        "cv[1]-uri",
        "https://raw.githubusercontent.com/HUPO-PSI/psi-ms-CV/master/psi-ms.obo".into(),
    );
}

/// Mean and coefficient of variation of the areas present in a study variable: None when no area is present; the variation is None below two
/// areas or with a mean that is not positive (`null` in the file).
fn summary(v: &[f64]) -> Option<(f64, Option<f64>)> {
    if v.is_empty() {
        return None;
    }
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    let cv = (v.len() >= 2 && mean > 0.0).then(|| {
        let var = v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (v.len() - 1) as f64;
        var.sqrt() / mean
    });
    Some((mean, cv))
}

/// What the three table sections read: the rows of the view and the identity each one names.
/// `E`: with the evidence of a plan. Without it none of its code is in the file writer of the `table` `.wasm`.
struct Body<'a, const E: bool> {
    c: &'a Ctx<'a>,
    rows: Vec<usize>,
    svs: Vec<(String, Vec<usize>)>,
    adducts: [&'static str; 7],
    /// Opt-in: one `opt_assay[n]_cell_state` column per assay after the abundances (the value-state word of each cell).
    states: bool,
    evidence: Option<Evidence>,
}

impl<'a, const E: bool> Body<'a, E> {
    fn evidence(&self) -> Option<&Evidence> {
        self.evidence.as_ref().filter(|_| E)
    }

    fn new(c: &'a Ctx<'a>, states: bool, evidence: Option<Evidence>) -> Self {
        Body {
            evidence,
            states,
            c,
            rows: c.rows(),
            svs: study_variables(c),
            adducts: adduct_names(),
        }
    }

    /// Adduct of the hypothesis a row names (None without one or without a matched adduct).
    fn adduct(&self, r: usize) -> Option<&'static str> {
        let id = &self.c.table.ident;
        if id.is_empty() || id.src[r] >> 1 == 0 {
            return None;
        }
        self.adducts
            .get(usize::from(id.ion[r]).wrapping_sub(1))
            .copied()
    }

    /// The identification cells of a small molecule, `database_identifier` to `best_id_confidence_value`, each after a tab. A row without a name allocates nothing.
    fn write_identity(&self, out: &mut String, r: usize) {
        let named = self.evidence();
        let named = named.and_then(|e| Some((e, e.identity(r)?)));
        let Some((e, (h, identity))) = named else {
            let adduct = self.adduct(r).unwrap_or(NULL);
            let _ = write!(out, "\t{NULL}\t{NULL}\t{NULL}\t{NULL}\t{NULL}\t{NULL}\t{NULL}\t{adduct}\t{RELIABILITY}\t{NULL}\t{NULL}");
            return;
        };
        let cell = |v: &str| clean(&or_null(v));
        let (id, name, smiles) = match &identity.name_only {
            Some(name) => (NULL.into(), cell(name), NULL.into()),
            None => (cell(&h.database_id), cell(&h.name), cell(&h.smiles)),
        };
        let (formula, adduct) = (cell(&h.formula), cell(&h.adduct));
        let reliability = identity.reliability;
        let _ = write!(
            out,
            "\t{id}\t{formula}\t{smiles}\t{NULL}\t{name}\t{NULL}\t{NULL}\t{adduct}\t{reliability}\t{}\t{}",
            measure(&e.measures[h.measure]),
            h.score
        );
    }

    /// The evidence of a feature, each cell after a tab: its `SME_ID`s and the ambiguity code.
    fn write_refs(&self, out: &mut String, r: usize) {
        out.push('\t');
        let (ids, code) = match self.evidence().and_then(|e| e.refs(r)) {
            Some((ids, code)) => (ids, code),
            None => (String::new(), None),
        };
        out.push_str(if ids.is_empty() { NULL } else { &ids });
        let _ = match code {
            Some(c) => write!(out, "\t{c}"),
            None => write!(out, "\t{NULL}"),
        };
    }

    /// The charge of a feature: a positive integer in both polarities (the scan polarity is in the metadata).
    fn charge(&self, r: usize) -> u32 {
        let t = self.c.table;
        let z = (!t.meta.is_empty()).then(|| t.meta.get(r).charge.unsigned_abs());
        z.map(u32::from).filter(|&z| z != 0).unwrap_or(1)
    }

    fn area(&self, r: usize, k: usize) -> Option<f64> {
        self.c.area(r, k).filter(|a| a.is_finite())
    }

    /// The areas of a row, one per sample, into `v` (cleared first, one buffer serves every row).
    fn fill(&self, r: usize, v: &mut Vec<Option<f64>>) {
        v.clear();
        v.extend((0..self.c.samples.len()).map(|k| self.area(r, k)));
    }
}

/// The state words of a row, one cell per sample after a tab (the same words as the `.mzfeat` store and the aligned CSV: detected, forced, filled, absent, na;
/// `below_loq` needs a calibration range, which a feature table has not).
fn write_states<const E: bool>(body: &Body<E>, out: &mut String, r: usize) {
    if !body.states {
        return;
    }
    let nf = body.c.table.n_files;
    for k in 0..body.c.samples.len() {
        out.push('\t');
        out.push_str(cell_state(body.c.table.state[r * nf + k], false));
    }
}

/// The areas of a row as cells (`NaN` where the file has none), each after a tab.
fn write_areas(out: &mut String, v: &[Option<f64>]) {
    for a in v {
        out.push('\t');
        match a {
            Some(x) => write_sig8(out, *x),
            None => out.push_str(NAN),
        }
    }
}

fn small_molecules<const E: bool>(body: &Body<E>, out: &mut String, emit: &mut dyn FnMut(&str)) {
    let n_sv = body.svs.len();
    let mut head: Vec<String> = [
        "SMH",
        "SML_ID",
        "SMF_ID_REFS",
        "database_identifier",
        "chemical_formula",
        "smiles",
        "inchi",
        "chemical_name",
        "uri",
        "theoretical_neutral_mass",
        "adduct_ions",
        "reliability",
        "best_id_confidence_measure",
        "best_id_confidence_value",
    ]
    .map(String::from)
    .to_vec();
    head.extend((1..=body.c.samples.len()).map(|n| format!("abundance_assay[{n}]")));
    head.extend((1..=n_sv).map(|n| format!("abundance_study_variable[{n}]")));
    head.extend((1..=n_sv).map(|n| format!("abundance_variation_study_variable[{n}]")));
    if body.states {
        head.extend((1..=body.c.samples.len()).map(|n| format!("opt_assay[{n}]_cell_state")));
    }
    line(out, &head);
    let (mut v, mut pres, mut sums) = (Vec::new(), Vec::new(), Vec::new());
    for (i, &r) in body.rows.iter().enumerate() {
        let n = i + 1;
        let _ = write!(out, "SML\t{n}\t{n}");
        body.write_identity(out, r);
        body.fill(r, &mut v);
        write_areas(out, &v);
        sums.clear();
        for (_, a) in &body.svs {
            pres.clear();
            pres.extend(a.iter().filter_map(|&k| v[k]));
            sums.push(summary(&pres));
        }
        for s in &sums {
            out.push('\t');
            match s {
                Some((m, _)) => write_sig8(out, *m),
                None => out.push_str(NAN),
            }
        }
        for s in &sums {
            out.push('\t');
            match s.and_then(|(_, cv)| cv) {
                Some(x) => write_sig8(out, x),
                None => out.push_str(NULL),
            }
        }
        write_states(body, out, r);
        out.push('\n');
        flush(out, emit);
    }
}

fn features<const E: bool>(body: &Body<E>, out: &mut String, emit: &mut dyn FnMut(&str)) {
    let (c, t) = (body.c, body.c.table);
    let mut head: Vec<String> = [
        "SFH",
        "SMF_ID",
        "SME_ID_REFS",
        "SME_ID_REF_ambiguity_code",
        "adduct_ion",
        "isotopomer",
        "exp_mass_to_charge",
        "charge",
        "retention_time_in_seconds",
        "retention_time_in_seconds_start",
        "retention_time_in_seconds_end",
    ]
    .map(String::from)
    .to_vec();
    head.extend((1..=c.samples.len()).map(|n| format!("abundance_assay[{n}]")));
    if body.states {
        head.extend((1..=c.samples.len()).map(|n| format!("opt_assay[{n}]_cell_state")));
    }
    if !t.q3.is_empty() {
        head.extend(["opt_global_q3", "opt_global_polarity"].map(String::from));
    }
    line(out, &head);
    let mut v = Vec::new();
    for (i, &r) in body.rows.iter().enumerate() {
        let q = (!t.meta.is_empty()).then(|| t.meta.get(r));
        let charge = body.charge(r);
        let _ = write!(out, "SMF\t{}", i + 1);
        body.write_refs(out, r);
        let _ = write!(out, "\t{}\t{NULL}\t", body.adduct(r).unwrap_or(NULL));
        write_fix(out, t.mz[r], 5);
        let _ = write!(out, "\t{charge}\t");
        write_fix(out, t.rt[r] * 60.0, 2);
        for e in [q.map(|q| q.rt_lo), q.map(|q| q.rt_hi)] {
            out.push('\t');
            match e.filter(|x| x.is_finite()) {
                Some(x) => write_fix(out, f64::from(x) * 60.0, 2),
                None => out.push_str(NULL),
            }
        }
        body.fill(r, &mut v);
        write_areas(out, &v);
        write_states(body, out, r);
        if let Some(&q3) = t.q3.get(r) {
            out.push('\t');
            write_fix(out, q3, 5);
            out.push('\t');
            out.push_str(c.transition_polarity(r).unwrap_or(NULL));
        }
        out.push('\n');
        flush(out, emit);
    }
}

/// The mzTab-M file of the rows of the view; the bytes depend only on the table, the samples and the view.
pub fn mztab(c: &Ctx) -> String {
    mztab_with(c, false)
}

/// The same file; with `states` every assay also has the optional column `opt_assay[n]_cell_state` (the state word of each abundance cell).
pub fn mztab_with(c: &Ctx, states: bool) -> String {
    collect(|e| mztab_to(c, states, e))
}

/// `mztab_with` in pieces through `emit`.
pub fn mztab_to(c: &Ctx, states: bool, emit: &mut dyn FnMut(&str)) {
    write(&Body::<false>::new(c, states, None), emit);
}

/// `mztab_to` with the names, the levels and the evidence of the files of the plan; without files the bytes are the ones of `mztab_to`.
pub fn mztab_evidence_to(
    c: &Ctx,
    states: bool,
    files: &Files,
    emit: &mut dyn FnMut(&str),
) -> Result<()> {
    write(
        &Body::<true>::new(c, states, Evidence::read(c, files)?),
        emit,
    );
    Ok(())
}

fn write<const E: bool>(body: &Body<E>, emit: &mut dyn FnMut(&str)) {
    let mut out = String::new();
    let e = body.evidence();
    comments(e, &mut out);
    metadata(&mut out, body.c, &body.svs, e);
    out.push('\n');
    small_molecules(body, &mut out, emit);
    out.push('\n');
    features(body, &mut out, emit);
    if let Some(e) = e {
        section(e, &body.rows, &|r| body.charge(r), &mut out, emit);
    }
    emit(&out);
}
