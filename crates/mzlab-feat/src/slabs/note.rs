//! What the record of an alignment says of its RT correction, read again from the stored peaks: the map `rtwarp` fits on them, by the way (`route`) the
//! alignment takes under the same budget, so the anchors are the ones of the run. The page and `flow run` call it through `run_meta::rt_warp_note`.

use super::*;

/// The map of RT the alignment of `r` fits on the stored series `src`. `None` when `r` asks for no correction or joins as mzmine does.
pub fn warp_map_stored(
    src: &mut dyn Stored,
    budget: &MemBudget,
    r: &Recipe,
) -> Result<Option<RtMap>> {
    if !r.align.warp.on() || r.join.is_some() {
        return Ok(None);
    }
    let rt = &match r.mode {
        Mode::Ion => r.series_rt(),
        Mode::Family => r.align.rt,
    };
    let mut s = survey(src, budget)?;
    let _all = budget.reserve("align", s.all.len() * 8)?;
    // the slabs give the same map in less memory, but they need rows listed by m/z and never recentre
    let recentres = r.is_lr() && r.screen.recenter != crate::lrscreen::Switch::Off;
    let way = route(&s.rows, r, budget.left(), s.sorted);
    if way.via == Via::Memory && (recentres || !s.sorted) {
        let _g = budget.reserve("align", way.bytes)?;
        return in_memory_map(src, r, rt).map(Some);
    }
    if !s.sorted {
        return Ok(None);
    }
    let cuts = cuts(&mut s.all, slab_rows(budget.left() / 4), r.align.ion.ppm);
    first_map(src, &cuts, budget, r, rt, Plan::default()).map(Some)
}

/// The map of an alignment in memory, on the m/z the recipe recentres (`series::align_rows`). The run has already logged the shifts, so nothing is logged.
fn in_memory_map(src: &mut dyn Stored, r: &Recipe, rt: &RtParams) -> Result<RtMap> {
    let mut quiet = r.clone();
    quiet.screen.evidence = None;
    let files = lean_all(src, r)?;
    let refs: Vec<&FileFeatures> = files.iter().collect();
    let shifted = crate::lrscreen_recenter::recentred(&refs, &quiet)?;
    let refs = match &shifted {
        Some(v) => v.iter().collect(),
        None => refs,
    };
    crate::rtwarp::warp_map(&refs, &r.align.ion, rt, &r.align.warp)
}
