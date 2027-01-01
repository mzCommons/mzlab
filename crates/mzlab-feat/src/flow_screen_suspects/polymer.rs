//! A polymer in a suspect list (`screen.suspects`): one CSV row with the repeat unit, the chain lengths, the end groups and a molecule the chain can lose becomes
//! one entry per oligomer. A polymer is a solid, so no signal of a parent is asked for. The hits of one kind of oligomer that elute in the order of their length are a
//! `Series`: evidence beside a mass that alone fits many oligomers.

use std::collections::{BTreeMap, BTreeSet};

use super::source::Entry;
use super::Group;
use mzlab_core::elements;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{round, Out};

/// Most oligomers one row may give, and the longest chain.
pub(crate) const MOST: usize = 20_000;
const LONGEST: u32 = 500;
/// Molecules lost when the row gives no number (`HCl` against `HCl:5`).
const LOSSES: u32 = 3;
/// Chain lengths a series needs: two always elute in some order.
pub(crate) const SHORTEST_SERIES: usize = 3;
/// The ends of a cut chain, used when the row names none.
const ENDS: [&str; 5] = ["H", "OH", "alkene", "carbonyl", "acid"];

/// What an oligomer is made of; `n` apart, the key of its series.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Oligomer {
    pub polymer: String,
    pub ends: String,
    /// The molecule lost and how many times (`("", 0)`: none).
    pub loss: (String, u32),
    pub n: u32,
}

type Atoms = BTreeMap<String, i64>;

/// The fields of the row: name, SMILES of the unit with two `*` or its formula, `n`, `ends`, `loss`.
pub struct Row<'a> {
    pub name: &'a str,
    pub smiles: &'a str,
    pub unit: &'a str,
    pub n: &'a str,
    pub ends: &'a str,
    pub loss: &'a str,
}

impl Row<'_> {
    /// A row of a polymer: a formula of the unit, or a SMILES open at both ends with a chain length. Any other row is a compound.
    pub fn is_polymer(&self) -> bool {
        !self.unit.is_empty() || (!self.n.is_empty() && self.smiles.matches('*').count() == 2)
    }

    /// The oligomers of the row, in no order. `at` is the file and the line, for the error.
    pub fn entries(&self, at: (&str, usize)) -> Result<Vec<Entry>> {
        let bad = |what: &str| {
            Error::new("err.suspects.polymer")
                .with("file", at.0)
                .with("line", at.1)
                .with("value", what)
        };
        let over = |count: usize| {
            Error::new("err.suspects.polymerLimit")
                .with("file", at.0)
                .with("line", at.1)
                .with("count", count)
                .with("max", MOST)
        };
        self.entries_by(&bad, &over)
    }

    /// `entries` with the errors made by the caller: a polymer typed for the products search has no file and line (`hypo::chains`).
    pub(crate) fn entries_by(
        &self,
        bad: &dyn Fn(&str) -> Error,
        over: &dyn Fn(usize) -> Error,
    ) -> Result<Vec<Entry>> {
        let unit = self.unit_atoms().ok_or_else(|| {
            bad(if self.unit.is_empty() {
                self.smiles
            } else {
                self.unit
            })
        })?;
        let (from, to) = range(self.n).ok_or_else(|| bad(self.n))?;
        let ends = pairs(self.ends).map_err(|e| bad(&e))?;
        let (lost, times) = loss(self.loss).ok_or_else(|| bad(self.loss))?;
        let count = (to - from + 1) as usize * ends.len() * (times as usize + 1);
        if count > MOST {
            return Err(over(count));
        }
        let name = [self.name, self.smiles, self.unit]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or_default();
        let mut out = Vec::new();
        for (label, end) in &ends {
            for n in from..=to {
                for k in 0..=times {
                    let mut f = end.clone();
                    add(&mut f, &unit, i64::from(n));
                    add(&mut f, &lost, -i64::from(k));
                    let Some(formula) = whole(&f) else { continue };
                    let loss = if k > 0 {
                        (elements::fmt(&whole(&lost).unwrap_or_default()), k)
                    } else {
                        (String::new(), 0)
                    };
                    out.push(entry(
                        Oligomer {
                            polymer: name.to_string(),
                            ends: label.clone(),
                            loss,
                            n,
                        },
                        &formula,
                    ));
                }
            }
        }
        Ok(out)
    }

    /// The atoms of the repeat unit. In a SMILES each open end is closed with a methyl, which is then taken away.
    fn unit_atoms(&self) -> Option<Atoms> {
        if !self.unit.is_empty() {
            return atoms(self.unit);
        }
        let closed = self.smiles.replace("[*]", "*").replace('*', "C");
        let f = crate::parent_formula::smiles_formula(&closed).ok()?;
        let mut u = counted(&mut f.into_iter().map(|(e, k)| (e, k as i64)));
        add(&mut u, &atoms("CH3")?, -2);
        whole(&u).is_some().then_some(u)
    }
}

