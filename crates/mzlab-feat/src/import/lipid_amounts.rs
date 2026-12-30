//! `lipid-amounts/1`: the lipids of an imported table against internal standards, one per class, with the totals of each class (#8895, first part).
//! A result is absolute only with a standard of the same class in a unit mzLab knows; everything else says relative and why. A signal is counted once: rows
//! are features, a class is summed on one adduct, and a feature whose names belong to different classes stays out. Isotope overlap and chains are
//! reported beside the values (`extra`), so are the isotope share (`isotope`) and the spread of repeated injections (`repeats`). No value is changed by them.
//! Not done here: fragment evidence.

use super::lipid_standards::{self as standards, bad, Standard};
use super::model::{Rec, Table, V};
use crate::sortc;
use mzlab_core::error::Result;
use mzlab_core::samples::conc_in;

mod extra;
pub(super) mod isotope;
mod repeats;
mod text;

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
    /// Percent of the area that can be the M+2 of the lipid with one more double bond.
    overlap: Vec<Option<f64>>,
    /// Share of the molecules with no heavy isotope, from class and sum composition.
    m0: Option<f64>,
    /// The values with that share of lipid and standard taken into account.
    corrected: Vec<Option<f64>>,
    /// Relative standard deviation of the values over the injections of one sample, percent.
    spread: Vec<Option<f64>>,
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
    /// The stated relative uncertainty of the standard used in each sample, percent.
    rsd: Vec<Option<f64>>,
    /// `corrected` and `spread` of the totals.
    corrected: Vec<Option<f64>>,
    spread: Vec<Option<f64>>,
    chains: Vec<(String, Vec<Option<f64>>)>,
    unresolved: Vec<Option<f64>>,
}

pub struct Amounts {
    samples: Vec<String>,
    standards: Vec<Standard>,
    classes: Vec<Class>,
    /// The composition used for each line of the standards, and its share of molecules with no heavy isotope.
    of_standards: Vec<(String, Option<f64>)>,
    /// The samples the table says are injections of one sample.
    repeats: repeats::Groups,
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

/// A corrected total only when every lipid summed is corrected: a part would look like a loss.
fn corrected_totals(species: &[Species], samples: usize) -> Vec<Option<f64>> {
    (0..samples)
        .map(|k| {
            let summed = species.iter().filter(|s| s.values[k].is_ok());
            let parts: Vec<_> = summed.map(|s| s.corrected[k]).collect();
            total(parts.iter().copied()).filter(|_| !parts.contains(&None))
        })
        .collect()
}

/// The area of a standard in a sample, over its rows: all of them, else no value (a partial sum would read as more lipid).
fn standard_area(t: &Table, rows: &[usize], sample: &str) -> Cell {
    let areas: Vec<_> = rows.iter().map(|&f| area(t, f, sample)).collect();
    match total(areas.iter().copied()) {
        None => Err("standard_not_found_in_the_sample"),
        Some(_) if areas.contains(&None) => Err("standard_row_missing"),
        Some(sum) => Ok(sum),
    }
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
    /// The features of each line of the standards, none when the table has no row of it.
    rows: &'a [Vec<usize>],
    of_standards: &'a [(String, Option<f64>)],
    repeats: &'a repeats::Groups,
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
        if lines.iter().all(|&k| self.rows[k].is_empty()) {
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
        let std_area = standard_area(self.t, &self.rows[k], sample)?;
        let conc = if absolute {
            conc_in(s.conc, &s.unit, unit).ok_or("unit_not_convertible")?
        } else {
            1.0
        };
        Ok(conc * s.dilution / s.response / std_area)
    }

    /// The spread of the injections and the value corrected for the share of the monoisotopic peak.
    fn evidence(&self, s: &mut Species, used: &[Option<usize>], unit: &str) {
        s.spread = repeats::spread(self.repeats, &s.values);
        s.m0 = isotope::m0_share(&s.label);
        // An area alone is compared with nothing, so there is nothing to correct.
        s.corrected = s
            .values
            .iter()
            .zip(used)
            .map(|(v, k)| {
                let standard = self.of_standards[(*k)?].1?;
                (unit != "area").then_some(v.ok()? * standard / s.m0?)
            })
            .collect();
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
                    overlap: vec![],
                    m0: None,
                    corrected: vec![],
                    spread: vec![],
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
            self.evidence(s, &used, &unit);
        }
        extra::overlap(self.t, self.samples, name, &mut species);
        let areas: Vec<_> = (0..self.samples.len())
            .map(|k| total(species.iter().map(|s| s.areas[k])))
            .collect();
        let rsd = used
            .iter()
            .map(|k| k.and_then(|k| self.standards[k].rsd))
            .collect();
        let totals = values(&areas);
        let corrected = corrected_totals(&species, self.samples.len());
        let spread = repeats::spread(self.repeats, &totals);
        let mut class = Class {
            name: name.into(),
            absolute,
            reason,
            unit,
            adduct,
            used,
            totals,
            corrected,
            spread,
            areas,
            species,
            rsd,
            chains: vec![],
            unresolved: vec![],
        };
        extra::chains(&mut class);
        class
    }

