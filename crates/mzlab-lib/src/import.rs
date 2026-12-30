//! One searchable archive per authorized input. The caller owns permissions
//! and destination selection. Native callers can publish individual files or a folder.
#[cfg(any(not(target_arch = "wasm32"), target_os = "wasi"))]
mod native;
use crate::build::{complete_index, BuildOpts, Builder};
use crate::error::{Error, Result};
use crate::format::MAGIC;
use crate::io::{Scratch, Sink};
use crate::parse::{detect, Format, Parser, Stats};
use crate::read::{Library, CACHE_BYTES};
use crate::sha256::{hex, sha256};
#[cfg(any(not(target_arch = "wasm32"), target_os = "wasi"))]
pub use native::{publish_paths, PathReport};
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq)]
pub enum Origin {
    Indexed,
    Slim,
    Text(Format, Stats),
}

/// Counts and provenance only. No peak arrays, file paths or original text lines.
#[derive(Debug, PartialEq, Eq)]
pub enum Report {
    Duplicate {
        first: usize,
    },
    Imported {
        origin: Origin,
        spectra: u32,
        digest: String,
    },
}

#[derive(Default)]
pub struct Batch {
    next: usize,
    seen: BTreeMap<[u8; 32], usize>,
}

impl Batch {
    /// Input positions are zero-based, including rejected files. Identical bytes
    /// are duplicates only after a successful import, even under a new name.
    pub fn add(
        &mut self,
        name: &str,
        input: &[u8],
        scratch: impl Scratch,
        out: &mut impl Sink,
    ) -> Result<Report> {
        self.process(input, |digest| build(name, input, digest, scratch, out))
    }

    // Only committed outputs can be referenced by a later duplicate.
    fn process(
        &mut self,
        input: &[u8],
        commit: impl FnOnce(&str) -> Result<(Origin, u32)>,
    ) -> Result<Report> {
        let index = self.next;
        self.next += 1;
        let key = sha256(&[input]);
        if let Some(&first) = self.seen.get(&key) {
            return Ok(Report::Duplicate { first });
        }
        let digest = hex(&key);
        let (origin, spectra) = commit(&digest)?;
        self.seen.insert(key, index);
        Ok(Report::Imported {
            origin,
            spectra,
            digest,
        })
    }
}

fn build(
    name: &str,
    input: &[u8],
    digest: &str,
    scratch: impl Scratch,
    out: &mut impl Sink,
) -> Result<(Origin, u32)> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or_default();

    if input.starts_with(&MAGIC) || base.to_ascii_lowercase().ends_with(".mzlib") {
        let lib = Library::open(input, CACHE_BYTES)?;
        lib.verify()?;
        out.write_at(0, input)?;
        let origin = if lib.is_indexed() {
            Origin::Indexed
        } else {
            complete_index(&lib, out, scratch)?;
            Origin::Slim
        };
        Ok((origin, lib.n_spectra()))
    } else {
        text(base, input, digest, scratch, out)
    }
}

fn text(
    name: &str,
    input: &[u8],
    digest: &str,
    scratch: impl Scratch,
    out: &mut impl Sink,
) -> Result<(Origin, u32)> {
    let format = detect(name, &input[..input.len().min(8192)])?;
    let mut builder = Builder::new(scratch, BuildOpts::default());
    builder.set_source(name, "", digest);
    let mut status = Ok(());
    let mut stats = {
        let mut parser = Parser::new(format, |s| {
            if status.is_ok() {
                status = builder.add(&s).map(|_| ());
            }
        });
        for block in input.chunks(65536) {
            parser.scan_chunk(block);
        }
        parser.finish_scan();
        for block in input.chunks(65536) {
            parser.push(block);
        }
        parser.end();
        parser.stats
    };
    status?;
    let info = builder.finish(out).map_err(|e| {
        if e.key == "lib.err.noSpectrum" {
            Error::new(e.key).with("dropped", stats.dropped + stats.read)
        } else {
            e
        }
    })?;
    stats.no_peaks += info.emptied;
    stats.dropped += info.emptied;
    Ok((Origin::Text(format, stats), info.n_spectra))
}
