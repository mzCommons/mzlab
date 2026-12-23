//! The guard against a file whose MS1 scans have both polarities when the recipe chose none.

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::{Index, ReadAt};

/// A file with MS1 scans of both polarities is never read as one series: the user picks 1 or -1 (the error names the two scan counts).
pub(super) fn mixed_polarity<R: ReadAt>(ix: &Index<R>, polarity: Option<i8>) -> Result<()> {
    if polarity.is_some() {
        return Ok(());
    }
    match crate::nature::stated_polarities(ix) {
        (pos, neg) if pos > 0 && neg > 0 => Err(Error::new("err.detect.mixedPolarity")
            .with("positive", pos.to_string())
            .with("negative", neg.to_string())),
        _ => Ok(()),
    }
}
