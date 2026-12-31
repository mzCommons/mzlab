//! The JSON of the block: `interp/1` of one row and the meta of the `.mzfeat` (`interp`: parameters, parent, calibration of the files, library of the
//! tree, registry `filtri/1`). Numbers are rounded as the page shows them.

use mzlab_core::json::{round, Out};

use super::build::{Output, RowInterp};
use super::filters::{Registry, STAGES};
use super::{ms2link, parent_msn, SCHEMA, VERSION};
use crate::finder_base::series::Parent;

fn pair(o: &mut Out, obs: f64, exp: f64) {
    o.raw("{\"obs\":")
        .num(round(obs, 5))
        .raw(",\"exp\":")
        .num(round(exp, 5))
        .raw("}");
}

fn spectrum(o: &mut Out, c: &crate::finder_base::ms2::Consensus) {
    o.raw("{\"mz\":")
        .rounded(&c.mz, 4)
        .raw(",\"rel\":")
        .rounded(&c.rel, 1)
        .raw("}");
}

fn list(o: &mut Out, v: &[f64]) {
    o.rounded(v, 4);
}

/// The block `interp/1` of a row.
pub fn row_json(r: &RowInterp, parent: &Parent) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":")
        .str(SCHEMA)
        .raw(",\"id\":")
        .int(i64::from(r.id));
    o.raw(",\"parent\":{\"smiles\":");
    match &parent.smiles {
        Some(s) => o.str(s),
        None => o.raw("null"),
    };
    // the logP of the parent, for the RT pillar of `tp.pillars` (a typed `parent_logp` wins there)
    if let Some(p) = parent
        .smiles
        .as_deref()
        .and_then(crate::chem::logp_pred::of)
    {
        o.raw(",\"logp_pred\":").num(p);
    }
    // flow_tab reads the stored graph order without linking the chemistry engine.
    if let Some(site) = &r.site
        && matches!(site.confidence, "site" | "region")
        && site.informative >= super::site::MIN_INFORMATIVE
        && let Some(smiles) = &parent.smiles
        && let Ok(mol) = crate::chem::graph::Mol::parse(smiles)
    {
        o.raw(r#","atom_count":"#).int(mol.atoms.len() as i64);
    }
    o.raw(",\"ion_formula\":")
        .str(&mzlab_core::elements::fmt(&parent.ion))
        .raw(",\"mz\":")
        .num(round(parent.mz, 5))
        .raw("}");
    change(&mut o, r);
    ms1(&mut o, r);
    ms2(&mut o, r);
    vs_parent(&mut o, r);
    qc(&mut o, r);
    tree(&mut o, r);
    super::site_json::write(&mut o, r);
    o.raw(",\"hidden\":");
    match r.hidden {
        Some(h) => o.str(h),
        None => o.raw("null"),
    };
    o.raw("}");
    o.0
}

fn change(o: &mut Out, r: &RowInterp) {
    o.raw(",\"change\":");
    let Some(c) = r.change.first() else {
        o.raw("null");
        // only a product with no change, so the other rows keep their bytes
        if let Some(why) = r.why {
            o.raw(",\"why\":{\"by\":").str(why);
            from(o, r);
            o.raw("}");
        }
        return;
    };
    o.raw("{\"delta\":")
        .str(&c.delta)
        .raw(",\"neutral_formula\":")
        .str(&c.neutral_formula);
    o.raw(",\"ion_formula\":")
        .str(&c.ion_formula)
        .raw(",\"ppm\":")
        .num(round(c.ppm, 2));
    o.raw(",\"source\":").str(c.source);
    // only an imported hypothesis has one, so the rows of the other registries keep their bytes
    if !c.provenance.is_empty() {
        o.raw(",\"provenance\":").str(&c.provenance);
    }
    // the structure the list gave for this product, and the predicted logP of that structure (Crippen, as Drawing); none of them without a structure
    if !c.smiles.is_empty() {
        o.raw(",\"smiles\":").str(&c.smiles);
        if let Some(p) = crate::chem::logp_pred::of(&c.smiles) {
            o.raw(",\"logp_pred\":").num(p);
        }
    }
    // only a change read on another ion of the family, so the other rows keep their bytes
    if let Some((mz, role)) = r.on {
        o.raw(",\"on\":{\"mz\":")
            .num(round(mz, 5))
            .raw(",\"role\":")
            .str(crate::table::role_name(role))
            .raw("}");
    }
    from(o, r);
    o.raw(",\"alternatives\":[");
    for (i, a) in r.change[1..].iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"delta\":")
            .str(&a.delta);
        o.raw(",\"ion_formula\":")
            .str(&a.ion_formula)
            .raw(",\"ppm\":")
            .num(round(a.ppm, 2))
            .raw("}");
    }
    o.raw("]}");
}

