//! What the hypothesis sidecar of the interpreted products is made from (`tp-hypotheses-input/1`): the parent, and for each product its formula, the rules
//! that generate that formula and the exact spectrum selected by row traces. `chem::tp_structures::sidecar` makes the document from it.
use crate::interp::{Inputs, Output};
use crate::tp::{NO_PARENT, ST_TP};
use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::Out;

fn peaks_json(o: &mut Out, peaks: &[(f64, f64)]) {
    o.raw("[");
    for (i, &(mz, v)) in peaks.iter().enumerate() {
        o.raw(if i > 0 { ",[" } else { "[" });
        o.num(mz).raw(",").num(v).raw("]");
    }
    o.raw("]");
}

/// Nothing when the parent has no structure. No fallback from a family member to a different ion's spectrum.
pub fn request<R: ReadAt>(
    input: &Inputs<'_>,
    output: &Output,
    indexes: &mut [Index<R>],
) -> Result<Option<String>> {
    let t = input.table;
    let Some(smiles) = input.parent.smiles.as_deref() else {
        return Ok(None);
    };
    if indexes.len() != t.n_files || t.meta.is_empty() || !matches!(input.polarity, -1 | 1) {
        return Ok(None);
    }
    let unit = crate::nature::of_indexes(indexes).unit;
    let mut peaks = |r: usize| -> Result<Vec<(f64, f64)>> {
        if t.meta
            .ms2_file
            .get(r)
            .is_none_or(|&k| k as usize >= t.n_files)
        {
            return Ok(Vec::new());
        }
        Ok(super::ms2::of(indexes, t, r, input.polarity)?
            .map(super::ms2::RowMs2::owned_peaks)
            .unwrap_or_default())
    };
    let parent = if t.tp.parent_row == NO_PARENT {
        Vec::new()
    } else {
        peaks(t.tp.parent_row as usize)?
    };
    let mut o = Out::default();
    o.raw("{\"schema\":\"tp-hypotheses-input/1\",\"smiles\":")
        .str(smiles)
        .raw(",\"positive\":")
        .raw(if input.polarity > 0 { "true" } else { "false" })
        .raw(",\"unit\":")
        .raw(if unit { "true" } else { "false" })
        .raw(",\"adduct\":")
        .str(&input.parent.adduct)
        .raw(",\"parent\":");
    peaks_json(&mut o, &parent);
    o.raw(",\"rows\":[");
    let mut first = true;
    for row in &output.rows {
        if t.tp.status[row.row] != ST_TP || row.on.is_some() {
            continue;
        }
        let Some(change) = row.change.first() else {
            continue;
        };
        let adduct = t
            .ident
            .ion
            .get(row.row)
            .and_then(|&code| {
                crate::rowident::adduct_names()
                    .get(usize::from(code).wrapping_sub(1))
                    .copied()
            })
            .unwrap_or("");
        o.raw(if first { "{" } else { ",{" });
        first = false;
        o.raw("\"id\":")
            .int(i64::from(row.id))
            .raw(",\"formula\":")
            .str(&change.neutral_formula)
            .raw(",\"adduct\":")
            .str(adduct)
            .raw(",\"rules\":[");
        for (i, rule) in rules(input, &change.neutral_formula).iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).str(rule);
        }
        o.raw("],\"peaks\":");
        peaks_json(&mut o, &peaks(row.row)?);
        o.raw("}");
    }
    o.raw("]}");
    Ok(Some(o.0))
}

/// The rules and cleavages of the generation that give this formula: evidence from the reaction, kept apart from what the MS2 shows.
fn rules(input: &Inputs<'_>, formula: &str) -> Vec<String> {
    let same = |f: &str| {
        mzlab_core::elements::parse_formula(f)
            .is_ok_and(|f| mzlab_core::elements::fmt(&f) == formula)
    };
    let mut out: Vec<String> = Vec::new();
    for h in input
        .hyps
        .iter()
        .filter(|h| h.sources.iter().any(|s| s == "rule" || s == "cleavage") && same(&h.formula))
    {
        for label in std::iter::once(&h.label).chain(&h.alternatives) {
            if !out.contains(label) {
                out.push(label.clone());
            }
        }
    }
    out
}
