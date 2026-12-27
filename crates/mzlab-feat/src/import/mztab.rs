//! mzTab-M 2.0 (tab separated: MTD, SMH/SML, SFH/SMF, SEH/SME), the exchange format MS-DIAL, LipidDataAnalyzer, Progenesis and mzLab write. The subset read:
//! one feature per SMF row with the abundances of its assays, the names of its small molecule (SML) and of its evidence (SME), the runs, their polarity and
//! the study variables. All the rest is named in the loss report. Specification: https://github.com/HUPO-PSI/mzTab (2.0-Metabolomics-Release).

use super::chem::{clean_name, norm_adduct, ppm_of};
use super::delim::{jstrim, num};
use super::model::{Iin, Rec, SampleInfo, Table, V};
use super::msdial::{is_placeholder, is_unproven};
use super::mztab_text::{
    any_number, at, index_of, items, param_name, push_new, sections, File, Meta, Part,
};
use super::ImportError;
use std::collections::HashMap;

/// The format of a file whose metadata starts in `head`.
pub fn is_mztab(head: &str) -> bool {
    head.lines().any(|l| {
        l.strip_prefix("MTD\t")
            .is_some_and(|r| r.trim_start().starts_with("mzTab-"))
    })
}

/// `[M+H]1+` is `[M+H]+`; the rest as `norm_adduct`.
fn adduct(s: &str) -> String {
    let a = norm_adduct(s);
    for sign in ['+', '-'] {
        if let Some(core) = a.strip_suffix(&format!("]1{sign}")) {
            return format!("{core}]{sign}");
        }
    }
    a
}

