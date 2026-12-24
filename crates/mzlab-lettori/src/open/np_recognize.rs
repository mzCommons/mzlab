//! Tells an mzML with numpress or zstd arrays, which the engine refuses, from any other (`mzml_numpress::ENTRY`).
use mzlab_core::numarray::ZSTD_ACCESSIONS;
use mzlab_core::numpress::ACCESSIONS;
use mzlab_core::readers::{Fiducia, FileSet};

/// The bytes of the start of the file that `riconosci` looks at first; it reads on (doubling) up to the end of the first spectrum, never past `TESTA_MAX`.
const HEAD: usize = 64 << 10;
const MAX_HEAD: usize = 16 << 20;

/// Yes when a numpress accession shows up before the end of the first spectrum (the m/z array may be plain and hundreds of KB while only the intensities are numpress).
pub(super) fn recognize(fs: &mut FileSet) -> Fiducia {
    let Some(i) = fs.find(".mzml") else {
        return Fiducia::No;
    };
    let dim = fs.members.get(i).map_or(0, |m| m.dim);
    let mut n = HEAD;
    loop {
        let head = fs.testa(i, n);
        let text = String::from_utf8_lossy(&head);
        if ha_numpress(&text) {
            return if text.contains("<mzML") {
                Fiducia::Si
            } else {
                Fiducia::No
            };
        }
        if !text.contains("<mzML")
            || text.contains("</spectrum>")
            || (n as u64) >= dim
            || n >= MAX_HEAD
        {
            return Fiducia::No;
        }
        n = (n * 2).min(MAX_HEAD);
    }
}

/// Whether a cvParam of the text names one of the numpress codecs or of the zstd arrays, which travel the same road (`np_rewrite` unpacks them).
fn ha_numpress(text: &str) -> bool {
    ACCESSIONS
        .iter()
        .chain(&ZSTD_ACCESSIONS)
        .any(|a| text.contains(&format!("accession=\"{a}\"")))
}
