//! Duplicates of a library: the same compound, adduct, polarity and collision energy, the same precursor, and spectra that agree. Two collision energies of a compound are two spectra, never duplicates.

use super::Done;
use crate::clean::{clean, CleanOpts};
use crate::compound::key_block;
use crate::parse::is_placeholder;
use crate::prep::Scorer;
use crate::scores::Spec;
use mzlab_picchi::sortc;
use std::collections::BTreeMap;

/// What the records of one group share. A record with no InChIKey is known by its name; one with neither has no twin.
type Key = (String, String, i8, String);

fn key(d: &Done) -> Option<Key> {
    let m = &d.r.spec.meta;
    let block = key_block(&m.inchikey);
    let compound = if block.is_empty() {
        let name = m.name.trim();
        if is_placeholder(name) {
            return None;
        }
        name.to_lowercase()
    } else {
        block
    };
    Some((
        compound,
        m.adduct.trim().to_string(),
        d.r.spec.pol,
        m.ce.trim().to_lowercase(),
    ))
}

/// The better record of two: more of the fields that say what the compound is, then more peaks; the earlier one when they are equal.
fn worth(d: &Done) -> (usize, usize) {
    let filled = ["inchikey", "smiles", "formula", "rt", "comment"]
        .iter()
        .filter(|f| d.r.get(f).is_some())
        .count();
    (filled, d.r.spec.mz.len())
}

/// Two precursors of one ion: 20 ppm, at least 0.01.
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= (a * 20e-6).max(0.01)
}

/// Marks every record that repeats a better one with an entropy similarity of at least `least`.
pub(super) fn mark(done: &mut [Done], least: f64) {
    let mut groups: BTreeMap<Key, Vec<usize>> = BTreeMap::new();
    for (i, d) in done.iter().enumerate() {
        if d.out.is_none()
            && !d.r.spec.mz.is_empty()
            && let Some(k) = key(d)
        {
            groups.entry(k).or_default().push(i);
        }
    }
    for mut g in groups.into_values().filter(|g| g.len() > 1) {
        // the best first: each one kept takes its duplicates out
        let of = |i: &usize| done.get(*i).map(worth);
        sortc::by(&mut g, |a, b| of(b).cmp(&of(a)).then(a.cmp(b)));
        let mut kept: Vec<(usize, Spec, Scorer)> = Vec::new();
        for i in g {
            let Some(d) = done.get_mut(i) else { continue };
            let s = &d.r.spec;
            let (mz, it) = clean(s.prec, &s.mz, &s.it, &CleanOpts::default());
            let spec = Spec {
                mz,
                it,
                prec: s.prec,
            };
            let twin = kept.iter_mut().find_map(|(j, k, scorer)| {
                if !near(k.prec, spec.prec) {
                    return None;
                }
                let e = scorer.score(k, &spec, 0.02).entropy;
                (e >= least).then_some((*j + 1, e))
            });
            if twin.is_some() {
                d.out = Some("duplicate");
                d.twin = twin;
            } else {
                let scorer = Scorer::new(&spec);
                kept.push((i, spec, scorer));
            }
        }
    }
}
