//! `lipid-amounts/1`: the lipids of an imported table against internal standards, one per class, with the totals of each class (#8895, first part).
//! A result is absolute only with a standard of the same class in a unit mzLab knows; everything else says relative and why. A signal is counted once: rows
//! are features, a class is summed on one adduct, and a feature whose names belong to different classes stays out. Not done here: isotope overlap,
//! fragment evidence, uncertainty.

use super::lipid_standards::{self as standards, bad, Standard};
use super::model::{Rec, Table, V};
use crate::sortc;
use mzlab_core::error::Result;
use mzlab_core::json::Out;
use mzlab_core::samples::conc_in;

/// What was tried and what is missing, in every answer.
const VALIDATION: &str = "synthetic mixture only";
const NOT_CHECKED: [&str; 3] = ["isotope_overlap", "identity_evidence", "uncertainty"];

/// One feature with its one lipid.
struct Hit {
    feature: usize,
    class: String,
    label: String,
    /// The other names of the feature, when the label is only what they share.
    names: Vec<String>,
    adduct: String,
}

struct Excluded {
    id: String,
    name: String,
    reason: &'static str,
}

/// A value of a sample; `None` with its reason.
type Cell = std::result::Result<f64, &'static str>;

struct Species {
    label: String,
    names: Vec<String>,
    features: Vec<usize>,
    areas: Vec<Option<f64>>,
    values: Vec<Cell>,
}

struct Class {
    name: String,
    absolute: bool,
    reason: &'static str,
    unit: String,
    adduct: String,
    /// The line of the standards used in each sample.
    used: Vec<Option<usize>>,
    species: Vec<Species>,
    areas: Vec<Option<f64>>,
    totals: Vec<Cell>,
}

pub struct Amounts {
    samples: Vec<String>,
    standards: Vec<Standard>,
    classes: Vec<Class>,
    excluded: Vec<Excluded>,
    warnings: Vec<&'static str>,
}

fn species_of(shorthand: &str) -> Option<String> {
    let fields = super::lipid_structure::fields(shorthand, "species");
    fields.into_iter().find_map(|(k, v)| match v {
        V::Str(s) if k == "shorthand" => Some(s),
        _ => None,
    })
}

fn push_new(list: &mut Vec<String>, v: &str) {
    if !list.iter().any(|x| x == v) {
        list.push(v.into());
    }
}

/// The lipid of a feature from all its source rows: the one name, else the sum composition or the class they share.
fn hit(feature: usize, rows: &[&Rec]) -> std::result::Result<Hit, &'static str> {
    let (mut classes, mut labels, mut species, mut adducts) = (vec![], vec![], vec![], vec![]);
    for r in rows {
        if r.text("lipidClass").is_empty() {
            return Err(if r.text("structureLevel") == "ambiguous" {
                "ambiguous_name"
            } else {
                "name_not_read"
            });
        }
        push_new(&mut classes, r.text("lipidClass"));
        let short = Some(r.text("shorthand")).filter(|s| !s.is_empty());
        let label = short.unwrap_or(r.text("name").trim());
        push_new(&mut labels, label);
        push_new(&mut species, &species_of(label).unwrap_or(label.into()));
        push_new(&mut adducts, &super::norm_adduct(r.text("adduct")));
    }
    if classes.len() > 1 {
        return Err("competing_classes");
    }
    if adducts.len() > 1 {
        return Err("competing_adducts");
    }
    let class = classes.remove(0);
    let label = match (labels.len(), species.len()) {
        (1, _) => labels.remove(0),
        (_, 1) => species.remove(0),
        _ => class.clone(),
    };
    crate::sortc::any_by(&mut labels, |a, b| a.cmp(b));
    Ok(Hit {
        feature,
        class,
        label,
        names: labels,
        adduct: adducts.remove(0),
    })
}

/// One hit per feature, in the order of the features, and what stays out.
fn hits(t: &Table, of_standards: &[usize]) -> (Vec<Hit>, Vec<Excluded>) {
    let (mut out, mut excluded) = (vec![], vec![]);
    let mut by_feature: Vec<Vec<&Rec>> = vec![vec![]; t.features.len()];
    for r in &t.lipid_annotations {
        match r.num("featureIndex") {
            Some(i) => by_feature[i as usize].push(r),
            None => excluded.push(Excluded {
                id: r.text("id").into(),
                name: r.text("name").into(),
                reason: "no_row",
            }),
        }
    }
    for (i, rows) in by_feature.iter().enumerate() {
        if rows.is_empty() || of_standards.contains(&i) {
            continue;
        }
        match hit(i, rows) {
            Ok(h) => out.push(h),
            Err(reason) => excluded.push(Excluded {
                id: t.features[i].id.clone(),
                name: rows
                    .iter()
                    .map(|r| r.text("name"))
                    .collect::<Vec<_>>()
                    .join(" | "),
                reason,
            }),
        }
    }
    (out, excluded)
}

