//! An mzML written again as the best mzML it can be (`mzlab-cli file mzml`, `docs/agenti/mzml-rewrite.md`): the elements are copied and not read into spectra and
//! written back, so that nothing the file says is lost. New are the index and its checksum, the counts, the repeated ids, the names the vocabulary has today and
//! one `processingMethod`. What is broken, or holds arrays that cannot be decoded, is left out and counted. The site, the app and the CLI call `write` and get the same bytes.
//! Two passes in constant memory: `plan` finds what to change in the structure, `copy` makes the file.
mod arrays;
mod copy;
mod plan;
mod tags;

use std::io::{Read, Write};

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::mzml::Mend;

use crate::xml_enc::{sniff, Enc, Utf8Of};

/// What was written and what was changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Summary {
    pub spectra: u64,
    pub chromatograms: u64,
    /// Spectra and chromatograms the file declares or begins that could not be kept.
    pub lost: u64,
    /// The file ends before its `</mzML>`.
    pub cut: bool,
    /// Lists whose `count` was wrong.
    pub counts: u64,
    /// Repeated or missing ids that got a new one.
    pub ids: u64,
    /// Terms that got the name of today.
    pub terms: u64,
    pub bytes: u64,
}

/// The file from its start, with the progress told as the parts of the two passes.
struct Source<'a> {
    src: &'a mut dyn ReadAt,
    size: u64,
    pos: u64,
    pass: f64,
    step: &'a mut dyn FnMut(f64),
}

impl Read for Source<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = usize::try_from(self.size - self.pos).unwrap_or(usize::MAX);
        let n = buf.len().min(left);
        let Some(room) = buf.get_mut(..n).filter(|b| !b.is_empty()) else {
            return Ok(0);
        };
        let read = self.src.read_at(self.pos, room);
        read.map_err(|e| std::io::Error::other(e.to_json()))?;
        self.pos += n as u64;
        (self.step)((self.pass + self.pos as f64 / self.size as f64) / 2.0);
        Ok(n)
    }
}

/// The bytes the passes read: UTF-8 with every broken place marked (`Mend`).
type Text<'a> = Mend<Box<dyn Read + 'a>>;

fn text<'a>(source: &'a mut Source, enc: Option<Enc>) -> Text<'a> {
    // a Latin label is most often over plain ASCII: `Mend` reads the few bytes that are not
    Mend::any_latin(match enc {
        Some(e @ (Enc::Utf16Le | Enc::Utf16Be)) => Box::new(Utf8Of::new(source, e)),
        _ => Box::new(source),
    })
}

fn xml(detail: impl ToString) -> Error {
    Error::new("err.file.xml").with("detail", detail)
}

/// Writes the mzML `src` of `size` bytes to `out`; `step` hears the part done, from 0 to 1. A file with no whole spectrum or chromatogram left is refused.
pub fn write(
    src: &mut dyn ReadAt,
    size: u64,
    out: &mut dyn Write,
    step: &mut dyn FnMut(f64),
) -> Result<Summary> {
    let mut head = vec![0; size.min(1024) as usize];
    src.read_at(0, &mut head)?;
    let enc = sniff(&head).map_err(|label| xml(format!("unsupported encoding {label}")))?;
    let mut pass = Source {
        src,
        size,
        pos: 0,
        pass: 0.0,
        step,
    };
    let plan = plan::of(text(&mut pass, enc))?;
    (pass.pos, pass.pass) = (0, 1.0);
    copy::run(text(&mut pass, enc), plan, out)
}
