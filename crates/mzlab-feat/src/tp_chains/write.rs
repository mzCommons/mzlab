//! The JSON of `tp.chains@1` (`tp-chains/1`): the counts, the series and one object per product with its cells per file.

use std::collections::BTreeSet;

use mzlab_core::json::{round, Out};

use super::{loss_text, Areas, Row, Series};

pub(super) fn document(limits: (f64, f64), rows: &[Row], series: &[Series], a: &Areas) -> String {
    let count = |state: &str| rows.iter().filter(|r| r.state == state).count() as i64;
    let mut o = Out::default();
    o.raw("{\"format\":\"tp-chains/1\",\"params\":{\"min_sn\":")
        .num(limits.0)
        .raw(",\"min_points\":")
        .num(limits.1)
        .raw("},\"counts\":{\"rows\":")
        .int(rows.len() as i64)
        .raw(",\"hits\":")
        .int(count("hit"))
        .raw(",\"signals\":")
        .int(signals(rows))
        .raw(",\"weak\":")
        .int(count("weak"))
        .raw(",\"series\":")
        .int(series.len() as i64)
        .raw("},\"files\":[");
    for (i, f) in a.files.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(f);
    }
    o.raw("],\"series\":[");
    for (i, s) in series.iter().enumerate() {
        write_series(&mut o, i, s);
    }
    o.raw("],\"rows\":[");
    for (i, r) in rows.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" });
        write_row(&mut o, r, a);
    }
    o.raw("]}\n");
    o.0
}

/// The measured targets that are a hit (several names can read one signal).
fn signals(rows: &[Row]) -> i64 {
    let hits = rows.iter().filter(|r| r.state == "hit");
    hits.map(|r| &r.target).collect::<BTreeSet<_>>().len() as i64
}

fn write_series(o: &mut Out, i: usize, s: &Series) {
    let (polymer, reaction, loss, ends) = &s.family;
    o.raw(if i > 0 { "," } else { "" })
        .raw("{\"series\":")
        .int(i as i64 + 1)
        .raw(",\"polymer\":")
        .str(polymer)
        .raw(",\"ends\":")
        .str(ends)
        .raw(",\"loss\":")
        .str(&loss_text(loss))
        .raw(",\"reaction\":")
        .str(reaction)
        .raw(",\"rt\":")
        .str(if s.rises { "rises" } else { "falls" })
        .raw(",\"present\":")
        .int(s.present as i64)
        .raw(",\"expected\":")
        .int(s.expected as i64)
        .raw(",\"own\":")
        .int(s.own as i64)
        .raw(",\"missing\":[");
    for (j, n) in s.missing.iter().enumerate() {
        o.raw(if j > 0 { "," } else { "" }).int(i64::from(*n));
    }
    o.raw("],\"members\":[");
    for (j, (n, rt, _)) in s.members.iter().enumerate() {
        o.raw(if j > 0 { "," } else { "" })
            .raw("{\"n\":")
            .int(i64::from(*n))
            .raw(",\"rt\":")
            .num(round(*rt, 4))
            .raw("}");
    }
    o.raw("]}");
}

fn write_row(o: &mut Out, r: &Row, a: &Areas) {
    o.raw("{\"polymer\":")
        .str(&r.polymer)
        .raw(",\"n\":")
        .int(i64::from(r.n))
        .raw(",\"ends\":")
        .str(&r.ends)
        .raw(",\"loss\":")
        .str(&loss_text(&r.loss))
        .raw(",\"reaction\":")
        .str(&r.reaction)
        .raw(",\"formula\":")
        .str(&r.formula)
        .raw(",\"adduct\":")
        .str(&r.adduct)
        .raw(",\"mz\":")
        .num(round(r.mz, 5));
    if let Some(rt) = r.rt {
        o.raw(",\"rt\":").num(round(rt, 4));
    }
    o.raw(",\"state\":").str(r.state);
    if r.series > 0 {
        o.raw(",\"series\":").int(r.series as i64);
    }
    o.raw(",\"shared\":")
        .int(r.shared as i64)
        .raw(",\"target\":")
        .str(&r.target);
    if let Some(row) = &r.feature {
        o.raw(",\"feature\":").str(row);
    }
    o.raw(",\"files\":[");
    for f in 0..a.files.len() {
        let cell = a.cells.get(&(f, r.target.clone())).cloned();
        let cell = cell.unwrap_or_default();
        o.raw(if f > 0 { "," } else { "" })
            .raw("{\"state\":")
            .str(cell.state);
        if let Some(area) = cell.area {
            o.raw(",\"area\":").num(round(area, 1));
        }
        o.raw("}");
    }
    o.raw("]}");
}