fn area(t: &Table, feature: usize, sample: &str) -> Option<f64> {
    let areas = &t.features[feature].areas;
    let v = areas.iter().find(|(s, _)| s == sample)?.1;
    (v.is_finite() && v > 0.0).then_some(v)
}

/// Sums in the order given; `None` when there is nothing to sum.
fn total(v: impl Iterator<Item = Option<f64>>) -> Option<f64> {
    v.flatten()
        .fold(None, |t: Option<f64>, x| Some(t.unwrap_or(0.0) + x))
}

struct Work<'a> {
    t: &'a Table,
    samples: &'a [String],
    standards: &'a [Standard],
    /// The feature of each line of the standards.
    rows: &'a [Option<usize>],
}

impl Work<'_> {
    /// The standard of a class in a sample: the line of that sample, else the line of every sample.
    fn standard(&self, class: &str, sample: &str) -> Option<usize> {
        let find = |of: &str| {
            self.standards
                .iter()
                .position(|s| s.sample == of && s.used_for.iter().any(|c| c == class))
        };
        find(sample).or_else(|| find(""))
    }

    /// Absolute or not, why, and the unit. One answer for the whole class: values of two kinds never share a line.
    fn basis(&self, class: &str, used: &[Option<usize>]) -> (bool, &'static str, String) {
        let area = |why| (false, why, "area".to_string());
        let lines: Vec<usize> = used.iter().flatten().copied().collect();
        let Some(&first) = lines.first() else {
            return area("no_standard");
        };
        if lines.iter().all(|&k| self.rows[k].is_none()) {
            return area("standard_not_in_table");
        }
        let ratio = |why| (false, why, "ratio to the standard".to_string());
        if !lines.iter().all(|&k| self.standards[k].own(class)) {
            return ratio("standard_of_another_class");
        }
        let unit = &self.standards[first].unit;
        let fits = |&k: &usize| {
            let u = &self.standards[k].unit;
            standards::known(u) && conc_in(1.0, u, unit).is_some()
        };
        if !lines.iter().all(fits) {
            return ratio("unit_not_convertible");
        }
        (true, "standard_of_the_class", unit.clone())
    }

    /// What one area counts for in a sample: `value = area * factor`.
    fn factor(&self, used: Option<usize>, sample: &str, absolute: bool, unit: &str) -> Cell {
        if unit == "area" {
            return Ok(1.0);
        }
        let k = used.ok_or("no_standard_for_the_sample")?;
        let s = &self.standards[k];
        let std_area = self.rows[k]
            .and_then(|f| area(self.t, f, sample))
            .ok_or("standard_not_found_in_the_sample")?;
        let conc = if absolute {
            conc_in(s.conc, &s.unit, unit).ok_or("unit_not_convertible")?
        } else {
            1.0
        };
        Ok(conc * s.dilution / s.response / std_area)
    }

    fn class(&self, name: &str, hits: &[&Hit], adduct: String) -> Class {
        let used: Vec<_> = self
            .samples
            .iter()
            .map(|s| self.standard(name, s))
            .collect();
        let (absolute, reason, unit) = self.basis(name, &used);
        let factors: Vec<Cell> = self
            .samples
            .iter()
            .zip(&used)
            .map(|(s, k)| self.factor(*k, s, absolute, &unit))
            .collect();
        let values = |areas: &[Option<f64>]| -> Vec<Cell> {
            areas
                .iter()
                .zip(&factors)
                .map(|(a, f)| f.and_then(|f| a.map(|a| a * f).ok_or("no_peak")))
                .collect()
        };
        let mut species: Vec<Species> = Vec::new();
        for h in hits {
            match species.iter_mut().find(|s| s.label == h.label) {
                Some(s) => {
                    s.features.push(h.feature);
                    h.names.iter().for_each(|n| push_new(&mut s.names, n));
                }
                None => species.push(Species {
                    label: h.label.clone(),
                    names: h.names.clone(),
                    features: vec![h.feature],
                    areas: vec![],
                    values: vec![],
                }),
            }
        }
        sortc::any_by(&mut species, |a, b| a.label.cmp(&b.label));
        for s in &mut species {
            s.areas = self
                .samples
                .iter()
                .map(|x| total(s.features.iter().map(|&f| area(self.t, f, x))))
                .collect();
            s.values = values(&s.areas);
        }
        let areas: Vec<_> = (0..self.samples.len())
            .map(|k| total(species.iter().map(|s| s.areas[k])))
            .collect();
        Class {
            name: name.into(),
            absolute,
            reason,
            unit,
            adduct,
            used,
            totals: values(&areas),
            areas,
            species,
        }
    }

    /// The adduct a class is summed on: the one of its standard when the table says it, else the one with the largest area.
    fn adduct(&self, class: &str, hits: &[&Hit]) -> String {
        let of_standard = self.samples.iter().find_map(|s| {
            let f = self.rows[self.standard(class, s)?]?;
            let a = self.t.lipid_annotations.iter();
            a.filter(|r| r.num("featureIndex") == Some(f as f64))
                .map(|r| super::norm_adduct(r.text("adduct")))
                .find(|a| !a.is_empty())
        });
        let mut sums: Vec<(String, f64)> = Vec::new();
        for h in hits {
            let v = self.samples.iter().map(|s| area(self.t, h.feature, s));
            let v = total(v).unwrap_or(0.0);
            match sums.iter_mut().find(|s| s.0 == h.adduct) {
                Some(s) => s.1 += v,
                None => sums.push((h.adduct.clone(), v)),
            }
        }
        if let Some(a) = of_standard.filter(|a| sums.iter().any(|s| s.0 == *a)) {
            return a;
        }
        sortc::any_by(&mut sums, |a, b| {
            b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0))
        });
        sums.into_iter().next().map_or(String::new(), |s| s.0)
    }
}

