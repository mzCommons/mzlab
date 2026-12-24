//! A vendor run as the routes see it: the bytes of its shell and the reader behind them.

use mzlab_core::idxread::ReadAt;
use mzlab_core::iteminfo::facts_from;
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::readers::Reader;

struct Shell<'a> {
    bytes: Vec<u8>,
    l: &'a mut dyn Reader,
}

impl ReadAt for Shell<'_> {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> mzlab_core::Result<()> {
        self.bytes.read_at(off, buf)
    }
    fn reader(&mut self) -> Option<(&mut dyn Reader, usize)> {
        Some((&mut *self.l, 0))
    }
}

/// The unit of the mobility arrays that the file list shows: of the run read as it is, and of its mzML.
pub fn mobility_units(l: &mut dyn Reader) -> [Option<&'static str>; 2] {
    let mut text = Vec::new();
    mzlab_core::readers_mzml::write(l, 0, &mut text, &mut |_, _| {}).unwrap();
    let bytes = mzlab_core::readers_mzml::guscio(l, 0).unwrap();
    let size = bytes.len() as u64;
    let native = facts_from(&mut Mzml::new(Shell { bytes, l }, size), 0, 0, false).unwrap();
    let size = text.len() as u64;
    let mzml = facts_from(&mut Mzml::new(text, size), 0, 0, false).unwrap();
    [native.ims, mzml.ims]
}
