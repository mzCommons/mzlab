//! A written mzML whose record says what the read lacked. The record (`mzLab conversion/1`) is at the head of the file, and a reader that finds a damaged
//! scan only when it decodes it knows its losses after the file is written: the file is then written once more.
use std::io::Write;

use super::Conversion;
use crate::error::Result;
use crate::readers::Reader;

impl Conversion<'_> {
    /// `write_counted` for an output that can be started again: `open(again)` gives it empty, with `again` true for the second time. A run read with no
    /// new loss is written once, with the same bytes as `write_counted`.
    pub fn write_whole<W: Write>(
        &self,
        l: &mut dyn Reader,
        c: usize,
        open: &mut dyn FnMut(bool) -> Result<W>,
        progress: &mut dyn FnMut(usize, usize),
    ) -> Result<(W, (usize, usize))> {
        if c >= l.samples().len() {
            return self.write_counted(l, c, open(false)?, progress);
        }
        let before = l.losses(c)?;
        let (w, flagged) = self.write_counted(l, c, open(false)?, progress)?;
        if l.losses(c)? == before {
            return Ok((w, flagged));
        }
        // closed before the output is opened again
        drop(w);
        self.write_counted(l, c, open(true)?, progress)
    }
}