/// The feature of each standard. A sample or a repeated id the table cannot place is an error: guessing would give wrong numbers.
fn place(t: &Table, samples: &[String], list: &[Standard]) -> Result<Vec<Option<usize>>> {
    list.iter()
        .map(|s| {
            if !s.sample.is_empty() && !samples.contains(&s.sample) {
                return Err(bad(format!("no sample {} in the table", s.sample)));
            }
            if t.features.iter().filter(|f| f.id == s.id).count() > 1 {
                return Err(bad(format!("the table has more than one row {}", s.id)));
            }
            Ok(t.feature(&s.id))
        })
        .collect()
}

pub fn amounts(t: &Table, standards_csv: &[u8]) -> Result<Amounts> {
    let standards = standards::read(standards_csv)?;
    let mut samples: Vec<String> = Vec::new();
    t.samples.iter().for_each(|s| push_new(&mut samples, s));
    let rows = place(t, &samples, &standards)?;
    let of_standards: Vec<usize> = rows.iter().flatten().copied().collect();
    let (hits, mut excluded) = hits(t, &of_standards);
    let w = Work {
        t,
        samples: &samples,
        standards: &standards,
        rows: &rows,
    };
    let mut names: Vec<String> = Vec::new();
    hits.iter().for_each(|h| push_new(&mut names, &h.class));
    sortc::any_by(&mut names, |a, b| a.cmp(b));
    let mut classes = Vec::new();
    for name in &names {
        let all: Vec<&Hit> = hits.iter().filter(|h| h.class == *name).collect();
        let adduct = w.adduct(name, &all);
        let (own, other): (Vec<&Hit>, Vec<&Hit>) = all.iter().partition(|h| h.adduct == adduct);
        excluded.extend(other.iter().map(|h| Excluded {
            id: t.features[h.feature].id.clone(),
            name: h.label.clone(),
            reason: "other_adduct",
        }));
        classes.push(w.class(name, &own, adduct));
    }
    let mut warnings = Vec::new();
    let mut warn = |on: bool, key| {
        if on {
            warnings.push(key)
        }
    };
    warn(classes.is_empty(), "warn.lipid.noLipids");
    warn(rows.contains(&None), "warn.lipid.standardNotInTable");
    warn(classes.iter().any(|c| !c.absolute), "warn.lipid.relative");
    let lost = |c: &Class| {
        c.totals
            .iter()
            .zip(&c.areas)
            .any(|(v, a)| v.is_err() && a.is_some())
    };
    warn(classes.iter().any(lost), "warn.lipid.standardMissing");
    warn(!excluded.is_empty(), "warn.lipid.excluded");
    Ok(Amounts {
        samples,
        standards,
        classes,
        excluded,
        warnings,
    })
}

fn kind(c: &Class) -> &'static str {
    if c.absolute {
        "absolute"
    } else {
        "relative"
    }
}

/// `[..]` of the items, each written by `one`.
fn each<T>(o: &mut Out, items: &[T], mut one: impl FnMut(&mut Out, &T)) {
    o.raw("[");
    for (k, x) in items.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" });
        one(o, x);
    }
    o.raw("]");
}

