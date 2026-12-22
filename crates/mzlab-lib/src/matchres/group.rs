//! The spectra of a match as compounds: which hits are kept so that a compound with many spectra does not hide the others, and how they are grouped and ordered.

use super::*;
use crate::compound::{id_of, same, Id};
use crate::libset::SetHit;

/// Spectra listed of a compound that only the wider search found.
const PER_MISSING: usize = 3;

/// An analogue is scored with the modified cosine, a spectrum of the exact window with the entropy: the two are never compared.
fn is_analog(m: &SpectrumMatch) -> bool {
    m.score_kind == "modified_cosine"
}

/// The first `per` of `hits` (best first) and, when they are fewer than `top` compounds, the best spectra of the next compounds: the collision energies of
/// one compound can fill the shortlist and leave out the rival that says the match is not distinct.
pub(super) fn missing<S: Source, T>(
    set: &LibSet<S>,
    mut hits: Vec<SetHit<T>>,
    per: usize,
    top: usize,
) -> Result<Vec<SetHit<T>>> {
    let rest = hits.split_off(per.min(hits.len()));
    let id = |h: &SetHit<T>| -> Result<Id> {
        let lib = set.lib(h.lib as usize);
        let meta = lib.map(|l| l.meta(h.index)).transpose()?;
        Ok(id_of(&meta.unwrap_or_default()))
    };
    let mut known: Vec<Id> = Vec::new();
    for h in &hits {
        let k = id(h)?;
        if !known.iter().any(|x| same(x, &k)) {
            known.push(k);
        }
    }
    let first = known.len();
    let mut listed = vec![0; first];
    for h in rest {
        let k = id(&h)?;
        match known.iter().position(|x| same(x, &k)) {
            Some(n) if n >= first && listed[n] < PER_MISSING => listed[n] += 1,
            Some(_) => continue,
            None if known.len() < top => {
                known.push(k);
                listed.push(1);
            }
            None => continue,
        }
        hits.push(h);
    }
    Ok(hits)
}

/// Groups the spectra by compound and orders them: badge, then best score. A spectrum that is the same compound as members of two groups joins them
/// (as `groupOf` of livelli.js does); the compound takes the name, key and formula of the first spectrum found.
pub(super) fn group_by_compound<S: Source>(
    set: &LibSet<S>,
    found: Vec<(Badge, SpectrumMatch, Meta)>,
) -> Vec<Compound> {
    // each compound with the (key block, name key) of all its members
    let mut groups: Vec<(Compound, Vec<Id>)> = Vec::new();
    for (badge, sm, meta) in found {
        let k = id_of(&meta);
        let exp = lib_kind(set, sm.lib) == Kind::Experimental;
        let hit: Vec<usize> = (0..groups.len())
            .filter(|&g| groups[g].1.iter().any(|m| same(m, &k)))
            .collect();
        let Some(&first) = hit.first() else {
            let ik = k.0.clone();
            groups.push((
                Compound {
                    inchikey14: ik,
                    name: meta.name,
                    formula: meta.formula,
                    smiles: meta.smiles,
                    badge,
                    experimental: exp,
                    contaminant: None,
                    spectra: vec![sm],
                },
                vec![k],
            ));
            continue;
        };
        for &g in hit.iter().skip(1).rev() {
            let (c, keys) = groups.remove(g);
            let into = &mut groups[first];
            into.0.badge = if c.badge.rank() < into.0.badge.rank() {
                c.badge
            } else {
                into.0.badge
            };
            into.0.experimental |= c.experimental;
            into.0.spectra.extend(c.spectra);
            into.1.extend(keys);
        }
        let (c, keys) = &mut groups[first];
        if badge.rank() < c.badge.rank() {
            c.badge = badge;
        }
        c.experimental |= exp;
        c.spectra.push(sm);
        keys.push(k);
    }
    let mut compounds: Vec<Compound> = groups.into_iter().map(|g| g.0).collect();
    for c in &mut compounds {
        c.spectra.sortc_by(|a, b| {
            is_analog(a)
                .cmp(&is_analog(b))
                .then(b.score.total_cmp(&a.score))
                .then(a.lib.cmp(&b.lib))
                .then(a.index.cmp(&b.index))
        });
    }
    compounds.sortc_by(|a, b| {
        a.badge
            .rank()
            .cmp(&b.badge.rank())
            .then(is_analog(&a.spectra[0]).cmp(&is_analog(&b.spectra[0])))
            .then(b.spectra[0].score.total_cmp(&a.spectra[0].score))
            .then(a.name.cmp(&b.name))
    });
    compounds
}
