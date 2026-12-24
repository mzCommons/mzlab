//! The mzML a whole-file step reads, as bytes in memory (`flow run`, the tests) or as blocks of a file that stays where it is (the browser reads OPFS through
//! `ReadAt`): the estimate, the decode and the per-scan extras are the same functions of both, so the text a step writes is the same.

use mzlab_core::error::Result;
use mzlab_core::idxread::ReadAt;
use mzlab_core::mzml::{self, Run};
use mzlab_core::mzml_estimate::{self, Inputs};
use mzlab_core::readat_stream::{for_blocks, ReadAtStream};
use std::io::Read;

/// What the text of a spectrum says that `mzml::Spectrum` does not keep.
#[derive(Default, Clone, Copy)]
pub(crate) struct Extra {
    pub charge: Option<i64>,
    pub width: Option<f64>,
    /// Isolation window `(low, high)` in Da.
    pub iso: Option<(f64, f64)>,
    pub prec_int: Option<f64>,
    /// The resolving power the scan declares.
    pub res: Option<f64>,
    /// The isolation target and its offsets as the file states them, for `isolated_ion_of`.
    pub target: Option<f64>,
    pub offsets: (Option<f64>, Option<f64>),
    /// Collision energy (eV) and declared scan window `(low, high)`.
    pub ce: Option<f64>,
    pub scan_window: Option<(f64, f64)>,
}

/// One file: its bytes, or a reader of `size` bytes (each pass over it reads its blocks again).
pub enum Data<'a> {
    Bytes(&'a [u8]),
    Blocks(&'a mut dyn ReadAt, u64),
}

/// A file of a step: its name and its data.
pub type Source<'a> = (&'a str, Data<'a>);

impl Data<'_> {
    pub fn len(&self) -> usize {
        match self {
            Data::Bytes(b) => b.len(),
            Data::Blocks(_, n) => *n as usize,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The data as a `ReadAt` (random access to the same bytes, no copy).
    pub fn at(&mut self) -> Box<dyn ReadAt + '_> {
        match self {
            Data::Bytes(b) => Box::new(crate::store_read::Slice(b)),
            Data::Blocks(r, _) => Box::new(&mut **r),
        }
    }

    /// Whether the data starts with `magic` (an `.mzidx` index starts with `MZIDX`); only those bytes are read.
    pub fn starts_with(&mut self, magic: &[u8]) -> Result<bool> {
        let n = magic.len();
        if self.len() < n {
            return Ok(false);
        }
        let mut head = vec![0; n];
        self.at().read_at(0, &mut head)?;
        Ok(head == magic)
    }

    /// The numbers of the memory estimate, from the tags only.
    pub fn inputs(&mut self) -> Result<Inputs> {
        match self {
            Data::Bytes(b) => Ok(mzml_estimate::inputs(b)),
            Data::Blocks(r, n) => mzml_estimate::inputs_of(&mut **r, *n),
        }
    }

    pub fn run(&mut self) -> Result<Run> {
        match self {
            // one reader type for both: the parse loop is instantiated once in a .wasm, not once per source
            Data::Bytes(b) => mzml::read(Box::new(*b) as Box<dyn Read + '_>),
            Data::Blocks(r, n) => {
                mzml::read(Box::new(ReadAtStream::new(&mut **r, *n)) as Box<dyn Read + '_>)
            }
        }
    }

    pub(crate) fn extras(&mut self) -> Result<Vec<Extra>> {
        match self {
            Data::Bytes(b) => Ok(extras(&String::from_utf8_lossy(b))),
            Data::Blocks(r, n) => {
                let mut sp = Splitter::default();
                for_blocks(&mut **r, *n, |b| sp.feed(b))?;
                Ok(sp.done())
            }
        }
    }
}

/// The files of a packed call, `[{"name","len"}]` in the order of the plan: (name, bytes); a manifest that is not that is `err_key`.
pub fn manifest_of(manifest: &str, err_key: &'static str) -> Result<Vec<(String, u64)>> {
    let bad = || mzlab_core::error::Error::new(err_key);
    let list = mzlab_core::json::parse(manifest.as_bytes())?;
    list.arr()
        .iter()
        .map(|f| {
            let len = f
                .get("len")
                .and_then(mzlab_core::json::Value::f64)
                .ok_or_else(bad)?;
            let name = f
                .get("name")
                .and_then(mzlab_core::json::Value::str)
                .ok_or_else(bad)?;
            Ok((name.to_string(), len as u64))
        })
        .collect()
}

/// The value of the cvParam `acc` inside a `<spectrum>` block.
fn cv_value(block: &str, acc: &str) -> Option<f64> {
    let at = block.find(&format!("accession=\"{acc}\""))?;
    let start = block[..at].rfind('<')?;
    let tag = &block[start..start + block[start..].find('>')?];
    let v = tag.split_once("value=\"")?.1;
    v.split('"').next()?.parse().ok()
}

/// The extras of the text of one spectrum (what follows its `<spectrum `).
fn extra_of(b: &str) -> Extra {
    let b = b.split("</spectrumList").next().unwrap_or(b);
    let target = cv_value(b, "MS:1000827");
    let offsets = (cv_value(b, "MS:1000828"), cv_value(b, "MS:1000829"));
    let width = offsets.0.zip(offsets.1);
    let iso = target.zip(width).map(|(t, (lo, hi))| (t - lo, t + hi));
    Extra {
        charge: cv_value(b, "MS:1000041").map(|c| c as i64),
        width: width.map(|(lo, hi)| lo + hi),
        iso,
        prec_int: cv_value(b, "MS:1000042"),
        res: cv_value(b, "MS:1000800").filter(|r| *r > 0.0),
        target,
        offsets,
        ce: cv_value(b, "MS:1000045"),
        scan_window: cv_value(b, "MS:1000501").zip(cv_value(b, "MS:1000500")),
    }
}

/// Extras of every spectrum in file order (`<spectrum ` opens one; `<spectrumList` does not match).
pub(crate) fn extras(text: &str) -> Vec<Extra> {
    text.split("<spectrum ").skip(1).map(extra_of).collect()
}

const MARK: &[u8] = b"<spectrum ";

/// `extras` over blocks: holds the text of the spectrum being read (and the last bytes of a block, where a mark may start), never the file.
#[derive(Default)]
struct Splitter {
    buf: Vec<u8>,
    open: bool,
    from: usize,
    out: Vec<Extra>,
}

impl Splitter {
    fn feed(&mut self, block: &[u8]) {
        self.buf.extend_from_slice(block);
        while let Some(at) = self.buf[self.from..]
            .windows(MARK.len())
            .position(|w| w == MARK)
            .map(|p| p + self.from)
        {
            if self.open {
                self.out
                    .push(extra_of(&String::from_utf8_lossy(&self.buf[..at])));
            }
            self.buf.drain(..at + MARK.len());
            (self.open, self.from) = (true, 0);
        }
        // a mark may start in the last bytes: search from there next time
        self.from = self.buf.len().saturating_sub(MARK.len() - 1);
        if !self.open {
            self.buf.drain(..self.from);
            self.from = 0;
        }
    }

    fn done(mut self) -> Vec<Extra> {
        if self.open {
            self.out.push(extra_of(&String::from_utf8_lossy(&self.buf)));
        }
        self.out
    }
}

#[cfg(test)]
#[path = "flow_src_tests.rs"]
mod tests;