/// The name of the run at `location`: the last part of the path, decoded, without the extension.
fn run_name(location: &str) -> String {
    let last = location.rsplit(['/', '\\']).next().unwrap_or("");
    let (b, mut out, mut i) = (last.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        let code = last.get(i + 1..i + 3).filter(|_| b[i] == b'%');
        match code.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(c) => {
                out.push(c);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    let name = String::from_utf8_lossy(&out).into_owned();
    match name.rsplit_once('.') {
        Some((stem, ext))
            if !stem.is_empty()
                && ext.len() <= 5
                && ext.starts_with(|c: char| c.is_ascii_alphabetic())
                && ext.bytes().all(|c| c.is_ascii_alphanumeric()) =>
        {
            stem.to_string()
        }
        _ => name,
    }
}

/// The names of the assays in `ns`: their run, or the name of the assay where the runs do not tell the assays apart.
fn assay_names(meta: &Meta, ns: &[usize]) -> Vec<String> {
    let told = |v: &[String]| (0..v.len()).all(|i| !v[i].is_empty() && !v[..i].contains(&v[i]));
    let of_run = |n: &usize| {
        run_name(meta.get(&format!(
            "{}-location",
            meta.get(&format!("assay[{n}]-ms_run_ref"))
        )))
    };
    let runs: Vec<String> = ns.iter().map(of_run).collect();
    let own: Vec<String> = ns
        .iter()
        .map(|n| meta.get(&format!("assay[{n}]")).to_string())
        .collect();
    if told(&runs) {
        runs
    } else if told(&own) {
        own
    } else {
        ns.iter().map(|n| format!("assay_{n}")).collect()
    }
}

/// The group of every assay: its study variable, when there is more than one.
fn groups(meta: &Meta, ns: &[usize]) -> Vec<String> {
    let of = |k: &str| index_of(k, "study_variable", "").is_some();
    let names = meta.all(of);
    let mut out = vec![String::new(); ns.len()];
    for (key, name) in &names {
        let refs = meta.get(&format!("{key}-assay_refs"));
        for r in refs.split(['|', ',']) {
            let n = index_of(jstrim(r), "assay", "");
            let i = ns.iter().position(|x| Some(*x) == n);
            if let Some(i) = i.filter(|i| out[*i].is_empty() && names.len() > 1) {
                out[i] = name.to_string();
            }
        }
    }
    out
}

/// 1, -1, or 0 when the runs do not say it or say both.
fn polarity(meta: &Meta) -> (i32, bool) {
    let runs = meta.all(|k| k.starts_with("ms_run[") && k.contains("]-scan_polarity["));
    let has = |w: &str, a: &str| {
        runs.iter()
            .any(|(_, v)| v.contains(a) || v.to_lowercase().contains(w))
    };
    match (has("positive", "MS:1000130"), has("negative", "MS:1000129")) {
        (true, true) => (0, true),
        (true, false) => (1, false),
        (false, true) => (-1, false),
        _ => (0, false),
    }
}

/// The columns that name a molecule, the same in SML and SME.
struct Who([Option<usize>; 6]);

const WHO: [(&str, &str); 6] = [
    ("chemical_name", "name"),
    ("chemical_formula", "formula"),
    ("smiles", "smiles"),
    ("inchi", "inchi"),
    ("database_identifier", "database"),
    ("uri", "uri"),
];

impl Who {
    fn of(p: &Part) -> Who {
        Who(WHO.map(|w| p.col(w.0)))
    }
    fn says(&self, r: &[&str]) -> bool {
        if is_placeholder(at(r, self.0[0])) {
            return false;
        }
        self.0.iter().take(5).any(|i| !at(r, *i).is_empty())
    }
    /// The identity in `r`; `k`: the item of its `|` lists, `None` = the whole cells.
    fn rec(&self, r: &[&str], k: Option<usize>, source: &str) -> Rec {
        let mut a = Rec::default();
        a.set("source", V::s(source));
        for key in ["type", "score", "ppm"] {
            a.set(key, V::Null);
        }
        for (i, (_, key)) in self.0.iter().zip(WHO) {
            let cell = at(r, *i);
            let v = k.map_or(cell, |k| items(cell).get(k).copied().unwrap_or(""));
            a.set(key, V::s(v));
            if key == "name" {
                a.set("cleanName", V::Str(clean_name(v)));
            }
        }
        for (key, v) in [
            ("ik", V::s("")),
            ("adduct", V::s("")),
            ("analog", V::Bool(false)),
        ] {
            a.set(key, v);
        }
        for (key, v) in [("propagated", false), ("external", true)] {
            a.set(key, V::Bool(v));
        }
        a.set("notes", V::List(vec![]));
        a
    }
}

/// The evidence rows as annotations: `(rank, annotation)`.
fn evidence(f: &File, source: &str) -> Vec<(f64, Rec)> {
    let p = &f.evidence;
    let who = Who::of(p);
    let ik = p.col("opt_global_mzlab_inchikey");
    let scores: Vec<(usize, &str)> = p
        .numbered("id_confidence_measure", "")
        .iter()
        .map(|(n, i)| {
            (
                *i,
                param_name(f.meta.get(&format!("id_confidence_measure[{n}]"))),
            )
        })
        .collect();
    let [ion, exp, theory, spectra, rank] = [
        "adduct_ion",
        "exp_mass_to_charge",
        "theoretical_mass_to_charge",
        "spectra_ref",
        "rank",
    ]
    .map(|c| p.col(c));
    p.rows
        .iter()
        .map(|r| {
            let mut a = who.rec(r, None, source);
            a.set("ik", V::s(at(r, ik)));
            if let Some((v, name)) = scores
                .iter()
                .find_map(|(i, n)| Some((num(at(r, Some(*i)))?, *n)))
            {
                a.set("type", V::s(name));
                a.set("score", V::Num(v));
            }
            let ppm = num(at(r, exp)).zip(num(at(r, theory)));
            a.set("ppm", V::opt(ppm.and_then(|(e, t)| ppm_of(e, t))));
            a.set("adduct", V::Str(adduct(at(r, ion))));
            let refs = items(at(r, spectra))
                .into_iter()
                .map(String::from)
                .collect();
            a.set("spectra", V::List(refs));
            (num(at(r, rank)).unwrap_or(f64::INFINITY), a)
        })
        .collect()
}

/// The annotations of one feature: each name once, with the best rank first and the spectra of all its evidence.
fn by_name(found: &[&(f64, Rec)]) -> Vec<Rec> {
    let mut order: Vec<usize> = (0..found.len()).collect();
    crate::sortc::by(&mut order, |a, b| found[*a].0.total_cmp(&found[*b].0));
    let mut out: Vec<Rec> = Vec::new();
    for a in order.iter().map(|i| &found[*i].1) {
        let same = |x: &&mut Rec| {
            crate::flow_level::lipid::class(a.text("name")).is_none()
                && x.text("name") == a.text("name")
                && x.text("formula") == a.text("formula")
        };
        match out.iter_mut().find(same) {
            Some(x) => {
                if let (Some(V::List(have)), Some(V::List(more))) =
                    (x.get("spectra"), a.get("spectra"))
                {
                    let mut all = have.clone();
                    more.iter().for_each(|s| push_new(&mut all, s.clone()));
                    x.set("spectra", V::List(all));
                }
            }
            None => out.push(a.clone()),
        }
    }
    out
}

/// Puts the names of the small molecules on their features, before the names only the evidence has. Returns the SML rows with an identity and how many of
/// them found a feature.
fn molecules(t: &mut Table, f: &File, source: &str) -> (usize, usize) {
    let p = &f.molecules;
    let who = Who::of(p);
    // said again, one by one, by the features
    p.col("adduct_ions");
    let [id, refs, neutral, reliability, measure, value] = [
        "SML_ID",
        "SMF_ID_REFS",
        "theoretical_neutral_mass",
        "reliability",
        "best_id_confidence_measure",
        "best_id_confidence_value",
    ]
    .map(|c| p.col(c));
    let (mut named, mut placed) = (0, 0);
    // a feature shared by several small molecules keeps them in the order of the file
    let mut have = vec![0; t.features.len()];
    for r in &p.rows {
        let on: Vec<usize> = items(at(r, refs))
            .iter()
            .filter_map(|i| t.feature(i))
            .collect();
        let says = who.says(r);
        t.left.unproven += usize::from(is_unproven(at(r, who.0[0])));
        named += usize::from(says);
        placed += usize::from(says && !on.is_empty());
        let n = who
            .0
            .iter()
            .map(|i| items(at(r, *i)).len())
            .max()
            .unwrap_or(0);
        for &i in &on {
            let x = &mut t.features[i];
            if let Some(ion) = x.iin.as_mut().filter(|_| have[i] == 0) {
                ion.id = at(r, id).to_string();
                ion.neutral = num(at(r, neutral));
            }
            let ion = x.iin.as_ref().map_or(String::new(), |i| i.ions.clone());
            for k in (0..n).filter(|_| says) {
                let mut a = who.rec(r, Some(k), source);
                a.set("adduct", V::Str(ion.clone()));
                if let Some(v) = num(at(r, value)) {
                    a.set("type", V::s(param_name(at(r, measure))));
                    a.set("score", V::Num(v));
                }
                if let Some(j) = x.ann.iter().position(|e| e.text("name") == a.text("name")) {
                    if j < have[i] {
                        continue;
                    }
                    a = x.ann.remove(j);
                }
                a.set("reliability", V::s(at(r, reliability)));
                x.ann.insert(have[i], a);
                have[i] += 1;
            }
        }
    }
    (named, placed)
}

/// The features and their abundances; the evidence rows that a feature refers to are marked in `used`.
fn features(t: &mut Table, f: &File, names: &[String], found: &[(f64, Rec)], used: &mut [bool]) {
    let p = &f.features;
    let areas = p.numbered("abundance_assay", "");
    let states = p.numbered("opt_assay", "_cell_state");
    let [id, refs, ion, mz, rt] = [
        "SMF_ID",
        "SME_ID_REFS",
        "adduct_ion",
        "exp_mass_to_charge",
        "retention_time_in_seconds",
    ]
    .map(|c| p.col(c));
    let sme = f.evidence.col("SME_ID");
    let mut rows: HashMap<&str, usize> = HashMap::new();
    for (i, r) in f.evidence.rows.iter().enumerate() {
        rows.entry(at(r, sme)).or_insert(i);
    }
    for r in &p.rows {
        let (Some(mz), Some(rt), false) = (num(at(r, mz)), num(at(r, rt)), at(r, id).is_empty())
        else {
            t.left.lines += 1;
            continue;
        };
        let x = t.add_feature(at(r, id), mz, rt / 60.0);
        for ((_, i), name) in areas.iter().zip(names) {
            if let Some(a) = num(at(r, Some(*i))).filter(|a| *a != 0.0) {
                x.set_area(name, a);
            }
        }
        if !states.is_empty() {
            let seen = |n: usize| {
                let word = states
                    .iter()
                    .find(|s| s.0 == n)
                    .map_or("", |s| at(r, Some(s.1)));
                matches!(word, "detected" | "forced")
            };
            let list = areas.iter().zip(names).filter(|(a, _)| seen(a.0));
            x.detected = Some(list.map(|(_, n)| n.clone()).collect());
        }
        let ions = adduct(at(r, ion));
        x.iin = (!ions.is_empty()).then(|| Iin {
            id: format!("SMF {}", at(r, id)),
            ions,
            neutral: None,
        });
        let mine: Vec<usize> = items(at(r, refs))
            .iter()
            .filter_map(|i| rows.get(i).copied())
            .collect();
        mine.iter().for_each(|i| used[*i] = true);
        x.ann = by_name(&mine.iter().map(|i| &found[*i]).collect::<Vec<_>>());
    }
}

/// What of the file has no place in the model.
fn left_out(t: &mut Table, f: &File) {
    let mut columns = f.molecules.unread("SML");
    columns.extend(f.features.unread("SMF"));
    columns.extend(f.evidence.unread("SME"));
    t.leave(columns);
    let unit = f.meta.get("small_molecule_feature-quantification_unit");
    let name = param_name(unit);
    if !name.to_lowercase().contains("area") {
        let name = if name.is_empty() { "not given" } else { name };
        t.left.unit = Some(name.to_string());
    }
    let read = f.meta.read.borrow();
    for (i, (key, _)) in f.meta.lines.iter().enumerate() {
        if !read.contains(&i) {
            t.left.metadata.0 += 1;
            push_new(&mut t.left.metadata.1, any_number(key));
        }
    }
}

pub fn read_mztab(text: &str, name: &str, pol: i32) -> Result<Table, ImportError> {
    let f = sections(text);
    let refuse = |m: &str| Err(ImportError::new("columns", m));
    let version = f.meta.get("mzTab-version");
    if !(version.starts_with("2.") && version.ends_with("-M")) {
        return refuse(&format!(
            "mzTab {version}: only mzTab-M 2 (metabolomics) is read"
        ));
    }
    if f.features.head.is_empty() {
        return refuse(
            "mzTab-M without the feature section (SMF): it has no m/z and no retention time",
        );
    }
    let (said, both) = polarity(&f.meta);
    let mut t = Table::new("mztab", name, if pol != 0 { pol } else { said });
    if both {
        t.warn("Runs of both polarities in one table: the adduct of a row says its own.".into());
    }
    let software = param_name(f.meta.get("software[1]"));
    let source = if software.is_empty() {
        "mzTab-M"
    } else {
        software
    };
    let ns: Vec<usize> = f
        .features
        .numbered("abundance_assay", "")
        .iter()
        .map(|c| c.0)
        .collect();
    let names = assay_names(&f.meta, &ns);
    let found = evidence(&f, source);
    let mut used = vec![false; found.len()];
    features(&mut t, &f, &names, &found, &mut used);
    let (named, placed) = molecules(&mut t, &f, source);
    let info = groups(&f.meta, &ns).into_iter().map(|class| SampleInfo {
        class,
        ..Default::default()
    });
    t.about = names.iter().cloned().zip(info).collect();
    t.samples = names;
    left_out(&mut t, &f);
    let matched = used.iter().filter(|u| **u).count();
    t.stat("features", t.features.len() as f64);
    t.stat("annotationRows", (named + found.len()) as f64);
    t.stat("annotationsMerged", (placed + matched) as f64);
    Ok(t)
}

#[cfg(test)]
#[path = "mztab_tests.rs"]
mod tests;
