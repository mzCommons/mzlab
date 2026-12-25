//! The `site` and `drawing` keys of the block `interp/1` of a row (see `site.rs` and `drawing.rs`).

use mzlab_core::json::{round, Out};

use super::build::RowInterp;
use super::drawing::Drawing;
use super::site::SiteReport;

fn votes(o: &mut Out, s: &SiteReport) {
    o.raw("[");
    for (i, v) in s.votes.iter().enumerate() {
        o.raw(if i > 0 { ",{\"id\":" } else { "{\"id\":" })
            .int(v.id as i64)
            .raw(",\"kind\":")
            .str(&v.kind)
            .raw(",\"status\":")
            .str(v.status);
        o.raw(",\"atoms\":");
        o.indices(&v.atoms);
        o.raw(",\"group\":");
        match &v.group {
            Some(g) => o.str(g),
            None => o.raw("null"),
        };
        o.raw(",\"n_support\":")
            .int(v.n_support as i64)
            .raw(",\"n_against\":")
            .int(v.n_against as i64);
        o.raw(",\"support\":").num(round(v.support, 3)).raw("}");
    }
    o.raw("]");
}

/// The JSON of a `SiteReport` alone, as it stands in the key `site` of a row.
pub fn site_json(s: &SiteReport) -> String {
    let mut o = Out::default();
    site(&mut o, s);
    o.0
}

fn site(o: &mut Out, s: &SiteReport) {
    o.raw("{\"transform\":")
        .str(&s.transform)
        .raw(",\"confidence\":")
        .str(s.confidence)
        .raw(",\"reasons\":");
    o.strs(&s.reasons);
    o.raw(",\"source\":")
        .str(s.source)
        .raw(",\"informative\":")
        .int(s.informative as i64);
    o.raw(",\"margin\":");
    match s.margin {
        Some(m) => o.num(round(m, 2)),
        None => o.raw("null"),
    };
    o.raw(",\"classes\":");
    votes(o, s);
    o.raw(",\"region\":");
    match &s.region {
        Some((n, a)) => {
            o.raw("{\"name\":").str(n).raw(",\"atoms\":");
            o.indices(a);
            o.raw("}")
        }
        None => o.raw("null"),
    };
    o.raw(",\"retained\":");
    match &s.retained {
        Some((a, d)) => {
            o.raw("{\"atoms\":");
            o.indices(a);
            o.raw(",\"text\":").str(d).raw("}")
        }
        None => o.raw("null"),
    };
    o.raw(",\"proposal\":{\"sublevel\":")
        .str(s.sublevel)
        .raw(",\"why\":")
        .str(s.why)
        .raw("}}");
}

/// The JSON of a `Drawing` alone, as it stands in the key `drawing` of a row.
pub fn drawing_json(d: &Drawing) -> String {
    let mut o = Out::default();
    drawing(&mut o, d);
    o.0
}

fn drawing(o: &mut Out, d: &Drawing) {
    o.raw("{\"mode\":").str(d.mode).raw(",\"atoms\":");
    o.indices(&d.atoms);
    o.raw(",\"ends\":");
    o.indices(&d.ends);
    o.raw(",\"lost\":");
    o.indices(&d.lost);
    o.raw(",\"sub\":null,\"highlight\":");
    o.indices(&d.highlight);
    o.raw(",\"kept\":");
    o.indices(&d.kept);
    o.raw(",\"zones\":[");
    for (i, z) in d.zones.iter().enumerate() {
        o.raw(if i > 0 { ",{\"atoms\":" } else { "{\"atoms\":" });
        o.indices(&z.atoms);
        o.raw(",\"support\":")
            .num(round(z.support, 3))
            .raw(",\"class\":")
            .int(z.class as i64)
            .raw("}");
    }
    o.raw("],\"added\":");
    match d.added {
        Some(e) => o.str(e),
        None => o.raw("null"),
    };
    o.raw(",\"kind\":");
    match &d.kind {
        Some(k) => o.str(k),
        None => o.raw("null"),
    };
    o.raw(",\"delta\":")
        .str(&d.delta)
        .raw(",\"label\":")
        .str(&d.label)
        .raw(",\"uncertainty\":")
        .str(d.uncertainty)
        .raw(",\"fallback\":");
    match d.fallback {
        Some(f) => o.str(f),
        None => o.raw("null"),
    };
    o.raw("}");
}

/// `,"site":{..},"drawing":{..}` of a row (both null when the row has none).
pub fn write(o: &mut Out, r: &RowInterp) {
    o.raw(",\"site\":");
    match &r.site {
        Some(s) => site(o, s),
        None => {
            o.raw("null");
        }
    };
    o.raw(",\"drawing\":");
    match &r.drawing {
        Some(d) => drawing(o, d),
        None => {
            o.raw("null");
        }
    };
}
