//! The spectra of a match as compounds: which hits are kept so that a compound with many spectra does not hide the others, and how they are grouped and ordered.

use super::analog::analog_opts;
use super::*;
use crate::compound::{id_of, same, Id};
use crate::libset::SetHit;

/// How much further a search looks when the spectra of a few compounds fill the shortlist.
pub(super) const WIDER: usize = 8;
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
    hits: Vec<SetHit<T>>,
    per: usize,
    top: usize,
) -> Result<Vec<SetHit<T>>> {
    shortlist(set, hits, per, top, |_| None)
}

// Keep the spectrum budget for repeated observations of a compound. A different
// compound with the same evidence at the boundary must still reach grouping.
fn shortlist<S: Source, T>(
    set: &LibSet<S>,
    mut hits: Vec<SetHit<T>>,
    per: usize,
    top: usize,
    score: impl Fn(&T) -> Option<f64>,
) -> Result<Vec<SetHit<T>>> {
    let rest = hits.split_off(per.min(hits.len()));
    let id = |h: &SetHit<T>| -> Result<Id> {
        let lib = set.lib(h.lib as usize);
        let meta = in_lib(h.lib, lib.map(|l| l.meta(h.index)).transpose())?;
        Ok(id_of(&meta.unwrap_or_default()))
    };
    let mut known: Vec<Id> = Vec::new();
    for h in &hits {
        let k = id(h)?;
        if !known.iter().any(|x| same(x, &k)) {
            known.push(k);
        }
    }
    let mut boundary = hits.last().and_then(|h| score(&h.hit));
    let first = known.len();
    let mut listed = vec![0; first];
    for h in rest {
        let k = id(&h)?;
        match known.iter().position(|x| same(x, &k)) {
            Some(n) if n >= first && listed[n] < PER_MISSING => listed[n] += 1,
            Some(_) => continue,
            None if known.len() < top || boundary.is_some() && score(&h.hit) == boundary => {
                boundary = score(&h.hit);
                known.push(k);
                listed.push(1);
            }
            None => continue,
        }
        hits.push(h);
    }
    Ok(hits)
}

/// Probe one spectrum beyond the wider limit. Only a tie across that
/// boundary needs another search. Raw library callers keep their strict caps.
fn ranked<S: Source, T>(
    set: &LibSet<S>,
    per: usize,
    top: usize,
    mut search: impl FnMut(usize) -> Result<Vec<SetHit<T>>>,
    score: impl Fn(&T) -> Option<f64>,
) -> Result<Vec<SetHit<T>>> {
    let hits = search(per)?;
    if hits.len() < per {
        return Ok(hits);
    }
    drop(hits);
    let mut limit = per * WIDER;
    loop {
        let mut all = search(limit + 1)?;
        if all.len() <= limit {
            return shortlist(set, all, per, top, score);
        }
        let next = all.pop().and_then(|h| score(&h.hit));
        let last = all.last().and_then(|h| score(&h.hit));
        if next.is_none() || next != last {
            return shortlist(set, all, per, top, score);
        }
        // A tie entirely below the shortlist cannot change the result.
        let selected = shortlist(set, all, per, top, &score)?;
        if !selected.iter().any(|h| score(&h.hit) == next) {
            return Ok(selected);
        }
        limit *= 2;
    }
}

/// The spectra of the exact window (none in the analogue mode), `io.top` of them and those of the missing compounds. With `min_shared` 1 the ones that only
/// match the precursor mass are left out (`Hit::is_weak`: no shared peak, or every score under `MIN_SCORE`); 0 keeps them.
pub(super) fn identity_hits<S: Source>(
    set: &LibSet<S>,
    q: &Query,
    io: &IdentityOpts,
    p: &MatchParams,
    damaged: &mut Vec<u16>,
) -> Result<Vec<SetHit<Hit>>> {
    if !p.identity {
        return Ok(Vec::new());
    }
    let mut hits = ranked(
        set,
        io.top,
        p.top_compounds,
        |top| {
            set.identity_lenient(
                q,
                &IdentityOpts { top, ..io.clone() },
                p.frag,
                p.mask,
                damaged,
            )
        },
        |h| (p.min_shared == 0 || !h.is_weak()).then_some(h.entropy),
    )?;
    hits.retain(|h| p.min_shared == 0 || !h.hit.is_weak());
    Ok(hits)
}

