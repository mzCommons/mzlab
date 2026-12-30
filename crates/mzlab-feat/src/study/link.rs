//! Associations between two tables: Spearman over the shared samples, with the chosen factors (batch of each table, group, subject) removed from the
//! ranks by least squares, Benjamini-Hochberg over every test of the study, and the same count after shuffling one table inside the levels of the factors.

use std::collections::HashMap;

use super::bad;
use super::join::Joined;
use crate::stat::{benjamini_hochberg, t_two_sided};
use mzlab_core::error::Result;

/// The most tests of one study, and of the study times its shuffles.
const MAX_TESTS: usize = 2_000_000;
const MAX_WORK: usize = 40_000_000;
/// The most lines listed: all with q <= alpha come first.
const MAX_ROWS: usize = 5_000;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Factors {
    pub batch: bool,
    pub group: bool,
    pub subject: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkOpts {
    pub adjust: Factors,
    pub alpha: f64,
    pub min_samples: usize,
    pub permutations: usize,
    pub seed: u64,
}

impl Default for LinkOpts {
    fn default() -> Self {
        LinkOpts {
            adjust: Factors {
                batch: true,
                ..Factors::default()
            },
            alpha: 0.05,
            min_samples: 8,
            permutations: 20,
            seed: 1,
        }
    }
}

impl LinkOpts {
    /// `adjust=batch,group&alpha=0.05&min=8&permutations=20&seed=1`; an empty text is the default, `adjust=none` removes nothing.
    pub fn parse(text: &str) -> Result<LinkOpts> {
        let mut o = LinkOpts::default();
        let wrong = |p: &str| bad("err.study.input", format!("{p} is not an option"));
        for part in text.split('&').filter(|p| !p.is_empty()) {
            let (k, v) = part.split_once('=').ok_or_else(|| wrong(part))?;
            match k {
                "adjust" => {
                    o.adjust = Factors::default();
                    for f in v.split(',') {
                        match f {
                            "batch" => o.adjust.batch = true,
                            "group" => o.adjust.group = true,
                            "subject" => o.adjust.subject = true,
                            "none" | "" => {}
                            _ => return Err(wrong(part)),
                        }
                    }
                }
                "alpha" => o.alpha = v.parse().map_err(|_| wrong(part))?,
                "min" => o.min_samples = v.parse().map_err(|_| wrong(part))?,
                "permutations" => o.permutations = v.parse().map_err(|_| wrong(part))?,
                "seed" => o.seed = v.parse().map_err(|_| wrong(part))?,
                _ => return Err(wrong(part)),
            }
        }
        if !(o.alpha > 0.0 && o.alpha < 1.0) || o.min_samples < 4 || o.permutations > 1000 {
            return Err(bad(
                "err.study.input",
                "alpha is between 0 and 1, min is at least 4, permutations at most 1000",
            ));
        }
        Ok(o)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Link {
    pub a: (usize, usize),
    pub b: (usize, usize),
    pub n: usize,
    pub r: f64,
    pub p: f64,
    pub q: f64,
}

#[derive(Debug, Clone)]
pub struct Links {
    pub opts: LinkOpts,
    pub tests: usize,
    /// Feature pairs not tested: too few shared samples, nothing left after the factors, or a constant.
    pub not_tested: usize,
    /// Features left out because their values are in two units.
    pub mixed_units: usize,
    pub found: usize,
    pub rows: Vec<Link>,
    /// Tests with q <= alpha in each shuffled copy.
    pub shuffled: Vec<usize>,
    /// Samples that a shuffle can move: with few, the control says little.
    pub movable: usize,
}

/// An orthonormal basis of the constant and the dummies of the factors over a set of samples.
struct Basis(Vec<Vec<f64>>);

impl Basis {
    fn new(levels: &[Vec<usize>], n: usize) -> Basis {
        let mut q: Vec<Vec<f64>> = vec![vec![1.0 / libm::sqrt(n as f64); n]];
        for factor in levels {
            let top = factor.iter().copied().max().map_or(0, |m| m + 1);
            for level in 0..top {
                let mut v: Vec<f64> = factor
                    .iter()
                    .map(|&l| f64::from(u8::from(l == level)))
                    .collect();
                remove(&mut v, &q);
                let norm = libm::sqrt(dot(&v, &v));
                if norm > 1e-8 {
                    v.iter_mut().for_each(|x| *x /= norm);
                    q.push(v);
                }
            }
        }
        Basis(q)
    }
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn remove(v: &mut [f64], q: &[Vec<f64>]) {
    for e in q {
        let k = dot(v, e);
        v.iter_mut().zip(e).for_each(|(x, y)| *x -= k * y);
    }
}

/// Ranks, ties averaged.
fn ranks(x: &[f64]) -> Vec<f64> {
    let mut idx: Vec<usize> = (0..x.len()).collect();
    crate::sortc::by(&mut idx, |&a, &b| x[a].total_cmp(&x[b]));
    let mut out = vec![0.0; x.len()];
    let mut i = 0;
    while i < idx.len() {
        let mut j = i + 1;
        while j < idx.len() && x[idx[j]] == x[idx[i]] {
            j += 1;
        }
        let rank = (i + j + 1) as f64 / 2.0;
        idx[i..j].iter().for_each(|&k| out[k] = rank);
        i = j;
    }
    out
}

/// The residual of the ranks on the basis, scaled to length 1; `None` when nothing is left.
fn residual(x: &[f64], basis: &Basis) -> Option<Vec<f64>> {
    let mut v = ranks(x);
    let before = libm::sqrt(dot(&v, &v));
    remove(&mut v, &basis.0);
    let norm = libm::sqrt(dot(&v, &v));
    (norm > 1e-9 * before).then(|| {
        v.iter_mut().for_each(|x| *x /= norm);
        v
    })
}

/// The level of each sample for each factor of one pair of tables.
fn factors(j: &Joined, a: usize, b: usize, adjust: Factors) -> Vec<Vec<usize>> {
    let mut names: Vec<Vec<&str>> = Vec::new();
    let of = |f: &dyn Fn(&super::join::Sample) -> &str| j.samples.iter().map(f).collect::<Vec<_>>();
    if adjust.batch {
        names.push(j.samples.iter().map(|s| s.batch[a].as_str()).collect());
        names.push(j.samples.iter().map(|s| s.batch[b].as_str()).collect());
    }
    if adjust.group {
        names.push(of(&|s| s.group.as_str()));
    }
    if adjust.subject {
        names.push(of(&|s| s.subject.as_str()));
    }
    names
        .into_iter()
        .map(|column| {
            let mut seen: HashMap<&str, usize> = HashMap::new();
            column
                .into_iter()
                .map(|v| {
                    let next = seen.len();
                    *seen.entry(v).or_insert(next)
                })
                .collect()
        })
        .collect()
}

/// splitmix64 and Fisher-Yates: the same shuffles on every platform.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n as u64) as usize
    }
}

/// For each sample, the sample whose values of table B it gets: shuffled among the samples of the same levels that B measures.
fn shuffle(has: &[bool], levels: &[Vec<usize>], rng: &mut Rng) -> Vec<usize> {
    let mut strata: std::collections::BTreeMap<Vec<usize>, Vec<usize>> = Default::default();
    for i in (0..has.len()).filter(|&i| has[i]) {
        strata
            .entry(levels.iter().map(|f| f[i]).collect())
            .or_default()
            .push(i);
    }
    let mut from: Vec<usize> = (0..has.len()).collect();
    for members in strata.values() {
        let mut to = members.clone();
        for k in (1..to.len()).rev() {
            to.swap(k, rng.below(k + 1));
        }
        members.iter().zip(to).for_each(|(&i, j)| from[i] = j);
    }
    from
}

/// The p-value of every testable feature pair of two tables, B read through `from`.
struct Pair<'a> {
    j: &'a Joined,
    a: usize,
    b: usize,
    levels: Vec<Vec<usize>>,
    min: usize,
}

impl Pair<'_> {
    fn tests(&self, from: &[usize], mut each: impl FnMut(usize, usize, usize, f64, f64)) -> usize {
        let (fa, fb) = (
            &self.j.layers[self.a].features,
            &self.j.layers[self.b].features,
        );
        let mut bases: HashMap<Vec<usize>, Basis> = HashMap::new();
        let mut skipped = 0;
        for (x, one) in fa.iter().enumerate().filter(|f| f.1.unit != "mixed") {
            // the residual of this feature of A on each set of shared samples met
            let mut done: HashMap<Vec<usize>, Option<Vec<f64>>> = HashMap::new();
            for (y, two) in fb.iter().enumerate().filter(|f| f.1.unit != "mixed") {
                let shared: Vec<usize> = (0..from.len())
                    .filter(|&i| one.values[i].is_some() && two.values[from[i]].is_some())
                    .collect();
                if shared.len() < self.min {
                    skipped += 1;
                    continue;
                }
                let basis = bases.entry(shared.clone()).or_insert_with(|| {
                    let levels: Vec<Vec<usize>> = self
                        .levels
                        .iter()
                        .map(|f| shared.iter().map(|&i| f[i]).collect())
                        .collect();
                    Basis::new(&levels, shared.len())
                });
                let df = shared.len() as isize - basis.0.len() as isize - 1;
                let u = done.entry(shared.clone()).or_insert_with(|| {
                    let v: Vec<f64> = shared.iter().filter_map(|&i| one.values[i]).collect();
                    residual(&v, basis)
                });
                let w: Vec<f64> = shared.iter().filter_map(|&i| two.values[from[i]]).collect();
                let (Some(u), Some(w), true) = (u.as_ref(), residual(&w, basis), df >= 2) else {
                    skipped += 1;
                    continue;
                };
                let r = dot(u, &w).clamp(-1.0, 1.0);
                let rest = 1.0 - r * r;
                let p = if rest <= 1e-12 {
                    0.0
                } else {
                    t_two_sided(r * libm::sqrt(df as f64 / rest), df as f64)
                };
                each(x, y, shared.len(), r, p);
            }
        }
        skipped
    }
}

