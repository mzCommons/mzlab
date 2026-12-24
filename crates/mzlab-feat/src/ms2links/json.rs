//! The `ms2links/1` text: the parameters, the files with their SHA-256 and m/z window, the links (sorted by row, file, CE), the decisions with their
//! outcome and the log of the automatic choices (actor `auto`). The schema is `docs/schemi/ms2links-1.json`.

use mzlab_core::json::{round, Out};

use super::{apex, ce_key, nominal, r4, same_polarity, Row, Run};
use crate::sortc::SortC;

fn params(o: &mut Out, r: &Run) {
    let p = &r.params;
    o.raw("\"params\":{\"tol_ppm\":")
        .num(p.tol_ppm)
        .raw(",\"tol_da\":")
        .opt(p.tol_da);
    o.raw(",\"rt_window\":").num(p.rt_window).raw("}");
}

fn files(o: &mut Out, r: &Run) {
    o.raw(",\"files\":[");
    for (k, f) in r.files.iter().enumerate() {
        let linked: usize = r
            .links
            .iter()
            .filter(|l| l.file == k)
            .map(|l| l.scans.len())
            .sum();
        o.raw(if k > 0 { "," } else { "" })
            .raw("{\"file\":")
            .str(&f.name)
            .raw(",\"sha256\":")
            .str(&f.sha256);
        o.raw(",\"kind\":")
            .str(if f.dda { "dda" } else { "ms2" })
            .raw(",\"ms2_scans\":")
            .int(f.scans.len() as i64);
        let other = f
            .scans
            .iter()
            .filter(|s| !same_polarity(r.polarity, s.polarity))
            .count();
        o.raw(",\"linked_scans\":")
            .int(linked as i64)
            .raw(",\"other_polarity_scans\":")
            .int(other as i64)
            .raw(",\"tol\":")
            .num(f.tol.0)
            .raw(",\"tol_unit\":")
            .str(f.tol.1)
            .raw("}");
    }
    o.raw("]");
}

fn links(o: &mut Out, r: &Run) {
    let mut order: Vec<usize> = (0..r.links.len()).collect();
    order.sortc_by(|&a, &b| {
        let (x, y) = (&r.links[a], &r.links[b]);
        (x.row, x.file, ce_key(x.ce)).cmp(&(y.row, y.file, ce_key(y.ce)))
    });
    o.raw(",\"links\":[");
    for (n, &i) in order.iter().enumerate() {
        let l = &r.links[i];
        let (f, Row { id, mz, rt, .. }) = (&r.files[l.file], r.rows[l.row]);
        let top = apex(f, l);
        // the isotopes of the row, else what the scan declares
        let charge = match r.charges[l.row] {
            0 => top.charge,
            z => z,
        };
        let (m, ion) = nominal(top.prec, top.polarity, charge);
        o.raw(if n > 0 { "," } else { "" })
            .raw("{\"row\":")
            .int(i64::from(id))
            .raw(",\"mz\":")
            .num(round(mz, 5));
        o.raw(",\"rt\":")
            .num(r4(rt))
            .raw(",\"file\":")
            .str(&f.name)
            .raw(",\"precursor\":")
            .num(round(top.prec, 5));
        o.raw(",\"ce\":")
            .opt(l.ce)
            .raw(",\"polarity\":")
            .int(i64::from(top.polarity))
            .raw(",\"apex_rt\":")
            .num(r4(top.rt));
        o.raw(",\"n_scans\":")
            .int(l.scans.len() as i64)
            .raw(",\"scans\":[");
        for (j, &s) in l.scans.iter().enumerate() {
            o.raw(if j > 0 { "," } else { "" }).int(f.scans[s].number);
        }
        o.raw("],\"dmz\":")
            .num(round(top.prec - mz, 5))
            .raw(",\"drt\":")
            .num(r4(top.rt - f.row(&r.rows, l.row).rt));
        o.raw(",\"ion\":")
            .str(&ion)
            .raw(",\"nominal_mass\":")
            .int(m);
        o.raw(",\"n_parity\":")
            .str(if m % 2 == 0 { "even" } else { "odd" });
        o.raw(",\"by\":")
            .str(if l.user { "user" } else { "auto" })
            .raw("}");
    }
    o.raw("]");
}

fn decisions(o: &mut Out, r: &Run) {
    o.raw(",\"decisions\":[");
    for (i, a) in r.decisions.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" });
        super::decide::write(o, &a.d);
        // the outcome goes inside the same object: drop its closing brace
        o.0.pop();
        o.raw(",\"applied\":")
            .raw(if a.applied { "true" } else { "false" })
            .raw(",\"why\":")
            .str(a.why)
            .raw("}");
    }
    o.raw("]");
}

/// The automatic choices: the m/z window of each file and the ion assumed for the parity.
fn log(o: &mut Out, r: &Run) {
    o.raw(",\"log\":[");
    let mut first = true;
    let mut sep = |o: &mut Out| {
        o.raw(if first { "" } else { "," });
        first = false;
    };
    for f in &r.files {
        let why = match f.tol.1 {
            "ppm" => "tol_ppm: the index records high-resolution survey scans",
            "Da" if r.params.tol_da.is_none() => "time-of-flight survey scans: the instrument writes the ion it picked before the last calibration",
            "Da" => "tol_da set",
            _ => "unit-resolution index and no tol_da: the Q1 unit isolation window",
        };
        sep(o);
        o.raw("{\"actor\":\"auto\",\"file\":")
            .str(&f.name)
            .raw(",\"choice\":\"tol\",\"value\":")
            .num(f.tol.0);
        o.raw(",\"unit\":")
            .str(f.tol.1)
            .raw(",\"why\":")
            .str(why)
            .raw("}");
    }
    if !r.links.is_empty() {
        sep(o);
        o.raw("{\"actor\":\"auto\",\"file\":null,\"choice\":\"n_parity\",\"value\":null,\"unit\":null,\"why\":\"(de)protonated ion assumed, with the charge of the isotopes, else the one the scan declares, else 1; apex = scan with the highest TIC\"}");
    }
    o.raw("]");
}

pub(crate) fn text(r: &Run) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"ms2links/1\",");
    params(&mut o, r);
    files(&mut o, r);
    links(&mut o, r);
    decisions(&mut o, r);
    log(&mut o, r);
    o.raw("}\n");
    o.0
}
