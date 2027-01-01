//! What only a native run does: the gaps of the files are filled at the same time with the progress followed, and a file is detected in one pass.

use mzlab_core::budget::{MemBudget, WriteAt};
use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::slabs::{align_and_fill_progress, Stored};
use mzlab_feat::store::write_table_to;

use super::{facts_of, origin_of, source_sha256, write_file_to, Origin, Source};
use mzlab_feat::weakfile;

/// `align_to` filling the gaps of the files at the same time (native runs): `open` can be called from any thread. The same bytes.
pub fn align_to_par<R: ReadAt, W: WriteAt>(
    src: &mut dyn Stored,
    budget: &MemBudget,
    r: &Recipe,
    open: &(dyn Fn(usize) -> Result<Index<R>> + Sync),
    sink: &mut W,
) -> Result<()> {
    align_to_par_progress(src, budget, r, open, sink, &mut |_, _| {})
}

/// `align_to_par` telling `progress(done, total)` how far the alignment is (`slabs::align_and_fill_progress`: slabs, files of the weak tier, files
/// whose gaps are filled); the bytes are the same with any `progress`.
pub fn align_to_par_progress<R: ReadAt, W: WriteAt>(
    src: &mut dyn Stored,
    budget: &MemBudget,
    r: &Recipe,
    open: &(dyn Fn(usize) -> Result<Index<R>> + Sync),
    sink: &mut W,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<()> {
    let mut origin = origin_of(src)?;
    origin.facts = facts_of(src.count(), r.detect.polarity, &mut |k| open(k))?;
    let r = &mzlab_feat::mztol::resolved(src, r.clone())?;
    let (table, _) = align_and_fill_progress(src, budget, r, open, None, Some(open), progress)?;
    write_table_to(sink, &table, r, &origin, &mut (&[][..]))
}

/// `detect` and `detect_weak` of one file from one view of it, so a file that is centroided is centroided once (the same bytes as the two apart).
pub fn detect_both<'a, R: ReadAt>(
    index: &mut Index<R>,
    source: impl Into<Source<'a>>,
    r: &Recipe,
) -> Result<(Vec<u8>, Vec<u8>)> {
    let (f, weak) = mzlab_feat::series::analyse_with_weak(index, r)?;
    let s: Source = source.into();
    let o = Origin::of_file(s.name, source_sha256(index), s.original);
    let mut v = Vec::new();
    write_file_to(&mut v, &f, r, &o)?;
    Ok((v, weakfile::to_bytes(&weak, &r.weak_hash())))
}
