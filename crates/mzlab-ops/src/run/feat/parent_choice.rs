//! What the record says when the parent was one of several comparable rows: the time taken, the others, and whether the products change with another one.

use super::parent_check::Chosen;
use mzlab_core::error::Result;
use mzlab_core::json::Out;
use mzlab_feat::store::{read_table_from, Slice};
use mzlab_feat::tp::ST_TP;

/// The other candidates the products are worked out for; a further one is named with its time only.
const RUN_OTHERS: usize = 2;

/// A mass error in ppm to three decimals, so the same value is written on every platform.
fn round3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0 + 0.0
}

/// The rows of a table with `tp/2` that are products (their positions), sorted.
pub(super) fn products(table: &[u8]) -> Result<Vec<u32>> {
    let (t, _) = read_table_from(&mut Slice(table), table.len() as u64)?;
    Ok((0..t.tp.status.len() as u32)
        .filter(|&r| t.tp.status[r as usize] == ST_TP)
        .collect())
}

/// The `parent_choice` member of the pairing document: `{"rt", "by", "products", "differs", "alternatives": [{"rt", "products", "differs"}]}`, or None when
/// the parent was the only candidate. `by` is `given` when the time came from the card (the nearest candidate), else `area` (the largest at time zero).
/// `raw` with `raw_rt`: the time of the card fits no row once the runs are aligned and fits the peak of this one as recorded, so `rt` is its aligned time.
/// With a mass calibration uncertainty (`Chosen::mass`; the plan's, else the one the check of the files gave) the record adds `"unc_ppm"`, `"unc_from"` (`given` or
/// `calibration`) and `"ppm"` (the mass error of the chosen row) after `by`, even for a single candidate, and
/// `"ppm"` to each alternative: the user sees if the choice rests on a mass that fits the calibration.
/// `main` is the products of the chosen time; `run` gives the products worked out for another time: the first `RUN_OTHERS` alternatives are counted and
/// compared with the chosen ones (`differs`: not the same rows); the others are listed with their time only (`products` and `differs` null).
pub(super) fn of(
    chosen: &Chosen,
    main: &[u32],
    mut run: impl FnMut(f64) -> Result<Vec<u32>>,
) -> Result<Option<String>> {
    if chosen.others.is_empty() && chosen.raw.is_none() && chosen.mass.is_none() {
        return Ok(None);
    }
    let mut alts: Vec<(f64, Option<(usize, bool)>)> = Vec::new();
    for (i, &rt) in chosen.others.iter().enumerate() {
        if i >= RUN_OTHERS {
            alts.push((rt, None));
            continue;
        }
        let other = run(rt)?;
        alts.push((rt, Some((other.len(), other != main))));
    }
    let any = alts.iter().any(|a| a.1.is_some_and(|x| x.1));
    let mut o = Out::default();
    o.raw("{\"rt\":").num(chosen.rt);
    let by = match (chosen.raw, chosen.given) {
        (Some(_), _) => "raw",
        (None, true) => "given",
        (None, false) => "area",
    };
    o.raw(",\"by\":").str(by);
    if let Some(m) = &chosen.mass {
        o.raw(",\"unc_ppm\":").num(m.unc);
        o.raw(",\"unc_from\":").str(m.from);
        o.raw(",\"ppm\":").num(round3(m.ppm));
    }
    if let Some(rt) = chosen.raw {
        o.raw(",\"raw_rt\":").num(rt);
    }
    o.raw(",\"products\":").num(main.len() as f64);
    o.raw(",\"differs\":")
        .raw(if any { "true" } else { "false" });
    o.raw(",\"alternatives\":[");
    for (i, (rt, r)) in alts.iter().enumerate() {
        if i > 0 {
            o.raw(",");
        }
        o.raw("{\"rt\":").num(*rt);
        if let Some(ppm) = chosen.mass.as_ref().and_then(|m| m.others.get(i)) {
            o.raw(",\"ppm\":").num(round3(*ppm));
        }
        match r {
            Some((n, d)) => o
                .raw(",\"products\":")
                .num(*n as f64)
                .raw(",\"differs\":")
                .raw(if *d { "true" } else { "false" }),
            None => o.raw(",\"products\":null,\"differs\":null"),
        };
        o.raw("}");
    }
    o.raw("]}");
    Ok(Some(o.0))
}

/// The `tp-pairing/1` document of a link: the notes of the samples, and `parent_choice` when the parent was one of several comparable rows (`LinkRun::choice`).
/// The bytes `flow run` writes as the `pairing` output, in the site, the app and the CLI.
pub fn pairing_of(notes: &[mzlab_core::samples::PairNote], choice: Option<&str>) -> String {
    attach(mzlab_core::samples::pairing_doc(notes), choice)
}

/// `doc` (a JSON object) with the member `parent_choice` added at its end; the same text when the parent was the only candidate, so a run without a choice
/// keeps its bytes.
pub(super) fn attach(doc: String, choice: Option<&str>) -> String {
    match (choice, doc.trim_end().strip_suffix('}')) {
        (Some(c), Some(head)) => format!("{head},\"parent_choice\":{c}}}"),
        _ => doc,
    }
}

#[cfg(test)]
#[path = "parent_choice_tests.rs"]
mod tests;
