//! `TimsCompressionType` of a TDF: 1 and 2 are known. Any other value is not refused at the first frame (after a long run): at opening the known decoders
//! try the first frames, and one that passes all the checks of the block (length, scan count, peak counts) is used and said in `method/1.warnings`.
use super::block::{decode, read_block};
use super::tables::{Data, Frame};
use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::readers::Limits;

/// Frames tried; one block that decodes by chance under a wrong layout is already unlikely, three are not.
const PROBE: usize = 3;
/// The decoders tried for an unknown value, in order.
const KNOWN: [u32; 2] = [2, 1];

/// The compression to read the blocks with and, when it was guessed, the note for `method/1.warnings`. `cut`: the frames whose block is not in the file.
pub(super) fn compression(
    data: &Data,
    bin: &mut dyn ReadAt,
    dim: u64,
    cut: &[bool],
    limits: &Limits,
) -> Result<(u32, Option<String>)> {
    let declared = data.meta.get("TimsCompressionType").map(|v| v.trim());
    match declared {
        None => return Ok((2, None)),
        Some("1") => return Ok((1, None)),
        Some("2") => return Ok((2, None)),
        Some(_) => {}
    }
    let shown: String = declared.unwrap_or_default().chars().take(24).collect();
    let tried: Vec<&Frame> = data
        .frames
        .iter()
        .enumerate()
        .filter(|(i, f)| f.peaks > 0 && !cut.get(*i).copied().unwrap_or(false))
        .map(|(_, f)| f)
        .take(PROBE)
        .collect();
    // no frame holds a point: nothing depends on the layout
    if tried.is_empty() {
        return Ok((2, None));
    }
    for kind in KNOWN {
        let all = tried.iter().all(|f| {
            let pos = u64::try_from(f.pos).unwrap_or(u64::MAX);
            read_block(bin, dim, pos, limits)
                .and_then(|b| decode(&b, kind, f.scans, f.peaks, limits).map(|_| ()))
                .is_ok()
        });
        if all {
            let note = format!(
                "analysis.tdf: TimsCompressionType {shown} is not known; the first {} frames read with the compression {kind} layout",
                tried.len()
            );
            return Ok((kind, Some(note)));
        }
    }
    Err(Error::new("err.file.brukerDamaged").with(
        "detail",
        format!("tdf_bin: TimsCompressionType {shown} is not known and no known layout reads the first frames"),
    ))
}
