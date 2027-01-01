//! What the trials of a sweep found (`flow sweep`): the rows of their tables matched by m/z and retention time, how many trials have each feature and each
//! product, and the two tables and the document (`flowsweep/1`) that say it. It counts and never says which value is right.

use mzlab_core::flow::sweep::{Trial, Vary};
use mzlab_core::sortc;

/// A row of the table of a trial, as `flow results` gives it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Point {
    pub mz: f64,
    pub q3: Option<f64>,
    pub polarity: i8,
    pub rt: f64,
    pub name: String,
    pub role: String,
    pub formula: String,
    pub ms2: bool,
    /// The largest area over the files.
    pub area: Option<f64>,
}

impl Point {
    fn product(&self) -> bool {
        self.role == "product"
    }
}

/// How near two rows of two trials are to be one feature: ppm for high resolution, Da for unit resolution, and minutes.
#[derive(Debug, Clone, Copy)]
pub struct Near {
    pub ppm: f64,
    pub da: f64,
    pub rt: f64,
}

impl Default for Near {
    /// The tolerances of `meta.compare`.
    fn default() -> Self {
        Self {
            ppm: 5.0,
            da: 0.3,
            rt: 0.2,
        }
    }
}

/// A feature of the group: where it is and its row in each trial that has it.
struct Feature {
    mz: f64,
    q3: Option<f64>,
    polarity: i8,
    rt: f64,
    rows: Vec<Option<usize>>,
}

/// The tables of one group in every trial (None: the trial has no table for it), matched.
pub struct Compared<'a> {
    tables: &'a [Option<Vec<Point>>],
    features: Vec<Feature>,
}

/// The pairs (feature, row) of the features of the trials before and the table of the next one: the nearest first, each one used once.
fn pairs(known: &[Feature], table: &[Point], unit: bool, near: Near) -> Vec<(usize, usize)> {
    let mut order: Vec<usize> = (0..table.len()).collect();
    sortc::by(&mut order, |&a, &b| table[a].mz.total_cmp(&table[b].mz));
    let mut found: Vec<(f64, usize, usize)> = Vec::new();
    for (k, f) in known.iter().enumerate() {
        let tol = if unit {
            near.da
        } else {
            f.mz * near.ppm * 1e-6
        };
        let from = order.partition_point(|&i| table[i].mz < f.mz - tol);
        for &i in &order[from..] {
            let p = &table[i];
            if p.mz > f.mz + tol {
                break;
            }
            let drt = (p.rt - f.rt).abs();
            let same_q3 = match (p.q3, f.q3) {
                (Some(a), Some(b)) => (a - b).abs() <= near.da,
                (a, b) => a.is_none() && b.is_none(),
            };
            if drt <= near.rt && same_q3 && p.polarity == f.polarity {
                let (dm, dt) = ((p.mz - f.mz) / tol, drt / near.rt);
                found.push((dm * dm + dt * dt, k, i));
            }
        }
    }
    sortc::by(&mut found, |a, b| {
        a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2))
    });
    let (mut f_used, mut p_used) = (vec![false; known.len()], vec![false; table.len()]);
    found.retain(|&(_, k, i)| {
        let free = !f_used[k] && !p_used[i];
        if free {
            (f_used[k], p_used[i]) = (true, true);
        }
        free
    });
    found.into_iter().map(|(_, k, i)| (k, i)).collect()
}

/// Matches the tables of a group, in the order of the trials: a feature stays at the m/z and time of the first trial that has it.
pub fn compare(tables: &[Option<Vec<Point>>], unit: bool, near: Near) -> Compared<'_> {
    let mut features: Vec<Feature> = Vec::new();
    for (t, table) in tables.iter().enumerate() {
        let Some(table) = table else { continue };
        let mut taken = vec![false; table.len()];
        for (k, i) in pairs(&features, table, unit, near) {
            features[k].rows[t] = Some(i);
            taken[i] = true;
        }
        for (i, p) in table.iter().enumerate().filter(|(i, _)| !taken[*i]) {
            let mut rows = vec![None; tables.len()];
            rows[t] = Some(i);
            features.push(Feature {
                mz: p.mz,
                q3: p.q3,
                polarity: p.polarity,
                rt: p.rt,
                rows,
            });
        }
    }
    sortc::any_by(&mut features, |a, b| {
        a.mz.total_cmp(&b.mz).then(a.rt.total_cmp(&b.rt))
    });
    Compared { tables, features }
}

/// How many features there are, how many every trial has and how many only one has.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Shared {
    pub total: usize,
    pub in_all: usize,
    pub in_one: usize,
}

