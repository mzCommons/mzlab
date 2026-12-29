//! The JSON text of `screen/1`: header, suspect files, then one object per hit with its candidates and its evidence.

use super::evidence::supports;
use super::presence::Presence;
use super::{Cand, Group, Params, Source, Support};
use crate::regulatory::{write_member, write_words};
use mzlab_core::json::{round, Out};

/// The header of `screen/1`: the parameters and the provenance of each suspect file.
fn head(o: &mut Out, p: &Params, polarity: i8, adducts: &[(&str, f64)], sources: &[Source]) {
    o.raw("{\"format\":\"screen/1\",\"polarity\":")
        .int(i64::from(polarity))
        .raw(",\"params\":{\"ppm\":")
        .num(p.ppm)
        .raw(",\"adducts\":[");
    for (i, (a, _)) in adducts.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(a);
    }
    o.raw("],\"rt_window_min\":")
        .opt(p.rt_window_min)
        .raw(",\"min_fragments\":")
        .opt(p.min_fragments.map(|v| v as f64));
    o.raw(",\"max_hits_per_feature\":")
        .int(p.max_hits_per_feature as i64)
        .raw(",\"ms2_rt_min\":")
        .num(p.ms2_rt_min)
        .raw(",\"lists\":");
    write_words(o, &p.lists);
    o.raw(",\"include\":");
    write_words(o, &p.include);
    o.raw("},\"suspect_files\":[");
    for (i, s) in sources.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"name\":")
            .str(&s.name)
            .raw(",\"sha256\":")
            .str(&s.sha256)
            .raw(",\"kind\":")
            .str(s.kind());
        if s.imported {
            o.raw(",\"imported\":true");
        }
        o.raw(",\"rows\":")
            .int(s.len() as i64)
            .raw(",\"skipped_rows\":")
            .int(s.skipped as i64);
        o.raw(",\"provenance\":")
            .raw(&s.provenance)
            .raw(",\"lists\":");
        match &s.package {
            Some(pk) => pk.write_lists(o),
            None => {
                o.raw("null");
            }
        }
        o.raw("}");
    }
}

/// One candidate of a hit with its evidence.
fn cand(o: &mut Out, c: &Cand) {
    let e = &c.entry;
    o.raw("{\"skeleton\":")
        .str(&e.skeleton)
        .raw(",\"inchikey\":")
        .str(&e.inchikey)
        .raw(",\"name\":")
        .str(&e.name);
    o.raw(",\"smiles\":")
        .str(&e.smiles)
        .raw(",\"neutral_mass\":")
        .num(round(e.mass, 6))
        .raw(",\"rt_diff_min\":")
        .opt(c.rt_diff.map(|d| round(d, 3)));
    o.raw(",\"fragments_listed\":")
        .int(e.fragments.len() as i64)
        .raw(",\"fragments_matched\":")
        .int(c.found.len() as i64)
        .raw(",\"fragment_mz\":")
        .floats(&c.found);
    o.raw(",\"files\":[");
    for (j, f) in c.files.iter().enumerate() {
        o.raw(if j > 0 { "," } else { "" }).int(*f as i64);
    }
    o.raw("],\"memberships\":[");
    for (j, m) in e.memberships.iter().enumerate() {
        o.raw(if j > 0 { "," } else { "" });
        write_member(o, m);
    }
    o.raw("]}");
}

/// One hit, left open for its `presence`: the feature, the adduct and the candidates of an isomer group.
fn hit(o: &mut Out, g: &Group, (mz, rt): (f64, f64), level: i64) {
    o.raw("{\"feature\":")
        .int(g.feature as i64)
        .raw(",\"mz\":")
        .num(round(mz, 6))
        .raw(",\"rt\":")
        .num(round(rt, 4));
    o.raw(",\"adduct\":")
        .str(g.adduct)
        .raw(",\"delta_ppm\":")
        .num(round(g.delta(), 3))
        .raw(",\"formula\":")
        .str(&g.formula)
        .raw(",\"level\":")
        .int(level)
        .raw(",\"candidates\":[");
    for (k, c) in g.cands.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" });
        cand(o, c);
    }
    o.raw("]");
}

/// The whole `screen/1` text of the groups.
pub(super) fn write(
    p: &Params,
    polarity: i8,
    adducts: &[(&str, f64)],
    sources: &[Source],
    (mz, rt): (&[f64], &[f64]),
    (groups, dropped): (&[Group], usize),
    (ms2, supported, presence): (Option<usize>, Support, Option<&Presence>),
) -> String {
    let mut o = Out::default();
    head(&mut o, p, polarity, adducts, sources);
    o.raw("],\"features\":")
        .int(mz.len() as i64)
        .raw(",\"ms2_scans\":")
        .opt(ms2.map(|n| n as f64))
        .raw(",\"dropped_groups\":")
        .int(dropped as i64);
    if let Some(p) = presence {
        p.head(&mut o);
    }
    o.raw(",\"hits\":[");
    for (i, g) in groups.iter().enumerate() {
        let level = if supported.is_some_and(|s| supports(s, &g.feature.to_string(), &g.formula)) {
            4
        } else {
            5
        };
        o.raw(if i > 0 { "," } else { "" });
        hit(&mut o, g, (mz[g.feature - 1], rt[g.feature - 1]), level);
        if let Some(p) = presence {
            p.write(&mut o, g.feature - 1);
        }
        o.raw("}");
    }
    o.raw("]");
    if sources.iter().any(Source::has_polymer) {
        super::polymer::write(&mut o, groups, rt);
    }
    o.raw("}");
    o.0
}
