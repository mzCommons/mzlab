//! The few columns of a `.mzfeatf` the m/z tolerances of a series are measured on (`mztol`), read by offsets.

use super::*;

/// The columns `mztol` measures the m/z of a series on.
pub(crate) struct AnchorCols {
    pub mz: Vec<f64>,
    pub rt: Vec<f32>,
    pub height: Vec<f32>,
    pub npts: Vec<u16>,
}

impl AnchorCols {
    /// The rows `ix`, in that order.
    pub fn pick(&self, ix: &[usize]) -> AnchorCols {
        AnchorCols {
            mz: ix.iter().map(|&i| self.mz[i]).collect(),
            rt: ix.iter().map(|&i| self.rt[i]).collect(),
            height: ix.iter().map(|&i| self.height[i]).collect(),
            npts: ix.iter().map(|&i| self.npts[i]).collect(),
        }
    }
}

/// `AnchorCols` of a `.mzfeatf`, by offsets.
pub(crate) fn read_anchor_cols(r: &mut dyn ReadAt, size: u64) -> Result<AnchorCols> {
    let o = open(r, size, "file")?;
    Ok(AnchorCols {
        mz: o.col(r, size, "mz", "f64", None, f64::from_le_bytes)?,
        rt: o.col(r, size, "rt", "f32", None, f32::from_le_bytes)?,
        height: o.col(r, size, "height", "f32", None, f32::from_le_bytes)?,
        npts: o.col(r, size, "npts", "u16", None, u16::from_le_bytes)?,
    })
}

impl Opened {
    /// The whole array `name`, or none when the container was written without it.
    pub(super) fn opt_col<R: ReadAt + ?Sized, T, const N: usize>(
        &self,
        r: &mut R,
        size: u64,
        name: &str,
        dtype: &str,
        dec: fn([u8; N]) -> T,
    ) -> Result<Vec<T>> {
        if !self.has(name) {
            return Ok(Vec::new());
        }
        self.col(r, size, name, dtype, None, dec)
    }
}