/// The row and the rule of the network, when they explain the row.
fn from(o: &mut Out, r: &RowInterp) {
    if let Some((id, rule)) = &r.from {
        o.raw(",\"from\":")
            .int(i64::from(*id))
            .raw(",\"rule\":")
            .str(rule);
    }
}

fn ms1(o: &mut Out, r: &RowInterp) {
    o.raw(",\"ms1\":");
    let Some(i) = &r.iso else {
        o.raw("null");
        return;
    };
    o.raw("{\"m1\":");
    pair(o, i.m1_obs, i.m1_exp);
    o.raw(",\"m2\":");
    pair(o, i.m2_obs, i.m2_exp);
    o.raw(",\"s_count\":").str(i.s_count);
    if let Some((mz, k)) = r.mz_obs {
        o.raw(",\"mz_obs\":")
            .num(round(mz, 5))
            .raw(",\"file\":")
            .int(k as i64);
    }
    o.raw("}");
}

fn ms2(o: &mut Out, r: &RowInterp) {
    o.raw(",\"ms2\":{\"scans\":[");
    for (i, s) in r.scans.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"file\":")
            .int(s.file as i64)
            .raw(",\"scan\":")
            .int(s.scan as i64);
        o.raw(",\"rt\":")
            .num(round(s.rt, 4))
            .raw(",\"precursor\":")
            .num(round(s.precursor, 5));
        o.raw(",\"iso\":")
            .floats(&[round(s.iso.0, 3), round(s.iso.1, 3)])
            .raw(",\"ce\":")
            .opt(s.ce);
        o.raw(",\"scan_range\":");
        match s.scan_range {
            Some((a, b)) => o.floats(&[a, b]),
            None => o.raw("null"),
        };
        o.raw(",\"purity\":")
            .num(round(s.purity, 3))
            .raw(",\"chimeric\":")
            .raw(if s.chimeric { "true" } else { "false" })
            .raw("}");
    }
    o.raw("],\"files_with_ms2\":").int(r.files_with_ms2 as i64);
    o.raw(",\"consensus\":");
    spectrum(o, &r.pooled.consensus);
    o.raw(",\"isomers\":").str(r.isomers());
    if let ms2link::Isomers::Separated(_) = r.pooled.isomers {
        o.raw(",\"isomer_consensus\":[");
        for (i, g) in r.pooled.groups.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" });
            spectrum(o, g);
        }
        o.raw("]");
    }
    o.raw("}");
}

fn vs_parent(o: &mut Out, r: &RowInterp) {
    o.raw(",\"vs_parent\":");
    vs_parent_of(o, &r.vs_parent);
}

/// What the `qc` and `pool` files say of the row, written only when the run had such a file: where it has a peak, its MS2 scans and their spectrum
/// against the parent. Indications, not a score, and never part of the kinetics.
fn qc(o: &mut Out, r: &RowInterp) {
    let Some(q) = &r.qc else {
        return;
    };
    o.raw(",\"qc\":{\"files\":[");
    for (i, f) in q.files.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"file\":")
            .int(f.file as i64)
            .raw(",\"peak\":")
            .raw(if f.peak { "true" } else { "false" })
            .raw(",\"scans\":")
            .int(f.scans as i64)
            .raw("}");
    }
    o.raw("],\"consensus\":");
    spectrum(o, &q.consensus);
    o.raw(",\"vs_parent\":");
    vs_parent_of(o, &q.vs_parent);
    o.raw("}");
}

fn vs_parent_of(o: &mut Out, v: &Option<super::comparison::VsParent>) {
    let Some(v) = v else {
        o.raw("null");
        return;
    };
    o.raw("{\"ref\":")
        .str(v.reference)
        .raw(",\"cos_mod\":")
        .num(round(v.cos_mod, 4))
        .raw(",\"entropy\":")
        .num(round(v.entropy, 4));
    for (k, a) in [
        ("equal", &v.equal),
        ("shifted", &v.shifted),
        ("losses", &v.losses),
        ("formula_equal", &v.formula_equal),
        ("formula_shifted", &v.formula_shifted),
    ] {
        o.raw(",").str(k).raw(":");
        list(o, a);
    }
    o.raw("}");
}

