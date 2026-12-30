//! The alignment of the browser with its gap filling handed out to other workers (`slabs::split`): `begin` to the context, `Held::finish` to the file.

use mzlab_core::budget::{MemBudget, WriteAt};
use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_feat::facts::FileFacts;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::series::FillOpen;
use mzlab_feat::slabs::split::{begin, Begun, Pending};
use mzlab_feat::slabs::Stored;
use mzlab_feat::spill::Spill;
use mzlab_feat::store::{write_table_to, Origin};

use super::origin_of;

/// An alignment waiting for the cells of its files.
pub struct Held {
    pending: Box<Pending>,
    origin: Origin,
}

/// `align_to_spilling` that hands the gap filling out when it can be split: `None` when the table is already written to `sink`.
#[allow(clippy::too_many_arguments)]
pub fn align_begin<R: ReadAt, W: WriteAt>(
    src: &mut dyn Stored,
    budget: &MemBudget,
    r: &Recipe,
    facts: Vec<FileFacts>,
    open: impl FnMut(usize) -> Result<Index<R>>,
    sink: &mut W,
    spill: Option<&mut dyn Spill>,
    fill: Option<&FillOpen<R>>,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Option<Held>> {
    let mut origin = origin_of(src)?;
    origin.facts = facts;
    let r = &mzlab_feat::mztol::resolved(src, r.clone())?;
    Ok(match begin(src, budget, r, open, spill, fill, progress)? {
        Begun::Done(table) => {
            write_table_to(sink, &table, r, &origin, &mut (&[][..]))?;
            None
        }
        Begun::Pending(pending) => Some(Held { pending, origin }),
    })
}

impl Held {
    pub fn files(&self) -> usize {
        self.pending.files()
    }

    pub fn context(&self) -> Vec<u8> {
        self.pending.context()
    }

    /// Applies the cells of every file and writes the table to `sink`: the bytes of `align_to_spilling`.
    pub fn finish<W: WriteAt>(
        self,
        src: &mut dyn Stored,
        cells: &[Vec<u8>],
        sink: &mut W,
    ) -> Result<()> {
        let (table, r) = self.pending.finish(src, cells)?;
        write_table_to(sink, &table, &r, &self.origin, &mut (&[][..]))
    }
}
