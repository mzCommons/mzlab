//! The DAD / PDA matrix of a file: the engine's own read for an mzML, the file's reader for any other format and for the arrays the engine does not
//! decode, so `dad` and the UV table see what the site and the app serve.

use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use mzlab_core::error::{Error, Result};
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::wiff::dad::DadData;

use crate::dad_cmd::{idx_err, sample_at};

/// The DAD matrix of `file`: an mzML through the engine's own read, any other file through its reader, the same matrix the site and the app serve.
pub(crate) fn dad_of(file: &Path, sample: Option<u32>) -> Result<Arc<DadData>> {
    Ok(dad_scaled(file, sample)?.0)
}

/// [`dad_of`], and whether its intensities are counts of a scale the file does not give, which is also said on stderr.
pub(crate) fn dad_scaled(file: &Path, sample: Option<u32>) -> Result<(Arc<DadData>, bool)> {
    if file.to_string_lossy().to_lowercase().ends_with(".mzml") {
        let f = File::open(file).map_err(idx_err)?;
        let size = f.metadata().map_err(idx_err)?.len();
        let mut m = Mzml::new(f, size);
        // the engine does not decode Numpress and zstd arrays: a file without a matrix there is asked to its reader too
        let d = match m.dad()? {
            Some(d) => d,
            None => reader_dad(file, sample).map_err(|_| Error::new("err.pda.none"))?,
        };
        crate::said::uv_counts(m.uv_unknown);
        return Ok((Arc::new(d), m.uv_unknown));
    }
    Ok((Arc::new(reader_dad(file, sample)?), false))
}

/// The DAD matrix of `file` as its reader gives it.
fn reader_dad(file: &Path, sample: Option<u32>) -> Result<DadData> {
    let mut l = crate::lock_mass_opt::open(
        crate::flow_set::file_set(file)?,
        &mzlab_core::readers::Limits::desktop(),
    )?;
    let ids: Vec<u32> = l.samples().iter().map(|s| s.id).collect();
    let k = sample_at(&ids, sample)?;
    l.dad_data(k)?.ok_or_else(|| Error::new("err.pda.none"))
}