fn tree(o: &mut Out, r: &RowInterp) {
    o.raw(",\"tree\":");
    if r.tree.is_empty() {
        o.raw("null");
        return;
    }
    o.raw("{\"nodes\":[");
    for (i, n) in r.tree.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"id\":")
            .str(&n.id)
            .raw(",\"formula\":")
            .str(&n.formula);
        o.raw(",\"mz\":")
            .num(round(n.mz, 5))
            .raw(",\"state\":")
            .str(n.state)
            .raw("}");
    }
    let count = |s: &str| r.tree.iter().filter(|n| n.state == s).count();
    o.raw("],\"n_same\":")
        .int(count("same") as i64)
        .raw(",\"n_shifted\":")
        .int(count("shifted") as i64)
        .raw("}");
}

/// The registry `filtri/1`.
pub fn filters_json(reg: &Registry) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":")
        .str(super::filters::SCHEMA)
        .raw(",\"stages\":[");
    for (i, (id, name, why)) in STAGES.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"id\":")
            .str(id)
            .raw(",\"name\":")
            .str(name);
        o.raw(",\"hidden\":")
            .int(reg.hidden[i].len() as i64)
            .raw(",\"ids\":[");
        for (j, id) in reg.hidden[i].iter().enumerate() {
            o.raw(if j > 0 { "," } else { "" }).int(i64::from(*id));
        }
        o.raw("],\"why\":").str(why).raw("}");
    }
    o.raw("],\"decoys\":");
    match reg.decoys {
        Some((rules, survived)) => o
            .raw("{\"rules\":")
            .int(rules as i64)
            .raw(",\"survived\":")
            .int(survived as i64)
            .raw("}"),
        None => o.raw("null"),
    };
    o.raw("}");
    o.0
}

/// The object `interp` of the meta of the `.mzfeat`.
pub fn meta_json(out: &Output, parent: &Parent) -> String {
    let mut o = Out::default();
    o.raw("{\"version\":")
        .int(VERSION)
        .raw(",\"parent\":{\"ion_formula\":")
        .str(&mzlab_core::elements::fmt(&parent.ion));
    o.raw(",\"mz\":").num(round(parent.mz, 5));
    if !parent.profile.is_empty() {
        o.raw(",\"profile\":").str(&parent.profile);
    }
    if !out.parent_ms2.mz.is_empty() {
        o.raw(",\"ms2\":");
        spectrum(&mut o, &out.parent_ms2);
    }
    if out.infusions > 0 {
        o.raw(",\"infusions\":").int(out.infusions as i64);
        o.raw(",\"msn\":");
        parent_msn::list_json(&mut o, &out.msn);
    }
    o.raw("},\"params\":{\"select_ppm\":")
        .num(out.link.select_ppm);
    o.raw(",\"purity_min\":")
        .num(out.link.purity_min)
        .raw(",\"iso_corr\":")
        .num(out.link.iso_corr)
        .raw("},\"calibration\":[");
    for (i, c) in out.cals.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"median_ppm\":")
            .num(round(c.median_ppm, 2))
            .raw(",\"mad_ppm\":")
            .num(round(c.mad_ppm, 2));
        o.raw(",\"n\":")
            .int(c.n as i64)
            .raw(",\"tolerance\":")
            .num(round(c.tolerance, 2))
            .raw("}");
    }
    o.raw("],\"msnlib\":{");
    for (k, v) in [("nodes", &out.nodes), ("entries", &out.entries)] {
        o.raw(if k == "nodes" { "" } else { "," }).str(k).raw(":[");
        for (i, n) in v.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" })
                .raw("{\"id\":")
                .str(&n.id)
                .raw(",\"formula\":")
                .str(&n.formula);
            o.raw(",\"mz\":").num(round(n.mz, 5)).raw("}");
        }
        o.raw("]");
    }
    o.raw("},\"filtri\":")
        .raw(&filters_json(&out.registry))
        .raw("}");
    o.0
}
