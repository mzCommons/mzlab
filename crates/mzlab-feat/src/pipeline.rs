//! The whole per-file analysis: traces, quality, isotopologues, MS2 with purity.

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};

use crate::align_mzmine::{IsoFinder, IsoGrouper};
use crate::detect_route::detect_with;
use crate::isotopes::group;
use crate::ms2::{link, Ms2Links};
use crate::prof::time;
use crate::quality::assess;
use crate::resolve::{assess_and_resolve, mark_mixtures};
use crate::table::FileFeatures;
use crate::trace::Params;

/// The old path of `Steps`, which lives in `pipeline_steps` so that the recipe does not depend on the pipeline.
pub use crate::pipeline_steps::Steps;

/// `trace::detect`, then the quality of every peak, the isotope groups and the MS2 scans linked to the peaks.
pub fn analyse<R: ReadAt>(
    index: &mut Index<R>,
    p: &Params,
    s: &Steps,
) -> Result<(FileFeatures, Ms2Links)> {
    analyse_with(index, p, s, &mut |_, _| {})
}

/// `analyse` telling `progress(done, total)` how far the detection is; the result is the same with any `progress`.
pub fn analyse_with<R: ReadAt>(
    index: &mut Index<R>,
    p: &Params,
    s: &Steps,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<(FileFeatures, Ms2Links)> {
    let mut f = time("detect: traces", || detect_with(index, p, progress))?;
    let mut multi = time("detect: quality + resolve", || {
        // the local-minimum resolver of `adap_localmin` has already cut the traces
        if s.split && !matches!(p.peak, crate::centwave::Peak::Adap(_)) {
            Ok(assess_and_resolve(index, &mut f, p, &s.quality, &s.resolve)?.multi)
        } else {
            assess(index, &mut f, p, &s.quality)?;
            Ok::<_, mzlab_core::error::Error>(Vec::new())
        }
    })?;
    if p.min_width > 0.0 || p.min_snr > 0.0 {
        crate::lrnoise::reject(&mut f, &mut multi, p);
    }
    if p.min_sigma > 0.0 {
        time("detect: evidence", || {
            crate::evidence::reject(index, &mut f, &mut multi, p, &s.quality)
        })?;
    }
    time("detect: lost tops", || {
        crate::topmark::mark(index, &mut f, p)
    })?;
    time("detect: isotopes", || isotopes(index, &mut f, p, s))?;
    let links = time("detect: ms2 links", || link(index, &mut f, p, &s.ms2))?;
    time("detect: mixtures", || {
        mark_mixtures(index, &mut f, &links, &multi, p, &s.resolve)
    })?;
    Ok((f, links))
}

/// The isotope groups of one file: the averagine grouping of `isotopes.rs`, or the isotope grouper or finder of mzmine when chosen.
pub(crate) fn isotopes<R: ReadAt>(
    index: &mut Index<R>,
    f: &mut FileFeatures,
    p: &Params,
    s: &Steps,
) -> Result<()> {
    if s.use_finder {
        finder(index, f, p, &s.finder)
    } else if s.use_grouper {
        grouper(f, &s.grouper)
    } else {
        group(f, &s.iso)
    }
}

#[cfg(feature = "untargeted")]
fn grouper(f: &mut FileFeatures, g: &IsoGrouper) -> Result<()> {
    crate::untargeted::flow_iso::group(f, g)
}

#[cfg(not(feature = "untargeted"))]
fn grouper(_: &mut FileFeatures, _: &IsoGrouper) -> Result<()> {
    Err(mzlab_core::error::Error::new("error.badRecipe"))
}

#[cfg(feature = "untargeted")]
fn finder<R: ReadAt>(
    index: &mut Index<R>,
    f: &mut FileFeatures,
    p: &Params,
    s: &IsoFinder,
) -> Result<()> {
    crate::untargeted::flow_isofinder::group(index, f, p.polarity, s)
}

#[cfg(not(feature = "untargeted"))]
fn finder<R: ReadAt>(
    _: &mut Index<R>,
    _: &mut FileFeatures,
    _: &Params,
    _: &IsoFinder,
) -> Result<()> {
    Err(mzlab_core::error::Error::new("error.badRecipe"))
}
