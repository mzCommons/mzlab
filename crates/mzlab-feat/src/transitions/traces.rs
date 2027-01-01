//! The channels of a triple quadrupole mzML: every SRM chromatogram (Q1 > Q3) and every SIM one (Q1 only, `mzmlhead` reads both as kind SRM), with the
//! polarity its id writes (`polarity=positive|negative` or the sign of msconvert), else its header's term; none = not written, which matches either. The SRM reader of the engine
//! (`srm::leggi`) keeps only the traces with a Q3, so the SIM ions are read here and that reader stays as it is.

use mzlab_core::error::Result;
use mzlab_core::mzml::ChromKind;
use mzlab_core::mzmlhead::{chromid, Mzml};
use mzlab_core::source::kind;

/// One chromatogram of a transition or SIM ion: times in minutes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Channel {
    pub q1: f64,
    pub q3: Option<f64>,
    pub polarity: Option<i8>,
    pub t: Vec<f64>,
    pub y: Vec<f64>,
}

/// The SRM and SIM chromatograms of the mzML `bytes`, in the order of the file.
pub fn channels(bytes: &[u8]) -> Result<Vec<Channel>> {
    channels_of(bytes.to_vec(), bytes.len() as u64)
}

/// `channels` over an mzML read by offset (`size` bytes): the browser reads it in blocks and never holds it whole.
pub fn channels_of(src: impl mzlab_core::idxread::ReadAt, size: u64) -> Result<Vec<Channel>> {
    let mut m = Mzml::new(src, size);
    let mut out = Vec::new();
    // each trace by its place in the file: a Thermo method with time segments repeats the id of a transition
    for c in m.chromatograms(0)? {
        let tipo = kind(&c);
        // a SIM ion (`SIM SIC Q1=…`) is a SIC with no Q3: a channel like a transition
        if tipo != ChromKind::Srm && !(tipo == ChromKind::Sic && chromid::is_sim(&c.id)) {
            continue;
        }
        let Some(q1) = c.q1 else {
            continue;
        };
        let (mut t, mut y) = m.chromatogram(&c)?;
        let n = t.len().min(y.len());
        t.truncate(n);
        y.truncate(n);
        out.push(Channel {
            q1,
            q3: c.q3,
            polarity: c.polarity(),
            t,
            y,
        });
    }
    Ok(out)
}