/// The analogues of polarity `pol`, `per` of them and those of the missing compounds.
pub(super) fn analog_hits<S: Source>(
    set: &LibSet<S>,
    q: &Query,
    p: &MatchParams,
    (pol, per): (i8, usize),
    damaged: &mut Vec<u16>,
) -> Result<Vec<SetHit<AnalogHit>>> {
    ranked(
        set,
        per,
        p.top_compounds,
        |top| set.analogs_for_compounds(q, &analog_opts(p, q, pol, top), p.mask, damaged),
        |h| Some(h.mc.cosine),
    )
}

/// Fills the connectivity key and formula `c` lacks for grouping/contaminant lookup; a stated value never changes.
/// SMILES is never borrowed across grouped hits because siblings sharing connectivity or name can be different stereoisomers.
fn complete(c: &mut Compound, key: &str, formula: &str) {
    for (have, new) in [(&mut c.inchikey14, key), (&mut c.formula, formula)] {
        if have.is_empty() {
            new.clone_into(have);
        }
    }
}

/// True when `smiles` carries no tetrahedral or E/Z stereo markers and any full InChIKey has the flat `UHFFFAOYSA` stereo layer.
fn is_unambiguous_achiral(smiles: &str, inchikey: &str) -> bool {
    if smiles.contains(['@', '/', '\\']) {
        return false;
    }
    let parts: Vec<&str> = inchikey.trim().split('-').collect();
    parts.len() < 2 || parts[1].eq_ignore_ascii_case("UHFFFAOYSA")
}

/// Returns the single non-empty SMILES of a group only when all non-empty keys and SMILES agree and carry no stereochemical claim.
fn unambiguous_smiles(spectra: &[SpectrumMatch]) -> Option<String> {
    let mut key: Option<&str> = None;
    let mut smiles: Option<&str> = None;
    for s in spectra {
        let ik = s.inchikey.trim();
        if !ik.is_empty() {
            match key {
                None => key = Some(ik),
                Some(prev) if !prev.eq_ignore_ascii_case(ik) => return None,
                _ => {}
            }
        }
        let smi = s.smiles.trim();
        if !smi.is_empty() {
            match smiles {
                None => smiles = Some(smi),
                Some(prev) if prev != smi => return None,
                _ => {}
            }
        }
    }
    let smi = smiles?;
    is_unambiguous_achiral(smi, key.unwrap_or("")).then(|| smi.to_string())
}

/// Groups the spectra by compound and orders them: badge, then best score. A spectrum that is the same compound as members of two groups joins them
/// (as `groupOf` of livelli.js does); the compound takes the name, key, formula and SMILES of the first spectrum found, backfilling an absent
/// key or formula from the next and an absent compound-level SMILES only when the group agrees on a single achiral structure. Per-spectrum fields stay exact.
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
            complete(&mut into.0, &c.inchikey14, &c.formula);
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
        complete(c, &k.0, &meta.formula);
        if badge.rank() < c.badge.rank() {
            c.badge = badge;
        }
        c.experimental |= exp;
        c.spectra.push(sm);
        keys.push(k);
    }
    let mut compounds: Vec<Compound> = groups.into_iter().map(|g| g.0).collect();
    for c in &mut compounds {
        if c.smiles.is_empty()
            && let Some(smi) = unambiguous_smiles(&c.spectra)
        {
            c.smiles = smi;
        }
        c.spectra.sortc_by(|a, b| {
            is_analog(a)
                .cmp(&is_analog(b))
                .then(b.score.total_cmp(&a.score))
                .then(a.lib.cmp(&b.lib))
                .then(a.index.cmp(&b.index))
        });
    }
    compounds.sortc_by(|a, b| {
        rank(a, b)
            .then(a.name.cmp(&b.name))
            .then(a.inchikey14.cmp(&b.inchikey14))
    });
    compounds
}

/// Display order breaks ties by name, but names are not supporting evidence.
fn rank(a: &Compound, b: &Compound) -> std::cmp::Ordering {
    a.badge
        .rank()
        .cmp(&b.badge.rank())
        .then(is_analog(&a.spectra[0]).cmp(&is_analog(&b.spectra[0])))
        .then(b.spectra[0].score.total_cmp(&a.spectra[0].score))
}

/// Extend the requested positive rank only through its tied peers.
pub(super) fn limit(compounds: &mut Vec<Compound>, top: usize) {
    if let Some(boundary) = compounds.get(top - 1) {
        let tied = compounds[top..]
            .iter()
            .take_while(|c| rank(boundary, c).is_eq())
            .count();
        compounds.truncate(top + tied);
    }
}
