//! The MS/MS spectra of an mzML as MGF, as `msconvert --mgf` writes them: every spectrum of MS level 2 or more with a selected ion. The site, the app and the CLI
//! call `write` and get the same bytes (`docs/agenti/peak-text.md`). One spectrum at a time, so the size of the run does not matter.
use std::fmt::Write as _;
use std::io::Write;

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;

use crate::mzpeak_write::arrays::Array;
use crate::mzpeak_write::decode::Decoder;
use crate::mzpeak_write::dom::{walk, El, Part};
use crate::mzpeak_write::param::{params, Param, Seen};

/// What was written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Summary {
    /// Blocks `BEGIN IONS` ... `END IONS`.
    pub spectra: u64,
    /// MS/MS spectra with no selected ion, which MGF cannot say.
    pub skipped: u64,
    pub points: u64,
    pub bytes: u64,
}

type Groups = crate::mzpeak_write::dom::Groups;

struct Run {
    groups: Groups,
    dec: Decoder,
    seen: Seen,
    text: String,
    sum: Summary,
}

fn find<'a>(p: &'a [Param], acc: &str) -> Option<&'a Param> {
    p.iter().find(|p| p.acc == acc)
}

/// A value on one line: a line break would end the key.
fn line(s: &str) -> String {
    s.replace(['\r', '\n'], " ")
}

/// A number of the mzML in fixed notation; a text that is no number is not written.
fn number(p: Option<&Param>) -> Option<f64> {
    p.and_then(Param::number)
}

/// The scan number of a native id (`... scan=12`).
fn scan_of(id: &str) -> Option<u64> {
    let word = id
        .split_whitespace()
        .find_map(|w| w.strip_prefix("scan="))?;
    word.parse().ok()
}

impl Run {
    fn params(&mut self, e: &El) -> Vec<Param> {
        params(e, &self.groups, &mut self.seen)
    }

    /// The block of spectrum `e` in `self.text`; false when the spectrum has none.
    fn block(&mut self, e: &El, src: &mut dyn ReadAt) -> Result<bool> {
        if e.kid("spectrumDescription").is_some() {
            return Err(Error::new("err.file.mgfDraft"));
        }
        let p = self.params(e);
        let level = number(find(&p, "MS:1000511")).unwrap_or(0.0);
        if level < 2.0 {
            return Ok(false);
        }
        let precursor = e.items("precursorList").first();
        let ion = precursor.and_then(|p| p.items("selectedIonList").first());
        let ion = ion.map(|i| self.params(i)).unwrap_or_default();
        let mz = find(&ion, "MS:1000744").or_else(|| find(&ion, "MS:1000040"));
        let Some(mz) = number(mz) else {
            self.sum.skipped += 1;
            return Ok(false);
        };
        let id = e.attr("id").unwrap_or_default();
        let title = find(&p, "MS:1000796").map(|t| t.value.as_str());
        let title = title.filter(|t| !t.is_empty()).unwrap_or(id);
        let t = &mut self.text;
        t.clear();
        // writing to a String cannot fail
        let _ = write!(t, "BEGIN IONS\nTITLE={}\n", line(title));
        if let Some(n) = scan_of(id) {
            let _ = writeln!(t, "SCANS={n}");
        }
        let scan = e.items("scanList").iter().find(|k| k.name == "scan");
        let scan = scan.map(|s| self.params(s)).unwrap_or_default();
        let time = find(&scan, "MS:1000016");
        if let Some((time, v)) = time.and_then(|t| Some((t, t.number()?))) {
            // minutes unless the unit says seconds
            let s = if time.unit == "UO:0000010" {
                v
            } else {
                v * 60.0
            };
            let _ = writeln!(self.text, "RTINSECONDS={s}");
        }
        let _ = write!(self.text, "PEPMASS={mz}");
        if let Some(i) = number(find(&ion, "MS:1000042")) {
            let _ = write!(self.text, " {i}");
        }
        self.text.push('\n');
        let negative = find(&p, "MS:1000129").is_some();
        let sign = if negative { '-' } else { '+' };
        let charges = |acc: &str| {
            let of = ion.iter().filter(|p| p.acc == acc);
            let z = of.filter_map(|p| p.value.trim().parse::<i64>().ok());
            z.filter(|z| *z != 0)
                .map(|z| format!("{}{sign}", z.unsigned_abs()))
                .collect::<Vec<_>>()
        };
        let mut z = charges("MS:1000041");
        if z.is_empty() {
            z = charges("MS:1000633");
        }
        if !z.is_empty() {
            let _ = writeln!(self.text, "CHARGE={}", z.join(" and "));
        }
        if negative {
            self.text.push_str("IONMODE=Negative\n");
        } else if find(&p, "MS:1000130").is_some() {
            self.text.push_str("IONMODE=Positive\n");
        }
        self.peaks(e, id, src)?;
        self.text.push_str("END IONS\n");
        Ok(true)
    }

    fn peaks(&mut self, e: &El, id: &str, src: &mut dyn ReadAt) -> Result<()> {
        let len = e.num("defaultArrayLength").unwrap_or(0);
        let (mut mz, mut intensity) = (Vec::new(), Vec::new());
        for a in e.items("binaryDataArrayList") {
            let a = Array::of(a, id, len, &self.groups, &mut self.seen)?;
            if a.is("MS:1000514") {
                mz = a.values(src, &mut self.dec, id)?;
            } else if a.is("MS:1000515") {
                intensity = a.values(src, &mut self.dec, id)?;
            }
        }
        if mz.len() != intensity.len() {
            return Err(Error::new("err.file.mzmlLengths")
                .with("scan", id)
                .with("a", mz.len())
                .with("b", intensity.len()));
        }
        for (m, i) in mz.iter().zip(&intensity) {
            let _ = writeln!(self.text, "{m} {i}");
        }
        self.sum.points += mz.len() as u64;
        Ok(())
    }
}

/// Writes the MS/MS spectra of the mzML `src` of `size` bytes to `out`. `step` hears the part done, from 0 to 1. A run without any is `err.file.mgfNoMsms`.
pub fn write(
    src: &mut dyn ReadAt,
    size: u64,
    out: &mut dyn Write,
    step: &mut dyn FnMut(f64),
) -> Result<Summary> {
    let mut run = Run {
        groups: Groups::default(),
        dec: Decoder::default(),
        seen: Seen::default(),
        text: String::new(),
        sum: Summary::default(),
    };
    let failed = |e: std::io::Error| Error::io("err.file.mgfWrite", e);
    walk(src, size, &mut |part, at, src| {
        step(at as f64 / size.max(1) as f64);
        match part {
            Part::Head(e) => {
                for g in e.items("referenceableParamGroupList") {
                    let id = g.attr("id").unwrap_or_default();
                    run.groups.insert(id.into(), g.kids.clone());
                }
            }
            Part::Item(e, _) if e.name == "spectrum" && run.block(e, src)? => {
                out.write_all(run.text.as_bytes()).map_err(failed)?;
                run.sum.spectra += 1;
                run.sum.bytes += run.text.len() as u64;
            }
            _ => {}
        }
        Ok(())
    })?;
    if run.sum.spectra == 0 {
        return Err(Error::new("err.file.mgfNoMsms"));
    }
    Ok(run.sum)
}
