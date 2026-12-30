//! `lipid-amounts/1` as JSON and as CSV: every result carries its kind, absolute or relative, and how it was tried.

use super::super::model::Table;
use super::{Amounts, Cell, Class};
use mzlab_core::json::Out;

/// What was tried and what is missing, in every answer.
const VALIDATION: &str = "synthetic mixture only";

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

fn numbers(o: &mut Out, v: &[Option<f64>]) {
    each(o, v, |o, x| {
        o.opt(*x);
    });
}

/// The stated uncertainty of the standard and the spread of the areas, one independent of the other; `None` with no repeated injection.
fn uncertainty(rsd: &[Option<f64>], spread: &[Option<f64>]) -> Vec<Option<f64>> {
    let pairs = rsd.iter().zip(spread);
    pairs
        .map(|(r, s)| s.map(|s| r.map_or(s, |r| libm::hypot(r, s))))
        .collect()
}

/// `,"repeat_rsd_percent":[..],"uncertainty_rsd_percent":[..]`
fn spreads(o: &mut Out, rsd: &[Option<f64>], spread: &[Option<f64>]) {
    o.raw(",\"repeat_rsd_percent\":");
    numbers(o, spread);
    o.raw(",\"uncertainty_rsd_percent\":");
    numbers(o, &uncertainty(rsd, spread));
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

/// What a line of the CSV shows beside its value.
#[derive(Default)]
struct Evidence<'a> {
    overlap: &'a [Option<f64>],
    corrected: &'a [Option<f64>],
    m0: Option<f64>,
    spread: &'a [Option<f64>],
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
        o.raw(",\"standard_rsd_percent\":");
        numbers(o, &c.rsd);
        spreads(o, &c.rsd, &c.spread);
        o.raw(",\"isotope_corrected\":");
        numbers(o, &c.corrected);
        o.raw(",\"chains\":");
        each(o, &c.chains, |o, (name, v)| {
            o.raw("{\"chain\":").str(name).raw(",\"values\":");
            numbers(o, v);
            o.raw("}");
        });
        o.raw(",\"chains_unresolved\":");
        numbers(o, &c.unresolved);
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
            o.raw(",\"m2_overlap_percent\":");
            numbers(o, &s.overlap);
            o.raw(",\"m0_share\":").opt(s.m0);
            o.raw(",\"isotope_corrected\":");
            numbers(o, &s.corrected);
            spreads(o, &c.rsd, &s.spread);
            o.raw("}");
        });
        o.raw("}");
    }

    pub fn json(&self, t: &Table) -> String {
        let mut o = Out::default();
        o.raw("{\"schema\":\"lipid-amounts/1\",\"validation\":")
            .str(VALIDATION);
        o.raw(",\"not_checked\":");
        each(&mut o, &self.not_checked(), |o, k| {
            o.str(k);
        });
        o.raw(",\"samples\":").strs(&self.samples);
        o.raw(",\"repeats\":");
        each(&mut o, &self.repeats, |o, (sample, at)| {
            let names: Vec<String> = at.iter().map(|&k| self.samples[k].clone()).collect();
            o.raw("{\"sample\":").str(sample);
            o.raw(",\"injections\":").strs(&names).raw("}");
        });
        o.raw(",\"standards\":");
        let lines: Vec<_> = self.standards.iter().zip(&self.of_standards).collect();
        each(&mut o, &lines, |o, (s, of)| {
            o.raw("{\"id\":").str(&s.id);
            o.raw(",\"composition\":").str(&of.0);
            o.raw(",\"m0_share\":").opt(of.1);
            o.raw(",\"class\":").str(&s.class);
            o.raw(",\"used_for\":").strs(&s.used_for);
            o.raw(",\"conc\":").num(s.conc);
            o.raw(",\"unit\":").str(&s.unit);
            o.raw(",\"response_factor\":").num(s.response);
            o.raw(",\"dilution\":").num(s.dilution);
            o.raw(",\"rsd_percent\":").opt(s.rsd);
            o.raw(",\"sample\":").str(&s.sample);
            let listed = t.feature(&s.id).is_some()
                || s.id.split('|').any(|i| t.feature(i.trim()).is_some());
            o.raw(",\"in_table\":")
                .raw(if listed { "true}" } else { "false}" });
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

    /// What no number of this answer covers.
    fn not_checked(&self) -> Vec<&'static str> {
        let lacking = |c: &Class| {
            let at = |k: usize| c.totals[k].is_ok() && c.corrected[k].is_none();
            c.unit != "area" && (0..self.samples.len()).any(at)
        };
        let corrected = |c: &Class| c.corrected.iter().any(Option::is_some);
        let mut out = Vec::new();
        if !self.classes.iter().any(corrected) || self.classes.iter().any(lacking) {
            out.push("isotope_fraction");
        }
        out.push("identity_evidence");
        if self.repeats.is_empty() {
            out.push("area_uncertainty");
        }
        out
    }

    /// One line per class or lipid and sample; the kind of result is on every line.
    pub fn csv(&self) -> String {
        let mut out = String::from(
            "line,class,lipid,sample,result,value,unit,area,standard_id,why,m2_overlap_percent,standard_rsd_percent,value_isotope_corrected,m0_share,repeat_rsd_percent,uncertainty_rsd_percent,validation\n",
        );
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
            let mut lines =
                |line: &str, lipid: &str, areas: &[Option<f64>], cells: &[Cell], of: Evidence| {
                    let uncertain = uncertainty(&c.rsd, of.spread);
                    let at = |v: &[Option<f64>], k: usize| n(v.get(k).copied().flatten());
                    for (k, sample) in self.samples.iter().enumerate() {
                        let id = c.used[k].map_or("", |s| &self.standards[s].id);
                        out += &format!(
                            "{line},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{VALIDATION}\n",
                            q(&c.name),
                            q(lipid),
                            q(sample),
                            kind(c),
                            n(cells[k].ok()),
                            q(&c.unit),
                            at(areas, k),
                            q(id),
                            cells[k].err().unwrap_or(c.reason),
                            at(of.overlap, k),
                            n(c.rsd[k]),
                            at(of.corrected, k),
                            n(of.m0),
                            at(of.spread, k),
                            at(&uncertain, k),
                        );
                    }
                };
            let total = Evidence {
                corrected: &c.corrected,
                spread: &c.spread,
                ..Evidence::default()
            };
            lines("class", "", &c.areas, &c.totals, total);
            for s in &c.species {
                let of = Evidence {
                    overlap: &s.overlap,
                    corrected: &s.corrected,
                    m0: s.m0,
                    spread: &s.spread,
                };
                lines("lipid", &s.label, &s.areas, &s.values, of);
            }
            let cells = |v: &[Option<f64>]| -> Vec<Cell> {
                v.iter().map(|v| v.ok_or("no_value")).collect()
            };
            for (name, v) in &c.chains {
                lines("chain", name, &[], &cells(v), Evidence::default());
            }
            if !c.unresolved.is_empty() {
                let none = Evidence::default();
                lines("chains_unresolved", "", &[], &cells(&c.unresolved), none);
            }
        }
        out
    }
}