/// The tests with q <= alpha in each shuffled copy; fewer copies when the study is large.
fn shuffled(pairs: &[Pair], o: &LinkOpts, planned: usize, tests: usize) -> Vec<usize> {
    let permutations = o.permutations.min(MAX_WORK / planned.max(1));
    let mut rng = Rng(o.seed);
    (0..permutations)
        .map(|_| {
            let mut ps = Vec::with_capacity(tests);
            for pair in pairs {
                let from = shuffle(&pair.j.layers[pair.b].has, &pair.levels, &mut rng);
                pair.tests(&from, |_, _, _, _, p| ps.push(p));
            }
            let q = benjamini_hochberg(&ps);
            q.iter().filter(|&&q| q <= o.alpha).count()
        })
        .collect()
}

/// The samples that a shuffle can move, in the pair of tables where they are fewest.
fn movable(pairs: &[Pair]) -> usize {
    pairs
        .iter()
        .map(|p| {
            let has = &p.j.layers[p.b].has;
            let key = |i: usize| p.levels.iter().map(|f| f[i]).collect::<Vec<_>>();
            let alike = |i: usize| (0..has.len()).any(|k| k != i && has[k] && key(k) == key(i));
            (0..has.len()).filter(|&i| has[i] && alike(i)).count()
        })
        .min()
        .unwrap_or(0)
}