fn entry(o: Oligomer, formula: &elements::Formula) -> Entry {
    let lost = match &o.loss {
        (_, 0) => String::new(),
        (m, 1) => format!(" \u{2212}{m}"),
        (m, k) => format!(" \u{2212}{k} {m}"),
    };
    Entry {
        skeleton: String::new(),
        inchikey: String::new(),
        name: format!("{} n={} ({}){lost}", o.polymer, o.n, o.ends),
        smiles: String::new(),
        bare_cation: false,
        formula: elements::fmt(formula),
        mass: elements::mass(formula),
        rt: None,
        fragments: Vec::new(),
        memberships: Vec::new(),
        oligomer: Some(Box::new(o)),
    }
}

/// The oligomer and the reaction path of a label `entry` wrote, with the rules applied after it (`Polyx n=4 (H, OH) −HCl > hydroxylation`).
pub(crate) fn parse_label(label: &str) -> Option<(Oligomer, &str)> {
    let at = label.rfind(" n=")?;
    let (n, rest) = label[at + 3..].split_once(" (")?;
    let (ends, rest) = rest.split_once(')')?;
    let (lost, reaction) = rest.split_once(" > ").unwrap_or((rest, ""));
    let lost = lost.trim().trim_start_matches('\u{2212}');
    let loss = match lost.split_once(' ') {
        Some((k, m)) => (m.to_string(), k.parse().ok()?),
        None => (lost.to_string(), u32::from(!lost.is_empty())),
    };
    Some((
        Oligomer {
            polymer: label[..at].to_string(),
            ends: ends.to_string(),
            loss,
            n: n.parse().ok()?,
        },
        reaction,
    ))
}

/// One copy of the map's filling: `collect` brings a std sort of its own for each kind of iterator (`.wasm` weight).
#[inline(never)]
fn counted(list: &mut dyn Iterator<Item = (String, i64)>) -> Atoms {
    let mut out = Atoms::new();
    for (e, k) in list {
        out.insert(e, k);
    }
    out
}

fn atoms(formula: &str) -> Option<Atoms> {
    let f = mzlab_core::formula_any::parse_formula_any(formula).ok()?;
    (!f.is_empty()).then(|| counted(&mut f.into_iter().map(|(e, k)| (e, k as i64))))
}

fn add(f: &mut Atoms, g: &Atoms, times: i64) {
    for (e, k) in g {
        *f.entry(e.clone()).or_default() += k * times;
    }
}

/// The formula of the atoms; `None` when one is below zero or none is left.
fn whole(f: &Atoms) -> Option<elements::Formula> {
    let left: Option<elements::Formula> = f
        .iter()
        .filter(|(_, k)| **k != 0)
        .map(|(e, k)| Some((e.clone(), u64::try_from(*k).ok()?)))
        .collect();
    left.filter(|f| !f.is_empty())
}

/// `5` or `3-8`.
fn range(text: &str) -> Option<(u32, u32)> {
    let (a, b) = text.split_once('-').unwrap_or((text, text));
    let (a, b): (u32, u32) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
    (a >= 1 && a <= b && b <= LONGEST).then_some((a, b))
}

/// `HCl`, `HCl:5` or nothing.
fn loss(text: &str) -> Option<(Atoms, u32)> {
    if text.is_empty() {
        return Some((Atoms::new(), 0));
    }
    let (what, times) = match text.split_once(':') {
        Some((w, k)) => (w, k.trim().parse().ok()?),
        None => (text, LOSSES),
    };
    ((1..=LONGEST).contains(&times)).then_some((atoms(what.trim())?, times))
}

