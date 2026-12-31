//! The answer of a sweep (`flow_sweep.rs`): the document `flowsweep/1`, its text form and the two tables.

use std::fmt::Write;

use mzlab_core::csv_safe::text_cell;
use mzlab_core::flow::sweep::{Trial, AUTO};
use mzlab_core::json::{round, Out};

use super::{compare, Compared, Group, Point, Shared, Sweep};
use crate::export_write::write_quoted;

/// The lines of a CSV (RFC 4180, comma), written cell by cell.
#[derive(Default)]
pub(super) struct Csv(pub(super) String, bool);

impl Csv {
    pub(super) fn next(&mut self) {
        if std::mem::replace(&mut self.1, true) {
            self.0.push(',');
        }
    }
    pub(super) fn word(&mut self, s: &str) {
        self.next();
        write_quoted(&mut self.0, &text_cell(s), ',');
    }
    pub(super) fn num(&mut self, v: Option<f64>, digits: usize) {
        self.next();
        if let Some(v) = v.filter(|v| v.is_finite()) {
            let _ = write!(self.0, "{}", round(v, digits) + 0.0);
        }
    }
    pub(super) fn end(&mut self) {
        self.0.push('\n');
        self.1 = false;
    }
}

/// What a trial has of a group with a table.
struct Tally {
    features: usize,
    products: usize,
    named: usize,
    ms2: usize,
    only: usize,
    only_products: usize,
}

fn tally(c: &Compared, t: usize) -> Option<Tally> {
    let rows = c.tables[t].as_ref()?;
    let count = |keep: fn(&Point) -> bool| rows.iter().filter(|p| keep(p)).count();
    Some(Tally {
        features: rows.len(),
        products: count(Point::product),
        named: count(|p| !p.name.is_empty()),
        ms2: count(|p| p.ms2),
        only: c.only(t, false),
        only_products: c.only(t, true),
    })
}

fn sep(o: &mut Out, k: usize) {
    o.raw(if k > 0 { "," } else { "" });
}

fn shared_json(o: &mut Out, key: &str, s: Shared) {
    o.raw(",\"")
        .raw(key)
        .raw("\":{\"total\":")
        .int(s.total as i64);
    o.raw(",\"in_all\":").int(s.in_all as i64);
    o.raw(",\"in_one\":").int(s.in_one as i64).raw("}");
}

/// The file of the comparison of group `id`, under the folder of the sweep.
pub fn compare_file(id: &str) -> String {
    format!("compare/{id}.csv")
}

/// What `finish` makes: the document and the tables beside it (path under the folder of the sweep, text).
pub struct Written {
    pub json: String,
    pub text: String,
    pub files: Vec<(String, String)>,
}