/// One entry per sample, in the order of `samples`: the area, the value and why there is none.
fn values(o: &mut Out, areas: &[Option<f64>], cells: &[Cell]) {
    let pairs: Vec<_> = areas.iter().zip(cells).collect();
    each(o, &pairs, |o, (a, v)| {
        o.raw("{\"area\":").opt(**a);
        o.raw(",\"value\":").opt(v.ok()).raw(",\"reason\":");
        match v {
            Ok(_) => o.raw("null"),
            Err(why) => o.str(why),
        };
        o.raw("}");
    });
}

impl Amounts {
    fn class_json(&self, o: &mut Out, t: &Table, c: &Class) {
        o.raw("{\"class\":").str(&c.name);
        o.raw(",\"result\":").str(kind(c));
        o.raw(",\"why\":").str(c.reason);
        o.raw(",\"unit\":").str(&c.unit);
        o.raw(",\"adduct\":").str(&c.adduct);
        o.raw(",\"standards\":");
        each(o, &c.used, |o, k| {
            match k {
                Some(k) => o.str(&self.standards[*k].id),
                None => o.raw("null"),
            };
        });
        o.raw(",\"totals\":");
        values(o, &c.areas, &c.totals);
        o.raw(",\"lipids\":");
        each(o, &c.species, |o, s| {
            o.raw("{\"shorthand\":").str(&s.label);
            o.raw(",\"alternatives\":").strs(&s.names);
            let ids: Vec<String> = s
                .features
                .iter()
                .map(|&f| t.features[f].id.clone())
                .collect();
            o.raw(",\"rows\":").strs(&ids);
            o.raw(",\"values\":");
            values(o, &s.areas, &s.values);
            o.raw("}");
        });
        o.raw("}");
    }

    pub fn json(&self, t: &Table) -> String {
        let mut o = Out::default();
        o.raw("{\"schema\":\"lipid-amounts/1\",\"validation\":")
            .str(VALIDATION);
        o.raw(",\"not_checked\":");
        each(&mut o, &NOT_CHECKED, |o, k| {
            o.str(k);
        });
        o.raw(",\"samples\":").strs(&self.samples);
        o.raw(",\"standards\":");
        each(&mut o, &self.standards, |o, s| {
            o.raw("{\"id\":").str(&s.id);
            o.raw(",\"class\":").str(&s.class);
            o.raw(",\"used_for\":").strs(&s.used_for);
            o.raw(",\"conc\":").num(s.conc);
            o.raw(",\"unit\":").str(&s.unit);
            o.raw(",\"response_factor\":").num(s.response);
            o.raw(",\"dilution\":").num(s.dilution);
            o.raw(",\"sample\":").str(&s.sample);
            o.raw(",\"in_table\":").raw(if t.feature(&s.id).is_some() {
                "true}"
            } else {
                "false}"
            });
        });
        o.raw(",\"classes\":");
        each(&mut o, &self.classes, |o, c| self.class_json(o, t, c));
        o.raw(",\"excluded\":");
        each(&mut o, &self.excluded, |o, e| {
            o.raw("{\"id\":").str(&e.id);
            o.raw(",\"name\":").str(&e.name);
            o.raw(",\"reason\":").str(e.reason).raw("}");
        });
        o.raw(",\"warnings\":");
        each(&mut o, &self.warnings, |o, w| {
            o.str(w);
        });
        o.raw("}\n");
        o.0
    }

    /// One line per class or lipid and sample; the kind of result is on every line.
    pub fn csv(&self) -> String {
        let mut out =
            String::from("line,class,lipid,sample,result,value,unit,area,standard_id,why\n");
        let q = |s: &str| {
            let s = mzlab_core::csv_safe::safe_cell(s).into_owned();
            if s.contains([',', '"', '\n', '\r']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s
            }
        };
        let n = |v: Option<f64>| v.map_or(String::new(), |v| Out::default().num(v).0.clone());
        for c in &self.classes {
            let mut lines = |line: &str, lipid: &str, areas: &[Option<f64>], cells: &[Cell]| {
                for (k, sample) in self.samples.iter().enumerate() {
                    let id = c.used[k].map_or("", |s| &self.standards[s].id);
                    out += &format!(
                        "{line},{},{},{},{},{},{},{},{},{}\n",
                        q(&c.name),
                        q(lipid),
                        q(sample),
                        kind(c),
                        n(cells[k].ok()),
                        q(&c.unit),
                        n(areas[k]),
                        q(id),
                        cells[k].err().unwrap_or(c.reason)
                    );
                }
            };
            lines("class", "", &c.areas, &c.totals);
            for s in &c.species {
                lines("lipid", &s.label, &s.areas, &s.values);
            }
        }
        out
    }
}