/// One end of a chain: a word for what a cut and oxidation leave on the last atom of the chain itself, else the formula of a group added to it.
fn end(word: &str) -> Option<Atoms> {
    let of = |l: &[(&str, i64)]| Some(counted(&mut l.iter().map(|(e, k)| (e.to_string(), *k))));
    match word.to_ascii_lowercase().as_str() {
        "alkene" => of(&[("H", -1)]),
        "carbonyl" => of(&[("H", -1), ("O", 1)]),
        "acid" => of(&[("H", -1), ("O", 2)]),
        _ => atoms(word),
    }
}

/// `H/OH; H/acid` as pairs with their atoms; every pair of `ENDS` when empty. A pair and its reverse are one.
fn pairs(text: &str) -> std::result::Result<Vec<(String, Atoms)>, String> {
    let mut words: Vec<(String, String)> = Vec::new();
    if text.is_empty() {
        for (i, a) in ENDS.iter().enumerate() {
            words.extend(ENDS[i..].iter().map(|b| (a.to_string(), b.to_string())));
        }
    }
    for p in text.split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let (a, b) = p.split_once('/').ok_or(p)?;
        words.push((a.trim().to_string(), b.trim().to_string()));
    }
    let mut out: BTreeMap<(String, String), Atoms> = BTreeMap::new();
    for (a, b) in words {
        let mut f = end(&a).ok_or_else(|| a.clone())?;
        add(&mut f, &end(&b).ok_or_else(|| b.clone())?, 1);
        out.entry(if a <= b { (a, b) } else { (b, a) }).or_insert(f);
    }
    Ok(out
        .into_iter()
        .map(|((a, b), f)| (format!("{a}, {b}"), f))
        .collect())
}

/// A hit of a series: chain length, retention time, row of the table.
pub(crate) type Member = (u32, f64, usize);

