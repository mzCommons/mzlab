//! Measure candidate traces one treated file at a time, retaining only the support per row.
use super::*;
use mzlab_core::peakq::local_evidence::{Evidence, Support};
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
    let (support, best) = measure(tp, aligned, hypo.registry.polarity, sources)?;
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
    tp.record_background(&best);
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
) -> Result<(Vec<Support>, Vec<Option<Evidence>>)> {
    if treated.is_empty() || table.meta.len() != table.len() {
        return Ok(Default::default());
    }
    let look = mzlab_feat::row::Look {
        tol: mzlab_feat::rowlook::DEFAULT_PPM,
        pol: Some(polarity),
    };
    let mut support = vec![Support::NoProminence; table.len()];
    let mut best: Vec<Option<Evidence>> = vec![None; table.len()];
    for &file in treated {
        if file >= table.n_files {
            return Ok(Default::default());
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
            best[r] = match (best[r], e) {
                (Some(a), Some(b)) => Some(a.higher(b)),
                (a, b) => a.or(b),
            };
        }
    }
    Ok((support, best))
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

#[test]
fn indexed_treated_files_keep_a_transient_peak_at_its_own_apex() {
    use mzlab_core::elements::{ion_mz, mass, parse_formula};
    use mzlab_core::mzml::Spectrum;
    use mzlab_core::mzmlwrite::{Header, MzmlWriter};
    use mzlab_feat::table::RowQ;
    use Support::*;

    let mz = ion_mz(mass(&parse_formula("C8H8O2").unwrap()), "[M+H]+").unwrap();
    // Equal area over the sampled window, with the same endpoints. The
    // transient and the isolated spike redistribute the same baseline counts.
    let mut open = |file: usize| {
        let mut writer = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
        writer.open_spectra(17).unwrap();
        for i in 0..17 {
            let delta = match (file, i) {
                (0, _) | (_, 0 | 16) => 0.,
                (1, 7 | 9) => 2.,
                (1, 8) => 8.,
                (2, 8) => 14.,
                _ => -1.,
            };
            writer
                .spectrum(&Spectrum {
                    index: i,
                    id: format!("scan={}", i + 1),
                    level: 1,
                    rt: 1.5 + i as f64 / 16.,
                    polarity: 1,
                    mz: vec![mz],
                    intensity: vec![(16. + delta) / 1024.],
                    ..Default::default()
                })
                .unwrap();
        }
        writer.close_spectra().unwrap();
        let mut bytes = writer.finish().unwrap();
        let size = bytes.len() as u64;
        let prepared = mzlab_core::upload::prepare(&mut bytes, size, "treated.mzML").unwrap();
        let (data, _) =
            mzlab_core::mzidx::build_mzml_to_vec(&prepared.table, &bytes, 64 << 20).unwrap();
        let len = data.len() as u64;
        Ok(Index::open(data, len).unwrap())
    };
    let mut table = Aligned {
        n_files: 4,
        mz: vec![mz],
        rt: vec![3.],
        apex_rt: vec![2., 2., 2., f32::NAN],
        ..Default::default()
    };
    table.meta.push(&RowQ {
        rt_lo: 2.75,
        rt_hi: 3.25,
        ..RowQ::NONE
    });
    let tp = TpBlock {
        status: vec![ST_UNEXPLAINED],
        ..Default::default()
    };
    let mut src = RowSources {
        ranking: None,
        stored: &mut Vec::<Vec<u8>>::new(),
        open: &mut open,
        ions: None,
    };
    let mut support = |files: &[usize]| measure(&tp, &table, 1, (&mut src, files)).unwrap().0;
    assert_eq!(support(&[0]), [NoProminence]);
    assert_eq!(support(&[0, 3]), [Uncertain]);
    assert_eq!(support(&[0, 2]), [Uncertain]);
    assert_eq!(support(&[0, 3, 1]), [Coherent]);
    assert_eq!(support(&[1, 3, 0]), [Coherent]);
}
