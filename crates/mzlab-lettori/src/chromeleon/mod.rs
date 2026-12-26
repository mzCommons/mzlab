//! `.cmbx`, the backup Chromeleon 7 (Thermo Fisher, Dionex) writes of its sequences: a zip with the items of the sequence (`items.rs`) and the raw data of each
//! channel (`points.rs`). Every injection is a sample; its channels are read when it is opened. Written from the description of the format in the documentation
//! of rainbow and from the files themselves (docs/agenti/traces.md).
mod items;
mod lzma2;
mod points;

use crate::traces::{About, Run, Source, TraceReader};
use items::{Channel, Injection};
use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::method::{sha1_dyn, SrcFile};
use mzlab_core::mzml::{ChromKind, Chromatogram};
use mzlab_core::pack_read::FileSink;
use mzlab_core::pressure_unit::pascal_per;
use mzlab_core::readers::{Fiducia, FileSet, Limits, Reader, ReaderEntry, CONTRATTO};
use mzlab_core::zipread::{self, Entry};

pub const ENTRY: ReaderEntry = ReaderEntry {
    id: "chromeleon-cmbx",
    contratto: CONTRATTO,
    estensioni: &[".cmbx"],
    riconosci: recognize,
    open,
};

/// What starts each file of the zip, the bytes before its name, and the list of all of them.
const LOCAL: [u8; 4] = *b"PK\x03\x04";
const LOCAL_HEAD: usize = 30;
const HEADER: &str = "header.xml";

fn find(fs: &FileSet) -> Option<usize> {
    let ours = |n: &str| n.to_ascii_lowercase().ends_with(ENTRY.estensioni[0]);
    fs.members.iter().position(|m| ours(&m.name))
}

fn recognize(fs: &mut FileSet) -> Fiducia {
    match find(fs) {
        Some(i) if fs.testa(i, 4) == LOCAL => Fiducia::Si,
        Some(_) => Fiducia::Forse,
        None => Fiducia::No,
    }
}

fn refusal(detail: impl std::fmt::Display) -> Error {
    Error::new("err.file.traces").with("detail", detail)
}

fn open(mut fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    let i = find(&fs).ok_or_else(|| fs.not_accepted())?;
    let mut m = fs.members.remove(i);
    let sha1 = sha1_dyn(&mut *m.data, m.dim).ok();
    let mut zip = Zip {
        entries: Vec::new(),
        data: m.data,
        len: m.dim,
        limits: *limits,
    };
    // the list of the files is at the end: a cut copy has lost it, not the files before the cut
    zip.entries = match zipread::list(&mut *zip.data, zip.len) {
        Ok(all) => all,
        Err(e) => {
            let found = walk(&mut *zip.data, zip.len, limits);
            if found.is_empty() {
                return Err(e);
            }
            found
        }
    };
    let cmd = zip.entries.iter().find(|e| e.name.ends_with(".cmd"));
    let cmd = cmd.cloned().ok_or_else(|| refusal("no sequence in it"))?;
    let (cmd, whole) = zip.read(&cmd)?;
    let mut injections = items::read(&cmd);
    injections.retain(|i| !i.channels.is_empty() || !i.unread.is_empty());
    if injections.is_empty() {
        return Err(refusal(match whole {
            true => "the sequence holds no channel",
            false => "the copy ends inside the list of the sequence",
        }));
    }
    let list = zip.entries.iter().find(|e| e.name == HEADER).cloned();
    let list = list.and_then(|e| zip.read(&e).ok());
    let source = Backup {
        names: names(&list.map_or_else(String::new, |b| String::from_utf8_lossy(&b.0).into())),
        zip,
        injections,
        whole,
    };
    let files = vec![SrcFile {
        name: m.name,
        sha1,
        bytes: m.dim,
    }];
    Ok(Box::new(TraceReader::new(ENTRY.id, Box::new(source), files)))
}

struct Zip {
    data: Box<dyn ReadAt>,
    len: u64,
    entries: Vec<Entry>,
    limits: Limits,
}

/// The bytes of an entry, kept also when its end is damaged.
#[derive(Default)]
struct Held(Vec<u8>);

impl FileSink for Held {
    fn exists(&mut self, _path: &str) -> Result<bool> {
        Ok(false)
    }
    fn begin(&mut self, _path: &str) -> Result<()> {
        Ok(())
    }
    fn write(&mut self, bytes: &[u8]) -> Result<()> {
        self.0.extend_from_slice(bytes);
        Ok(())
    }
    fn end(&mut self, _keep: bool) -> Result<()> {
        Ok(())
    }
}

impl Zip {
    /// The bytes of `e` and whether they are whole.
    fn read(&mut self, e: &Entry) -> Result<(Vec<u8>, bool)> {
        self.limits.fits(e.size)?;
        let mut held = Held::default();
        // the last file of a cut copy ends with the copy
        let there = self.len.saturating_sub(e.offset);
        let whole = zipread::extract(&mut *self.data, self.len, e, &e.name, &mut held);
        if whole.is_err() && held.0.is_empty() && there > 0 {
            let packed = there.saturating_sub((LOCAL_HEAD + e.name.len()) as u64);
            let cut = Entry {
                csize: e.csize.min(packed),
                ..e.clone()
            };
            let _ = zipread::extract(&mut *self.data, self.len, &cut, &e.name, &mut held);
        }
        Ok((held.0, whole.is_ok()))
    }
}

