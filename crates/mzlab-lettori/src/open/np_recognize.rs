//! Tells an mzML with numpress or zstd arrays, which the engine refuses, from any other (`mzml_numpress::ENTRY`).
use mzlab_core::readers::{Fiducia, FileSet};

/// The accessions that make an array numpress (the three codecs, alone and followed by zlib).
const ACCESSION: [&str; 12] = [
    "MS:1002312",
    "MS:1002313",
    "MS:1002314",
    "MS:1002746",
    "MS:1002747",
    "MS:1002748",
    // the zstd arrays (MS:1003780-85) travel the same road: `np_rewrite` unpacks them
    "MS:1003780",
    "MS:1003781",
    "MS:1003782",
    "MS:1003783",
    "MS:1003784",
    "MS:1003785",
];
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

/// Whether a cvParam of the text names one of the numpress codecs.
fn ha_numpress(text: &str) -> bool {
    ACCESSION
        .iter()
        .any(|a| text.contains(&format!("accession=\"{a}\"")))
}