pub fn links(j: &Joined, o: &LinkOpts) -> Result<Links> {
    if j.layers.len() < 2 {
        return Err(bad("err.study.layer", "associations need two tables"));
    }
    let count = |l: usize| {
        j.layers[l]
            .features
            .iter()
            .filter(|f| f.unit != "mixed")
            .count()
    };
    let mut pairs = Vec::new();
    for a in 0..j.layers.len() {
        for b in a + 1..j.layers.len() {
            pairs.push(Pair {
                j,
                a,
                b,
                levels: factors(j, a, b, o.adjust),
                min: o.min_samples,
            });
        }
    }
    let planned: usize = pairs
        .iter()
        .map(|p| count(p.a).saturating_mul(count(p.b)))
        .sum();
    if planned > MAX_TESTS {
        return Err(bad(
            "err.study.tooMany",
            format!("{planned} feature pairs, at most {MAX_TESTS}: filter the tables first"),
        ));
    }
    let same: Vec<usize> = (0..j.samples.len()).collect();
    let mut all = Vec::new();
    let mut not_tested = 0;
    for pair in &pairs {
        not_tested += pair.tests(&same, |x, y, n, r, p| {
            all.push(Link {
                a: (pair.a, x),
                b: (pair.b, y),
                n,
                r,
                p,
                q: 1.0,
            })
        });
    }
    let q = benjamini_hochberg(&all.iter().map(|l| l.p).collect::<Vec<_>>());
    all.iter_mut().zip(q).for_each(|(l, q)| l.q = q);
    let tests = all.len();
    let found = all.iter().filter(|l| l.q <= o.alpha).count();
    crate::sortc::by(&mut all, |x, y| {
        x.p.total_cmp(&y.p).then((x.a, x.b).cmp(&(y.a, y.b)))
    });
    all.truncate(MAX_ROWS);

    let shuffled = shuffled(&pairs, o, planned, tests);
    let movable = movable(&pairs);
    let mixed_units = j
        .layers
        .iter()
        .map(|l| l.features.iter().filter(|f| f.unit == "mixed").count())
        .sum();
    Ok(Links {
        opts: o.clone(),
        tests,
        not_tested,
        mixed_units,
        found,
        rows: all,
        shuffled,
        movable,
    })
}