impl Compared<'_> {
    /// The rows of feature `f`, each with its trial.
    fn rows<'s>(&'s self, f: &'s Feature) -> impl Iterator<Item = (usize, &'s Point)> {
        let row = |(t, i): (usize, &Option<usize>)| Some((t, &self.tables[t].as_ref()?[(*i)?]));
        f.rows.iter().enumerate().filter_map(row)
    }

    /// How many trials have a table of this group.
    pub fn trials(&self) -> usize {
        self.tables.iter().flatten().count()
    }

    /// The trials that have feature `f`, or have it as a product.
    fn count(&self, f: &Feature, products: bool) -> usize {
        self.rows(f)
            .filter(|(_, p)| !products || p.product())
            .count()
    }

    pub fn shared(&self, products: bool) -> Shared {
        let counts = self.features.iter().map(|f| self.count(f, products));
        let counts: Vec<usize> = counts.filter(|n| *n > 0).collect();
        Shared {
            total: counts.len(),
            in_all: counts.iter().filter(|n| **n == self.trials()).count(),
            in_one: counts.iter().filter(|n| **n == 1).count(),
        }
    }

    /// How many features (or products) trial `t` has that no other trial has; 0 when it is the only one with a table.
    fn only(&self, t: usize, products: bool) -> usize {
        if self.trials() < 2 {
            return 0;
        }
        let alone = |f: &&Feature| {
            self.count(f, products) == 1
                && self
                    .rows(f)
                    .any(|(k, p)| k == t && (!products || p.product()))
        };
        self.features.iter().filter(alone).count()
    }

    /// The first trial before `t` with the same rows: the value changed nothing.
    fn same_as(&self, t: usize) -> Option<usize> {
        let mine = self.tables[t].as_ref()?;
        self.tables[..t]
            .iter()
            .position(|x| x.as_ref() == Some(mine))
    }

    /// One line per feature: where it is, what the first trial that knows calls it, how many trials have it, and its largest area in each one (empty: not
    /// found). With products also its role in each trial.
    pub fn csv(&self, trials: &[Trial]) -> String {
        let q3 = self.features.iter().any(|f| f.q3.is_some());
        let roles = self.shared(true).total > 0;
        let mut c = Csv::default();
        c.word("mz");
        if q3 {
            c.word("q3");
            c.word("polarity");
        }
        for h in ["rt", "name", "formula", "role", "found_in"] {
            c.word(h);
        }
        if roles {
            c.word("product_in");
        }
        let columns: &[&str] = if roles { &["area", "role"] } else { &["area"] };
        for what in columns {
            for t in trials {
                c.word(&format!("{what}:{}", t.id));
            }
        }
        c.end();
        for f in &self.features {
            c.num(Some(f.mz), 5);
            if q3 {
                c.num(f.q3, 5);
                c.word(match f.polarity {
                    1 => "positive",
                    -1 => "negative",
                    _ => "",
                });
            }
            c.num(Some(f.rt), 4);
            let first = |of: fn(&Point) -> &str| {
                let mut words = self.rows(f).map(|(_, p)| of(p));
                words.find(|s| !s.is_empty()).unwrap_or("").to_string()
            };
            c.word(&first(|p| &p.name));
            c.word(&first(|p| &p.formula));
            c.word(&first(|p| &p.role));
            c.num(Some(self.count(f, false) as f64), 0);
            if roles {
                c.num(Some(self.count(f, true) as f64), 0);
            }
            let row = |t: usize| self.rows(f).find(|(k, _)| *k == t).map(|(_, p)| p);
            for t in 0..trials.len() {
                c.num(row(t).and_then(|p| p.area), 1);
            }
            for t in 0..if roles { trials.len() } else { 0 } {
                c.word(row(t).map_or("", |p| &p.role));
            }
            c.end();
        }
        c.0
    }
}

/// What a trial did with one group.
#[derive(Debug, Clone, Default)]
pub struct Done {
    /// The state of the group in `flowbatch/1`.
    pub state: String,
    /// The first failure that is not about a file.
    pub error_key: String,
}

/// A group of the sweep in every trial.
pub struct Group {
    pub id: String,
    pub files: usize,
    /// The m/z of the tables have unit resolution.
    pub unit: bool,
    pub done: Vec<Done>,
    pub tables: Vec<Option<Vec<Point>>>,
}

/// A whole sweep.
pub struct Sweep<'a> {
    pub code: u8,
    pub one_at_a_time: bool,
    pub vary: &'a [Vary],
    pub trials: &'a [Trial],
    /// The exit code of each trial.
    pub codes: &'a [u8],
    pub groups: &'a [Group],
    /// Steps of all the trials, and how many of them are different.
    pub work: (usize, usize),
    pub near: Near,
}

#[path = "flow_sweep_write.rs"]
mod written;
use written::Csv;
pub use written::{compare_file, Written};

#[path = "flow_sweep_page.rs"]
mod page;
pub use page::{from_page, points_json};

/// The code of the sweep from the exit codes of its trials: a stop (9) first, then a file that cannot be written (6), a refused plan (3), a failure (1).
pub fn code_of(codes: &[u8]) -> u8 {
    let worst = [9, 6, 3, 1].into_iter().find(|c| codes.contains(c));
    worst.unwrap_or_else(|| codes.iter().copied().max().unwrap_or(0))
}

#[cfg(test)]
#[path = "flow_sweep_tests.rs"]
mod tests;