impl Sweep<'_> {
    /// The document `flowsweep/1`, its text form, `sweep.csv` and one `compare/<group>.csv` for each group with a table.
    pub fn finish(&self) -> Written {
        let made = |g: &Group| g.tables.iter().any(Option::is_some);
        let compared: Vec<Compared> = self
            .groups
            .iter()
            .map(|g| compare(&g.tables, g.unit, self.near))
            .collect();
        let mut files = Vec::new();
        if self.groups.iter().any(made) {
            files.push(("sweep.csv".into(), self.summary(&compared)));
        }
        for (g, c) in self.groups.iter().zip(&compared).filter(|(g, _)| made(g)) {
            files.push((compare_file(&g.id), c.csv(self.trials)));
        }
        Written {
            json: self.json(&compared),
            text: self.text(&compared),
            files,
        }
    }

    fn json(&self, compared: &[Compared]) -> String {
        let mut o = Out::default();
        o.raw("{\"schema\":\"flowsweep/1\",\"code\":")
            .int(i64::from(self.code));
        o.raw(",\"mode\":").str(if self.one_at_a_time {
            "one_at_a_time"
        } else {
            "grid"
        });
        o.raw(",\"vary\":[");
        for (k, v) in self.vary.iter().enumerate() {
            sep(&mut o, k);
            o.raw("{\"param\":").str(&v.param).raw(",\"values\":[");
            for (i, x) in v.values.iter().enumerate() {
                sep(&mut o, i);
                o.str(x.as_deref().unwrap_or(AUTO));
            }
            o.raw("]}");
        }
        o.raw("],\"steps\":{\"total\":").int(self.work.0 as i64);
        o.raw(",\"different\":").int(self.work.1 as i64);
        o.raw("},\"match\":{\"ppm\":").num(self.near.ppm);
        o.raw(",\"da\":").num(self.near.da);
        o.raw(",\"rt_min\":").num(self.near.rt);
        o.raw("},\"groups\":[");
        for (k, (g, c)) in self.groups.iter().zip(compared).enumerate() {
            sep(&mut o, k);
            o.raw("{\"group\":").str(&g.id);
            o.raw(",\"files\":").int(g.files as i64);
            o.raw(",\"tables\":").int(c.trials() as i64);
            shared_json(&mut o, "features", c.shared(false));
            shared_json(&mut o, "products", c.shared(true));
            o.raw(",\"compare\":");
            if c.trials() > 0 {
                o.str(&compare_file(&g.id));
            } else {
                o.raw("null");
            }
            o.raw("}");
        }
        o.raw("],\"trials\":[");
        for (t, trial) in self.trials.iter().enumerate() {
            sep(&mut o, t);
            self.trial_json(&mut o, t, trial, compared);
        }
        o.raw("]}\n");
        o.0
    }

    fn trial_json(&self, o: &mut Out, t: usize, trial: &Trial, compared: &[Compared]) {
        o.raw("{\"trial\":").str(&trial.id);
        o.raw(",\"code\":").int(i64::from(self.codes[t]));
        o.raw(",\"values\":{");
        for (i, (v, x)) in self.vary.iter().zip(&trial.values).enumerate() {
            sep(o, i);
            o.str(&v.param).raw(":").str(x.as_deref().unwrap_or(AUTO));
        }
        o.raw("},\"groups\":[");
        for (i, (g, c)) in self.groups.iter().zip(compared).enumerate() {
            sep(o, i);
            let d = &g.done[t];
            o.raw("{\"group\":").str(&g.id);
            o.raw(",\"state\":").str(&d.state);
            if !d.error_key.is_empty() {
                o.raw(",\"error_key\":").str(&d.error_key);
            }
            o.raw(",\"run\":")
                .str(&format!("{}/{}/run", trial.id, g.id));
            if let Some(n) = tally(c, t) {
                for (key, n) in [
                    ("features", n.features),
                    ("products", n.products),
                    ("named", n.named),
                    ("ms2", n.ms2),
                    ("only_here", n.only),
                    ("products_only_here", n.only_products),
                ] {
                    o.raw(",\"").raw(key).raw("\":").int(n as i64);
                }
                if let Some(k) = c.same_as(t) {
                    o.raw(",\"same_as\":").str(&self.trials[k].id);
                }
            }
            o.raw("}");
        }
        o.raw("]}");
    }

    /// `sweep.csv`: one line per trial and group.
    fn summary(&self, compared: &[Compared]) -> String {
        let mut c = Csv::default();
        c.word("trial");
        self.vary.iter().for_each(|v| c.word(&v.param));
        for h in [
            "group",
            "state",
            "features",
            "products",
            "named",
            "ms2",
            "only_here",
            "products_only_here",
        ] {
            c.word(h);
        }
        c.end();
        for (t, trial) in self.trials.iter().enumerate() {
            for (g, m) in self.groups.iter().zip(compared) {
                c.word(&trial.id);
                for v in &trial.values {
                    match v.as_deref().map(|v| (v, v.parse::<f64>())) {
                        Some((_, Ok(n))) if n.is_finite() => c.num(Some(n), 12),
                        v => c.word(v.map_or(AUTO, |v| v.0)),
                    }
                }
                c.word(&g.id);
                c.word(&g.done[t].state);
                let n = tally(m, t);
                let n = n.map(|n| {
                    [
                        n.features,
                        n.products,
                        n.named,
                        n.ms2,
                        n.only,
                        n.only_products,
                    ]
                });
                for k in 0..6 {
                    c.num(n.map(|n| n[k] as f64), 0);
                }
                c.end();
            }
        }
        c.0
    }

    /// The same for a person: one block per group, one line per trial.
    fn text(&self, compared: &[Compared]) -> String {
        let (total, different) = self.work;
        let mut s = format!(
            "{} trials, {total} steps, {different} different\n",
            self.trials.len()
        );
        let wide = self.trials.iter().map(|t| t.id.len()).max().unwrap_or(0);
        for (g, c) in self.groups.iter().zip(compared) {
            let _ = writeln!(s, "{}  {} files", g.id, g.files);
            for (t, trial) in self.trials.iter().enumerate() {
                let _ = write!(s, "  {:wide$}  {}", trial.id, g.done[t].state);
                if let Some(n) = tally(c, t) {
                    let _ = write!(s, "  {} features, {} only here", n.features, n.only);
                    if c.shared(true).total > 0 {
                        let (n, only) = (n.products, n.only_products);
                        let _ = write!(s, "; {n} products, {only} only here");
                    }
                }
                if let Some(k) = c.same_as(t) {
                    let _ = write!(s, "  (as {})", self.trials[k].id);
                }
                if !g.done[t].error_key.is_empty() {
                    let _ = write!(s, "  {}", g.done[t].error_key);
                }
                s.push('\n');
            }
            for (what, n) in [("features", c.shared(false)), ("products", c.shared(true))] {
                if n.total > 0 {
                    let (all, one) = (n.in_all, n.in_one);
                    let _ = writeln!(
                        s,
                        "  {what}: {} in all, {all} in every trial, {one} in one",
                        n.total
                    );
                }
            }
        }
        s
    }
}
