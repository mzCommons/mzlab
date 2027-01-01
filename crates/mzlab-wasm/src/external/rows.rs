//! The rows of an external reader asked before its scans are decoded: a timsTOF module decodes every MS2 frame for the TIC of the whole
//! index, so its rows alone are asked until someone reads that column. Other formats answer the whole index.
use std::collections::hash_map::Entry;

use super::*;

impl<M: Module> ExternalReader<M> {
    pub(super) fn light_rows(&mut self, c: usize) -> Result<&[ScanEntry]> {
        let sums = matches!(self.format, Format::Altro("bruker-tdf" | "bruker-tsf"));
        if !sums || self.indexes.contains_key(&c) {
            return self.index(c);
        }
        if let Entry::Vacant(v) = self.rows.entry(c) {
            v.insert(Replies::index(&self.m.index_rows(c)?)?);
        }
        Ok(self.rows.get(&c).map_or(&[][..], Vec::as_slice))
    }
}