/// The files of a zip without its list, from the header each one has before it.
fn walk(data: &mut dyn ReadAt, len: u64, limits: &Limits) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut at = 0u64;
    while out.len() < limits.entries && at + LOCAL_HEAD as u64 <= len {
        let mut h = [0; LOCAL_HEAD];
        if data.read_at(at, &mut h).is_err() || h[..4] != LOCAL {
            break;
        }
        let two = |k: usize| u16::from_le_bytes([h[k], h[k + 1]]);
        let four = |k: usize| u32::from_le_bytes([h[k], h[k + 1], h[k + 2], h[k + 3]]);
        let (packed, size) = (u64::from(four(18)), u64::from(four(22)));
        let mut name = vec![0; usize::from(two(26))];
        let sizes_after = two(6) & 8 != 0; // written after the data: where the next file starts is not known
        if sizes_after || data.read_at(at + LOCAL_HEAD as u64, &mut name).is_err() {
            break;
        }
        out.push(Entry {
            name: String::from_utf8_lossy(&name).replace('\\', "/"),
            method: two(8),
            csize: packed,
            size,
            crc: four(14),
            offset: at,
        });
        at += (LOCAL_HEAD + name.len()) as u64 + u64::from(two(28)) + packed;
    }
    out
}

/// The files of the raw data by their id, from the list `header.xml`.
fn names(xml: &str) -> Vec<(String, String)> {
    let element = |e: &str| {
        let get = |name: &str| {
            let (_, v) = e.split_once(&format!("{name}=\""))?;
            Some(v.split_once('"')?.0.to_string())
        };
        Some((get("RawDataFileId")?, get("RawDataFilename")?))
    };
    xml.split("<ChromeleonElement ").filter_map(element).collect()
}

struct Backup {
    zip: Zip,
    /// (id of raw data, file).
    names: Vec<(String, String)>,
    injections: Vec<Injection>,
    /// The list of the sequence is whole: channels past its damage are not known.
    whole: bool,
}

impl Backup {
    /// The file of a channel: the one the list names, or the one named by the time in its id (`3_101112013.raw`).
    fn entry(&self, c: &Channel) -> Option<Entry> {
        let listed = self.names.iter().find(|n| n.0 == c.raw);
        let time = c.raw.rsplit(['\\', '/']).next()?;
        let named = |e: &&Entry| match listed {
            Some((_, file)) => e.name == *file,
            None => e.name.split_once('_').is_some_and(|n| n.1 == time),
        };
        self.zip.entries.iter().find(named).cloned()
    }

    /// The trace of a channel and whether it is whole.
    fn trace(&mut self, k: usize, n: usize) -> Result<Option<(Chromatogram, bool)>> {
        let Some(entry) = self.entry(&self.injections[k].channels[n]) else {
            return Ok(None);
        };
        let (raw, whole) = self.zip.read(&entry)?;
        let c = &self.injections[k].channels[n];
        let (points, all) = points::read(&raw);
        let whole = whole && all && points.len() >= c.points;
        let pascal = pascal_per(&c.unit);
        let factor = pascal.unwrap_or(1.0);
        let kind = match c.unit.as_str() {
            _ if pascal.is_some() => ChromKind::Pressure,
            // `AU` is also the unit of a current in arbitrary units
            "mAU" | "AU" if c.quantity != "Current" => ChromKind::Pda,
            _ => ChromKind::Analog,
        };
        let points = points.into_iter().map(|(t, y)| (t, y * factor));
        let (time, intensity) = points
            .filter(|p| p.0.is_finite() && p.1.is_finite())
            .unzip();
        let trace = Chromatogram {
            index: n,
            id: c.name.clone(),
            kind,
            q1: None,
            q3: None,
            unit: pascal.map_or(c.unit.clone(), |_| "pascal".into()),
            time,
            intensity,
        };
        Ok(Some((trace, whole)))
    }
}

impl Source for Backup {
    fn names(&self) -> Vec<String> {
        self.injections.iter().map(|i| i.name.clone()).collect()
    }

    fn run(&mut self, k: usize) -> Result<Run> {
        let mut run = Run {
            lost: self.injections[k].unread.len() + usize::from(!self.whole),
            ..Run::default()
        };
        for n in 0..self.injections[k].channels.len() {
            let read = self.trace(k, n)?;
            run.lost += usize::from(!read.as_ref().is_some_and(|r| r.1));
            run.traces
                .extend(read.map(|r| r.0).filter(|t| !t.time.is_empty()));
        }
        Ok(run)
    }

    fn about(&self, k: usize) -> About {
        let i = &self.injections[k];
        let mut about = i.about.clone();
        let unread = |n: &String| ("chromeleon", "not read".into(), n.clone(), String::new());
        about.fields.extend(i.unread.iter().map(unread));
        about
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
