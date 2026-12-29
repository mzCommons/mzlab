//! `halogen/1` (`docs/schemi/halogen-1.json`): the parameters used, the counts, the Cl/Br groups with the numbers behind each, the pairs rejected and
//! the homologous series with their steps. Every automatic choice is logged here; nothing is dropped from the table.

use super::cluster::{Fit, Group, Reject};
use super::series::Series;
use super::{Found, Params};
use crate::aligned::Aligned;
use mzlab_core::json::{round, Out};

pub const SCHEMA: &str = "halogen/1";

fn row(o: &mut Out, t: &Aligned, r: usize) {
    o.raw("\"id\":").int(i64::from(t.id(r)));
    o.raw(",\"mz\":").num(round(t.mz[r], 5));
    o.raw(",\"rt\":").num(round(t.rt[r], 4));
}

fn fit(o: &mut Out, f: &Fit) {
    o.raw("{\"cl\":").int(f.cl as i64);
    o.raw(",\"br\":").int(f.br as i64);
    o.raw(",\"error\":");
    o.rounded_or_null(f.error, 4);
    o.raw(",\"expected\":[");
    for (k, e) in f.expected.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" });
        o.rounded_or_null(*e, 4);
    }
    o.raw("]}");
}

fn group(o: &mut Out, t: &Aligned, id: usize, g: &Group) {
    o.raw("{\"group\":").int(id as i64).raw(",");
    row(o, t, g.row);
    let md = t.mz[g.row] - t.mz[g.row].round();
    o.raw(",\"mass_defect\":").num(round(md, 5));
    o.raw(",\"charge\":").int(g.charge as i64);
    o.raw(",\"call\":").str(&call(&g.best));
    o.raw(",\"confidence\":").str(g.confidence);
    o.raw(",\"tested\":")
        .raw(if g.tested { "true" } else { "false" });
    o.raw(",\"fit\":");
    fit(o, &g.best);
    o.raw(",\"alternatives\":[");
    for (k, a) in g.alternatives.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" });
        fit(o, a);
    }
    o.raw("],\"members\":[");
    for (k, l) in g.levels.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" }).raw("{");
        row(o, t, l.row);
        o.raw(",\"iso\":").int(2 * l.step as i64);
        o.raw(",\"ppm\":");
        o.rounded_or_null(l.ppm, 3);
        o.raw(",\"r\":");
        o.rounded_or_null(l.ev.r, 4);
        o.raw(",\"n_files\":").int(l.ev.n as i64);
        o.raw(",\"ratio\":{\"median\":");
        o.rounded_or_null(l.ev.ratio_med, 4);
        o.raw(",\"lo\":");
        o.rounded_or_null(l.ev.ratio_lo, 4);
        o.raw(",\"hi\":");
        o.rounded_or_null(l.ev.ratio_hi, 4);
        o.raw("},\"rt_offset\":");
        o.rounded_or_null(l.ev.rt_offset, 4);
        o.raw("}");
    }
    o.raw("]}");
}

/// `Cl2`, `Br`, `Cl2Br`: the counts as a formula fragment.
fn call(f: &Fit) -> String {
    let part = |s: &str, n: usize| match n {
        0 => String::new(),
        1 => s.to_string(),
        n => format!("{s}{n}"),
    };
    part("Cl", f.cl) + &part("Br", f.br)
}

fn reject(o: &mut Out, t: &Aligned, r: &Reject) {
    o.raw("{\"from\":").int(i64::from(t.id(r.row)));
    o.raw(",\"to\":").int(i64::from(t.id(r.other)));
    o.raw(",\"iso\":").int(2 * r.step as i64);
    o.raw(",\"reason\":").str(r.reason).raw(",\"ratio\":");
    o.rounded_or_null(r.ratio, 4);
    o.raw(",\"r\":");
    o.rounded_or_null(r.r, 4);
    o.raw("}");
}

fn series(o: &mut Out, t: &Aligned, id: usize, s: &Series, steps: bool) {
    o.raw("{\"series\":").int(id as i64);
    o.raw(",\"unit\":").str(&s.unit);
    o.raw(",\"n\":").int(s.members.len() as i64);
    o.raw(",\"rt_step_median\":");
    o.rounded_or_null(s.rt_median(), 4);
    o.raw(",\"rt_step_cv\":");
    o.rounded_or_null(s.rt_cv(), 4);
    o.raw(",\"members\":[");
    for (k, &m) in s.members.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" }).raw("{");
        row(o, t, m);
        o.raw(",\"ppm\":");
        o.rounded_or_null(s.ppm[k], 3);
        o.raw(",\"rt_step\":");
        o.rounded_or_null(s.rt_step[k], 4);
        if steps {
            o.raw(",\"units\":").int(s.units[k] as i64);
        }
        o.raw("}");
    }
    o.raw("]}");
}

/// The `halogen/1` text.
pub fn to_json(t: &Aligned, p: &Params, f: &Found) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":").str(SCHEMA);
    o.raw(",\"params\":{\"groups\":")
        .raw(if p.halogens { "true" } else { "false" });
    o.raw(",\"series\":").str(p.series.name());
    for (k, v) in [
        ("ppm", p.ppm),
        ("rt_tol", p.rt_tol),
        ("min_corr", p.min_corr),
        ("min_corr_samples", p.min_corr_samples as f64),
        ("ratio_tol", p.ratio_tol),
        ("max_cl", p.max_cl as f64),
        ("max_br", p.max_br as f64),
        ("max_charge", p.max_charge as f64),
        ("miss_ratio", p.miss_ratio),
        ("rt_min_step", p.rt_min_step),
        ("rt_max_step", p.rt_max_step),
        ("min_members", p.min_members as f64),
    ] {
        o.raw(",\"").raw(k).raw("\":").num(v);
    }
    let named = p.names_series_rules();
    if named {
        o.raw(",\"max_missing\":").int(p.max_missing as i64);
        o.raw(",\"series_charge\":").int(p.series_charge as i64);
    }
    o.raw("},\"rows\":").int(t.len() as i64);
    o.raw(",\"counts\":{\"groups\":").int(f.groups.len() as i64);
    o.raw(",\"rejected\":").int(f.rejected_total as i64);
    o.raw(",\"series\":").int(f.series.len() as i64);
    o.raw(",\"short_chains\":").int(f.short_chains as i64);
    if named {
        o.raw(",\"contained\":").int(f.contained as i64);
    }
    o.raw("},\"groups\":[");
    for (k, g) in f.groups.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" });
        group(&mut o, t, k + 1, g);
    }
    o.raw("],\"rejected\":[");
    for (k, r) in f.rejected.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" });
        reject(&mut o, t, r);
    }
    o.raw("],\"series\":[");
    for (k, s) in f.series.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" });
        series(&mut o, t, k + 1, s, named);
    }
    o.raw("]}");
    o.0
}
