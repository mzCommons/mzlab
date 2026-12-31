//! A text of spectra as a run: one scan for each, in the order of the file.

use super::book::{self, Book};
use super::kind::{self, Kind};
use crate::exchange::run::{base, About, Layout, One, Points, Run};
use crate::exchange::{broken, named};
use mzlab_core::csv_safe::decoded;
use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::readers::{Fiducia, FileSet, Limits, Reader, ReaderEntry, CONTRATTO};

const EXTENSIONS: [&str; 7] = [".mgf", ".ms1", ".ms2", ".dta", ".pkl", ".xy", ".txt"];
/// The first bytes of the file, enough for the parameters of an MGF and the text above two columns.
const HEAD: usize = 64 << 10;

/// A text that holds no mass spectrum, or two columns that do not say what they are.
pub(crate) const NOT_SPECTRUM: &str = "err.file.textNotSpectrum";

/// Is this file named like a text of spectra?
pub(crate) fn named_so(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    EXTENSIONS.iter().any(|e| name.ends_with(e))
}

pub const ENTRY: ReaderEntry = ReaderEntry {
    id: "peak-text",
    contratto: CONTRATTO,
    estensioni: &EXTENSIONS,
    riconosci: |fs| match find(fs) {
        Some(_) => Fiducia::Si,
        None => Fiducia::No,
    },
    open,
};

fn find(fs: &mut FileSet) -> Option<(usize, Kind)> {
    let (i, ending) = EXTENSIONS
        .iter()
        .find_map(|e| fs.find(e).map(|i| (i, *e)))?;
    let whole = fs.members[i].dim <= HEAD as u64;
    let mut head = fs.testa(i, HEAD);
    if is_utf16(&head) {
        head = decoded(&head).into_owned().into_bytes();
    }
    Some((i, kind::of(ending, &head, whole)?))
}

/// Saved as "Unicode" by a Windows program: UTF-16 with a byte order mark.
fn is_utf16(head: &[u8]) -> bool {
    matches!(head, [0xFF, 0xFE, ..] | [0xFE, 0xFF, ..])
}

/// Where each scan is in the text, and the text itself when the file is UTF-16 (the places are then in its UTF-8 form).
struct Places(Vec<(u64, u64)>, Option<Vec<u8>>);

impl Layout for Places {
    fn points(&mut self, data: &mut dyn ReadAt, _c: usize, k: usize) -> Result<Points> {
        let place = self.0.get(k).copied();
        let place = place.ok_or_else(|| Error::new("error.badIndex").with("k", k))?;
        match &mut self.1 {
            Some(text) => book::points(text, place),
            None => book::points(data, place),
        }
    }
}

fn open(mut fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    let (i, kind) = find(&mut fs).ok_or_else(|| fs.not_accepted())?;
    let mut file = fs.members.remove(i);
    let name = base(&file.name).to_string();
    if kind == Kind::Unknown {
        return Err(Error::new(NOT_SPECTRUM).with("name", name));
    }
    let mut head = [0u8; 2];
    let wide = file.dim >= 2 && file.data.read_at(0, &mut head).is_ok() && is_utf16(&head);
    let mut text = None;
    if wide {
        // the file and its UTF-8 form are both held while it is converted
        limits.fits(file.dim.saturating_mul(3))?;
        let mut all = vec![0u8; usize::try_from(file.dim).unwrap_or(usize::MAX)];
        file.data.read_at(0, &mut all)?;
        text = Some(decoded(&all).into_owned().into_bytes());
    }
    let book = match &mut text {
        Some(t) => {
            let dim = t.len() as u64;
            Book::read(kind, t, dim, limits)
        }
        None => Book::read(kind, &mut *file.data, file.dim, limits),
    }
    .map_err(|e| named(e, &name))?;
    if book.scans.iter().all(|s| s.total == 0.0) {
        return Err(named(broken("no spectrum with points"), &name));
    }
    let one = One {
        scans: book.scans,
        about: About {
            fields: book
                .fields
                .into_iter()
                .map(|(n, v)| (n, v, false))
                .collect(),
            ..About::default()
        },
        ..One::default()
    };
    Ok(Run {
        id: ENTRY.id,
        not_carried: crate::not_carried::PEAK_TEXT,
        file,
        samples: vec![one],
        layout: Box::new(Places(book.places, text)),
    }
    .boxed())
}
