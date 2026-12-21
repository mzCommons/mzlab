//! The `flowauto/1` document of `flow auto`: the groups with their plans, the files left out and why, and the value of every decision.

use super::auto::Auto;
use super::plan_json;
use crate::json::Out;

/// Stable keys; groups in the order of their key, files by name. The plan and the sample list are the documents `mzflow/2` and `samples/1` as they are.
pub fn auto_json(a: &Auto) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"flowauto/1\",\"preset\":")
        .str(&a.preset);
    o.raw(",\"files\":")
        .num(a.files as f64)
        .raw(",\"groups\":[");
    for (k, g) in a.groups.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" })
            .raw("{\"id\":")
            .str(&g.id)
            .raw(",\"preset\":")
            .str(&g.preset);
        o.raw(",\"reason\":")
            .str(&g.reason)
            .raw(",\"count\":")
            .num(g.files.len() as f64);
        o.raw(",\"acquisition\":")
            .str(&g.acquisition)
            .raw(",\"resolution\":")
            .str(&g.resolution);
        o.raw(",\"polarity\":")
            .num(f64::from(g.polarity))
            .raw(",\"lc\":")
            .str(&g.lc);
        o.raw(",\"ok\":").raw(if g.problems.is_empty() {
            "true"
        } else {
            "false"
        });
        o.raw(",\"files\":[");
        for (i, f) in g.files.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).str(f);
        }
        o.raw("],\"roles\":[");
        for (i, r) in g.roles.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" })
                .raw("{\"file\":")
                .str(&r.file)
                .raw(",\"role\":")
                .str(&r.role);
            o.raw(",\"doubtful\":")
                .raw(if r.doubtful { "true" } else { "false" })
                .raw("}");
        }
        o.raw("],\"decisions\":[");
        for (i, d) in g.decisions.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" })
                .raw("{\"instance\":")
                .str(&d.instance)
                .raw(",\"param\":")
                .str(&d.param);
            o.raw(",\"value\":")
                .str(&d.value)
                .raw(",\"unit\":")
                .str(&d.unit)
                .raw(",\"origin\":")
                .str(d.origin);
            o.raw(",\"reason\":").str(&d.reason).raw("}");
        }
        o.raw("],\"notes\":[");
        for (i, n) in g.notes.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).str(n);
        }
        o.raw("],\"problems\":[");
        for (i, (inst, key)) in g.problems.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" })
                .raw("{\"instance\":")
                .str(inst)
                .raw(",\"error_key\":")
                .str(key)
                .raw("}");
        }
        o.raw("],\"samples\":").raw(g.samples_json.trim());
        o.raw(",\"plan\":").raw(plan_json(&g.plan).trim()).raw("}");
    }
    o.raw("],\"skipped\":[");
    for (i, s) in a.skipped.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"file\":")
            .str(&s.file)
            .raw(",\"reason\":")
            .str(s.reason);
        o.raw(",\"detail\":").str(&s.detail).raw("}");
    }
    o.raw("]}\n");
    o.0
}