/// The hits of one kind of oligomer, one per length, whose retention time always rises (or always falls) with the length.
struct Series {
    polymer: String,
    adduct: &'static str,
    /// Every pair of ends and loss that explains these same rows.
    kinds: Vec<(String, (String, u32))>,
    members: Vec<Member>,
    /// Lengths the series lacks that another adduct of the same oligomer gives, at a time between the neighbours (`elsewhere`).
    elsewhere: Vec<(&'static str, Member)>,
    rises: bool,
}

/// The longest run of members whose length grows and whose time goes one way.
pub(crate) fn longest(m: &[Member], rises: bool) -> Vec<Member> {
    let mut best: Vec<(usize, Option<usize>)> = Vec::with_capacity(m.len());
    for (i, b) in m.iter().enumerate() {
        let mut own = (1, None);
        for (j, a) in m[..i].iter().enumerate() {
            let on = if rises { a.1 < b.1 } else { a.1 > b.1 };
            if a.0 < b.0 && on && best[j].0 + 1 > own.0 {
                own = (best[j].0 + 1, Some(j));
            }
        }
        best.push(own);
    }
    let mut at = (0..m.len()).rev().max_by_key(|&i| best[i].0);
    let mut out = Vec::new();
    while let Some(i) = at {
        out.push(m[i]);
        at = best[i].1;
    }
    out.reverse();
    out
}

type Kinds = BTreeMap<(Oligomer, &'static str), Vec<Member>>;

/// For each length `members` skips, a hit of the same oligomer with another adduct whose time is between the two neighbours: a short chain often gives
/// `[M+H]+` and a long one `[M+NH4]+` or `[M+Na]+`, and a table of families has one row for all of them.
fn elsewhere(kinds: &Kinds, of: &Oligomer, members: &[Member]) -> Vec<(&'static str, Member)> {
    let mut out = Vec::new();
    for w in members.windows(2) {
        let (low, high) = (w[0].1.min(w[1].1), w[0].1.max(w[1].1));
        for n in w[0].0 + 1..w[1].0 {
            let hit = (kinds.iter().filter(|(k, _)| k.0 == *of))
                .flat_map(|((_, adduct), m)| m.iter().map(|m| (*adduct, *m)))
                .find(|(_, m)| m.0 == n && (low..=high).contains(&m.1));
            out.extend(hit);
        }
    }
    out
}

fn series(groups: &[Group], rts: &[f64]) -> Vec<Series> {
    let mut kinds: Kinds = BTreeMap::new();
    for g in groups {
        for o in g.cands.iter().filter_map(|c| c.entry.oligomer.as_deref()) {
            let key = Oligomer { n: 0, ..o.clone() };
            let member = (o.n, rts[g.feature - 1], g.feature);
            kinds.entry((key, g.adduct)).or_default().push(member);
        }
    }
    let mut out: Vec<Series> = Vec::new();
    for m in kinds.values_mut() {
        crate::sortc::any_by(m, |a, b| {
            (a.0.cmp(&b.0))
                .then(a.1.total_cmp(&b.1))
                .then(a.2.cmp(&b.2))
        });
    }
    for ((o, adduct), m) in &kinds {
        let (up, down) = (longest(m, true), longest(m, false));
        let rises = up.len() >= down.len();
        let members = if rises { up } else { down };
        if members.len() < SHORTEST_SERIES {
            continue;
        }
        let kind = (o.ends.clone(), o.loss.clone());
        let same =
            |s: &&mut Series| s.polymer == o.polymer && s.adduct == *adduct && s.members == members;
        match out.iter_mut().find(same) {
            Some(s) => s.kinds.push(kind),
            None => out.push(Series {
                polymer: o.polymer.clone(),
                adduct,
                kinds: vec![kind],
                elsewhere: elsewhere(&kinds, o, &members),
                members,
                rises,
            }),
        }
    }
    // the longest first: chance gives short ones
    crate::sortc::any_by(&mut out, |a, b| {
        (b.members.len().cmp(&a.members.len()))
            .then_with(|| a.polymer.cmp(&b.polymer))
            .then_with(|| a.adduct.cmp(b.adduct))
            .then_with(|| a.kinds.cmp(&b.kinds))
    });
    out
}

/// The member `series` of `screen/1`.
pub(super) fn write(o: &mut Out, groups: &[Group], rts: &[f64]) {
    o.raw(",\"series\":[");
    for (i, s) in series(groups, rts).iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"polymer\":")
            .str(&s.polymer)
            .raw(",\"adduct\":")
            .str(s.adduct)
            .raw(",\"rt\":")
            .str(if s.rises { "rises" } else { "falls" })
            .raw(",\"kinds\":[");
        for (j, (ends, (lost, times))) in s.kinds.iter().enumerate() {
            o.raw(if j > 0 { "," } else { "" })
                .raw("{\"ends\":")
                .str(ends)
                .raw(",\"loss\":")
                .str(lost)
                .raw(",\"times\":")
                .int(i64::from(*times))
                .raw("}");
        }
        o.raw("],\"members\":[");
        for (j, (n, rt, feature)) in s.members.iter().enumerate() {
            o.raw(if j > 0 { "," } else { "" })
                .raw("{\"n\":")
                .int(i64::from(*n))
                .raw(",\"feature\":")
                .int(*feature as i64)
                .raw(",\"rt\":")
                .num(round(*rt, 4))
                .raw("}");
        }
        o.raw("],\"missing\":[");
        let own: BTreeSet<u32> = s.members.iter().map(|m| m.0).collect();
        let span = (own.first().copied(), own.last().copied());
        let there = s.elsewhere.iter().map(|e| e.1 .0);
        let seen: BTreeSet<u32> = own.iter().copied().chain(there).collect();
        let holes = match span {
            (Some(a), Some(b)) => (a..b).filter(|n| !seen.contains(n)).collect(),
            _ => Vec::new(),
        };
        for (j, n) in holes.iter().enumerate() {
            o.raw(if j > 0 { "," } else { "" }).int(i64::from(*n));
        }
        o.raw("]");
        if !s.elsewhere.is_empty() {
            write_elsewhere(o, &s.elsewhere);
        }
        o.raw("}");
    }
    o.raw("]");
}

fn write_elsewhere(o: &mut Out, hits: &[(&'static str, Member)]) {
    o.raw(",\"elsewhere\":[");
    for (j, (adduct, (n, rt, feature))) in hits.iter().enumerate() {
        o.raw(if j > 0 { "," } else { "" })
            .raw("{\"n\":")
            .int(i64::from(*n))
            .raw(",\"adduct\":")
            .str(adduct)
            .raw(",\"feature\":")
            .int(*feature as i64)
            .raw(",\"rt\":")
            .num(round(*rt, 4))
            .raw("}");
    }
    o.raw("]");
}
