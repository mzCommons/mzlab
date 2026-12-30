//! `lipid-amounts/1` as JSON and as CSV: every result carries its kind, absolute or relative, and how it was tried.

use super::super::model::Table;
use super::{Amounts, Cell, Class};
use mzlab_core::json::Out;

/// What was tried and what is missing, in every answer.
const VALIDATION: &str = "synthetic mixture only";
const NOT_CHECKED: [&str; 3] = ["isotope_fraction", "identity_evidence", "area_uncertainty"];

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
        o.raw(",\"standard_rsd_percent\":");
        numbers(o, &c.rsd);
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
            o.raw(",\"rsd_percent\":").opt(s.rsd);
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
        let mut out = String::from(
            "line,class,lipid,sample,result,value,unit,area,standard_id,why,m2_overlap_percent,standard_rsd_percent,validation\n",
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
            let mut lines = |line: &str,
                             lipid: &str,
                             areas: &[Option<f64>],
                             cells: &[Cell],
                             overlap: &[Option<f64>]| {
                for (k, sample) in self.samples.iter().enumerate() {
                    let id = c.used[k].map_or("", |s| &self.standards[s].id);
                    out += &format!(
                        "{line},{},{},{},{},{},{},{},{},{},{},{},{VALIDATION}\n",
                        q(&c.name),
                        q(lipid),
                        q(sample),
                        kind(c),
                        n(cells[k].ok()),
                        q(&c.unit),
                        n(areas.get(k).copied().flatten()),
                        q(id),
                        cells[k].err().unwrap_or(c.reason),
                        n(overlap.get(k).copied().flatten()),
                        n(c.rsd[k]),
                    );
                }
            };
            lines("class", "", &c.areas, &c.totals, &[]);
            for s in &c.species {
                lines("lipid", &s.label, &s.areas, &s.values, &s.overlap);
            }
            let cells = |v: &[Option<f64>]| -> Vec<Cell> {
                v.iter().map(|v| v.ok_or("no_value")).collect()
            };
            for (name, v) in &c.chains {
                lines("chain", name, &[], &cells(v), &[]);
            }
            if !c.unresolved.is_empty() {
                lines("chains_unresolved", "", &[], &cells(&c.unresolved), &[]);
            }
        }
        out
    }
}
