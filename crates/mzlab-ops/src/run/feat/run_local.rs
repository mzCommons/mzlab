//! Measure candidate traces one treated file at a time, retaining only the support per row.
use super::*;
use mzlab_core::peakq::local_evidence::Support;
use mzlab_feat::tp::{ST_TP, ST_UNEXPLAINED};

pub(super) fn rank<O: ReadAt>(
    tp: &mut TpBlock,
    hypo: &HypoRun,
    (mz, k): (f64, &Ranking),
    aligned: &Aligned,
    seen: &RowMeasures,
    family: &[bool],
    sources: (&mut RowSources<O>, &[usize]),
) -> Result<()> {
    let support = measure(tp, aligned, hypo.registry.polarity, sources)?;
    tp.rank_with_support(
        &Rank {
            aligned,
            hyps: &hypo.registry.hyps,
            formula: &hypo.parent,
            mz,
            spec: seen.parent.as_ref(),
            polarity: hypo.registry.polarity,
            pieces: &k.pieces,
            spectra: &|r| seen.spectra.get(r)?.as_ref().map(|s| &s.0),
            m1: &seen.m1,
            min_score: k.min_score,
            family,
        },
        &support,
    );
    Ok(())
}

fn combine(previous: Support, next: Support) -> Support {
    use Support::*;
    match (previous, next) {
        (Coherent, _) | (_, Coherent) => Coherent,
        (NoProminence, NoProminence) => NoProminence,
        _ => Uncertain,
    }
}

fn measure<O: ReadAt>(
    tp: &TpBlock,
    table: &Aligned,
    polarity: i8,
    (src, treated): (&mut RowSources<O>, &[usize]),
) -> Result<Vec<Support>> {
    if treated.is_empty() || table.meta.len() != table.len() {
        return Ok(Vec::new());
    }
    let look = mzlab_feat::row::Look {
        tol: mzlab_feat::rowlook::DEFAULT_PPM,
        pol: Some(polarity),
    };
    let mut support = vec![Support::NoProminence; table.len()];
    for &file in treated {
        if file >= table.n_files {
            return Ok(Vec::new());
        }
        let mut index = None;
        for (r, &status) in tp.status.iter().enumerate() {
            if !matches!(status, ST_TP | ST_UNEXPLAINED) || support[r] == Support::Coherent {
                continue;
            }
            let meta = table.meta.get(r);
            let rt = table.rt[r];
            let left = rt - f64::from(meta.rt_lo);
            let right = f64::from(meta.rt_hi) - rt;
            let radius = left.max(right);
            let centre = f64::from(table.apex_rt[r * table.n_files + file]);
            if !(left > 0.0 && right > 0.0 && radius.is_finite() && centre.is_finite()) {
                support[r] = Support::Uncertain;
                continue;
            }
            let ix = match &mut index {
                Some(ix) => ix,
                None => index.insert((src.open)(file)?),
            };
            let window = (centre - 2.0 * radius, centre + 2.0 * radius);
            let e =
                mzlab_feat::row::local_evidence(ix, table.mz[r], &look, centre, radius, window)?;
            support[r] = combine(support[r], e.map_or(Support::Uncertain, |x| x.support()));
        }
    }
    Ok(support)
}

#[test]
fn only_unanimous_measured_background_blocks_promotion() {
    use Support::*;
    assert_eq!(combine(NoProminence, NoProminence), NoProminence);
    for other in [Coherent, Uncertain] {
        assert_eq!(combine(NoProminence, other), other);
        assert_eq!(combine(other, NoProminence), other);
        assert_eq!(combine(Coherent, other), Coherent);
    }
}
