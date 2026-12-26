//! `.peg` and `.smp` files (docs/agenti/leco.md): the GC-MS and GCxGC-MS runs of the LECO Pegasus time-of-flight instruments, written by ChromaTOF.
//! `peg`: the matrix of one row for each integer mass; `blob`: the profiles of the newer files, kept as sums of products of two vectors; `vector`: how each
//! vector is packed; `text`: the words of the header; `reader`: the `Reader`. The layout was worked out from public files, two of them with the netCDF export of
//! the maker's program; no code of another reader is used.
mod blob;
mod peg;
pub mod reader;
mod text;
mod vector;

use mzlab_core::error::Error;

/// A part of the file that is damaged or in a layout this program does not know; `detail` is for the CLI.
fn broken(detail: impl std::fmt::Display) -> Error {
    Error::new("err.file.lecoDamaged").with("detail", detail)
}

fn array<const N: usize>(b: &[u8], at: usize) -> [u8; N] {
    let v = at.checked_add(N).and_then(|end| b.get(at..end));
    v.and_then(|v| v.try_into().ok()).unwrap_or([0; N])
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(array(b, at))
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(array(b, at))
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(array(b, at))
}

fn f64_at(b: &[u8], at: usize) -> f64 {
    f64::from_le_bytes(array(b, at))
}

/// Where `word` starts in `b`.
fn find(b: &[u8], word: &[u8]) -> Option<usize> {
    b.windows(word.len()).position(|w| w == word)
}

/// What a run says of itself, whatever its layout.
#[derive(Default)]
struct About {
    /// Seconds from one spectrum to the next, and the time of the first.
    interval: f64,
    start: f64,
    /// The first and the last mass.
    masses: (f64, f64),
    /// Spectra the file declares.
    declared: usize,
    /// ISO 8601, with `Z` when the file says the time in UTC.
    acquired: Option<String>,
    version: Option<String>,
    pegasus: bool,
    /// Period of the modulator of a GCxGC run, s.
    modulation: Option<f64>,
    detector_volts: Option<f64>,
}

impl About {
    /// The time of spectrum `i`, in minutes.
    fn minutes(&self, i: usize) -> f64 {
        (self.start + i as f64 * self.interval) / 60.0
    }
}

/// The total and the highest value of a spectrum.
type Sum = (f64, f64);
