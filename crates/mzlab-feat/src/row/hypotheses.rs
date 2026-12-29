//! Group sidecar for interpreted products. Use the exact spectrum selected by row traces.
use crate::chem::tp_rank::Resolution;
use crate::chem::tp_structures::{GroupHypotheses, IonSpectrum};
use crate::interp::{Inputs, Output};
use crate::tp::{NO_PARENT, ST_TP};
use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};

/// No document when the parent has no usable graph. No fallback from a family
/// member to a different ion's spectrum.
pub fn document<R: ReadAt>(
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
    let resolution = if crate::nature::of_indexes(indexes).unit {
        Resolution::Unit
    } else {
        Resolution::High
    };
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
    let spectrum = IonSpectrum {
        adduct: &input.parent.adduct,
        own: true,
        peaks: &parent,
    };
    let Ok(mut group) =
        GroupHypotheses::new(smiles, input.polarity > 0, resolution, Some(spectrum))
    else {
        return Ok(None);
    };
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
        let selected = peaks(row.row)?;
        group.add(
            row.id,
            &change.neutral_formula,
            IonSpectrum {
                adduct,
                own: true,
                peaks: &selected,
            },
        )?;
    }
    Ok(Some(group.finish()))
}