    /// The adduct a class is summed on: the one of its standard when the table says it, else the one with the largest area.
    fn adduct(&self, class: &str, hits: &[&Hit]) -> String {
        let of_standard = self.samples.iter().find_map(|s| {
            let rows = &self.rows[self.standard(class, s)?];
            let a = self.t.lipid_annotations.iter();
            a.filter(|r| {
                rows.iter()
                    .any(|&f| r.num("featureIndex") == Some(f as f64))
            })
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

/// The features of each standard. A sample or a repeated id the table cannot place is an error: guessing would give wrong numbers.
fn place(t: &Table, samples: &[String], list: &[Standard]) -> Result<Vec<Vec<usize>>> {
    list.iter()
        .map(|s| {
            if !s.sample.is_empty() && !samples.contains(&s.sample) {
                return Err(bad(format!("no sample {} in the table", s.sample)));
            }
            // `|` separates rows, unless the table has a row with that very id.
            let ids: Vec<&str> = match t.feature(&s.id) {
                Some(_) => vec![&s.id],
                None => {
                    s.id.split('|')
                        .map(str::trim)
                        .filter(|i| !i.is_empty())
                        .collect()
                }
            };
            let (mut found, mut lost) = (Vec::new(), "");
            for id in ids {
                if t.features.iter().filter(|f| f.id == id).count() > 1 {
                    return Err(bad(format!("the table has more than one row {id}")));
                }
                match t.feature(id) {
                    Some(f) if found.contains(&f) => {
                        return Err(bad(format!("row {id} is written twice in {}", s.id)));
                    }
                    Some(f) => found.push(f),
                    None => lost = id,
                }
            }
            if !found.is_empty() && !lost.is_empty() {
                return Err(bad(format!("no row {lost} in the table")));
            }
            Ok(found)
        })
        .collect()
}

/// The composition of each standard: the one the file states, else the one the table gives to its rows.
fn compositions(t: &Table, list: &[Standard], rows: &[Vec<usize>]) -> Vec<(String, Option<f64>)> {
    list.iter()
        .zip(rows)
        .map(|(s, rows)| {
            let named = || {
                let all = t.lipid_annotations.iter().filter(|r| {
                    rows.iter()
                        .any(|&f| r.num("featureIndex") == Some(f as f64))
                        && r.text("lipidClass") == s.class
                });
                all.map(|r| r.text("shorthand"))
                    .find(|n| isotope::formula(n).is_some())
                    .map(String::from)
            };
            let stated = Some(s.composition.clone()).filter(|c| !c.is_empty());
            let composition = stated.or_else(named).unwrap_or_default();
            let share = isotope::m0_share(&composition);
            (composition, share)
        })
        .collect()
}

pub fn amounts(t: &Table, standards_csv: &[u8]) -> Result<Amounts> {
    let standards = standards::read(standards_csv)?;
    let mut samples: Vec<String> = Vec::new();
    t.samples.iter().for_each(|s| push_new(&mut samples, s));
    let rows = place(t, &samples, &standards)?;
    let standard_rows: Vec<usize> = rows.iter().flatten().copied().collect();
    let (hits, mut excluded) = hits(t, &standard_rows);
    let of_standards = compositions(t, &standards, &rows);
    let repeats = repeats::groups(t, &samples);
    let w = Work {
        t,
        samples: &samples,
        standards: &standards,
        rows: &rows,
        of_standards: &of_standards,
        repeats: &repeats,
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
    warn(
        rows.iter().any(Vec::is_empty),
        "warn.lipid.standardNotInTable",
    );
    warn(classes.iter().any(|c| !c.absolute), "warn.lipid.relative");
    let lost = |c: &Class| {
        c.totals
            .iter()
            .zip(&c.areas)
            .any(|(v, a)| v.is_err() && a.is_some())
    };
    warn(classes.iter().any(lost), "warn.lipid.standardMissing");
    warn(!excluded.is_empty(), "warn.lipid.excluded");
    let overlapped = |s: &Species| s.overlap.iter().flatten().any(|&p| p >= 5.0);
    let any = classes.iter().any(|c| c.species.iter().any(overlapped));
    warn(any, "warn.lipid.isotopeOverlap");
    let twice = |c: &Class| extra::same_place(t, &c.species);
    warn(classes.iter().any(twice), "warn.lipid.sameSignal");
    Ok(Amounts {
        samples,
        standards,
        classes,
        of_standards,
        repeats,
        excluded,
        warnings,
    })
}
