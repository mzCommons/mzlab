//! The loop of the mzML parser over the events of the XML reader. The tags go to the shared header reader (`spechead`, local names, CDATA as text), each
//! finished header becomes an item, the analyzer names of the instrument are read here. A broken place (`mend`, an end tag that does not match) costs the
//! item it lies in: a spectrum ends at its end tag, at the next `<spectrum` or at `</spectrumList>`, as in the scan table.

use super::help::Decode;
use super::mend::{Mend, TORN};
use super::{attrs, build, get, xml_error, Item, FEWER};
use crate::error::{Error, Result};
use crate::readers::Losses;
use crate::spechead::{self, tags::local, Head};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::io::Read;

/// The `count` of a `spectrumList` or `chromatogramList`, 0 when absent or not a number.
fn list_count(a: &[(&str, std::borrow::Cow<str>)]) -> usize {
    get(a, "count")
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0)
}

/// The items of the file as they are finished, and where the loop stands among them.
struct Items<'a> {
    f: &'a mut dyn FnMut(Item),
    out: &'a mut dyn Decode,
    levels: build::Levels,
    rd: spechead::Reader<'a>,
    /// Spectra delivered, chromatograms delivered, spectra whose end was read (optical ones included).
    spec: usize,
    chrom: usize,
    read: usize,
    /// Inside an item (a chromatogram when true).
    inside: Option<bool>,
    /// The header of a broken item, until its end.
    broken: Option<Head>,
    /// After a broken place, up to the next item: the tags do not count.
    skipping: bool,
    /// After `</mzML>`: what follows (the index, its checksum) holds no data.
    closed: bool,
    /// The first broken place outside the items.
    outside: Option<Error>,
}

impl Items<'_> {
    /// A broken place: the item goes on as its header with no points, the rest is skipped to the next item.
    fn torn(&mut self, e: Error) {
        if self.inside.take().is_some() {
            self.broken = self.rd.take();
            self.skipping = true;
        } else if !self.skipping && !self.closed {
            self.outside.get_or_insert(e);
        }
    }

    /// The end of the item the loop is in, when it is broken or its own end tag did not come.
    fn close(&mut self) -> Result<()> {
        if self.inside.take().is_some() {
            self.broken = self.rd.take();
            self.skipping = true;
        }
        match self.broken.take() {
            Some(mut h) => {
                h.arrays.clear();
                self.finish(h, true)
            }
            None => Ok(()),
        }
    }

    /// Whether the item the loop is in, whole or broken, is a chromatogram.
    fn chromatogram(&self) -> Option<bool> {
        self.inside
            .or_else(|| self.broken.as_ref().map(|h| h.chromatogram))
    }

    /// The start of an item: the one before it ends here if it did not yet. A spectrum still open where the chromatograms start has lost its list's end
    /// tag too: it has no end, and the scan table does not count it.
    fn open(&mut self, chromatogram: bool) -> Result<()> {
        if self.chromatogram() == Some(false) && chromatogram {
            (self.inside, self.broken) = (None, None);
            self.outside
                .get_or_insert_with(|| xml_error("spectrum without end"));
            self.rd.take();
        }
        self.close()?;
        self.skipping = false;
        self.inside = Some(chromatogram);
        Ok(())
    }

    fn end(&mut self, name: &str) -> Result<()> {
        let item = matches!(name, "spectrum" | "chromatogram");
        let list = matches!(name, "spectrumList" | "chromatogramList");
        let same = (item || list) && self.chromatogram() == Some(name.starts_with('c'));
        let h = self.rd.end(name).filter(|_| !self.skipping);
        match h {
            Some(h) => {
                self.inside = None;
                self.finish(h, false)
            }
            None if same => self.close(),
            None => Ok(()),
        }
    }

    /// A finished header becomes its item. `broken`: the item's XML broke, so it goes on as its header with no points (the table counts it, so the
    /// engine does too), `damaged`, counted by `parse`.
    fn finish(&mut self, h: Head, broken: bool) -> Result<()> {
        if h.chromatogram {
            let mut c = build::chromatogram(h, self.chrom)?;
            c.unreadable |= broken;
            self.out.chromatogram(c, self.f)?;
            self.chrom += 1;
            return Ok(());
        }
        self.read += 1;
        let (id, level) = (h.id.clone(), h.level());
        if let Some(mut s) = build::spectrum(h, self.spec, &self.levels)? {
            s.unreadable |= broken;
            self.out.spectrum(s, self.f)?;
            self.spec += 1;
        }
        self.levels.push(id, level);
        Ok(())
    }
}

pub(super) fn parse_loop<R: Read>(
    reader: R,
    f: &mut dyn FnMut(Item),
    out: &mut dyn Decode,
) -> Result<Losses> {
    let mut xml = Reader::from_reader(Mend::new(reader));
    let mut buf = Vec::new();
    let mut it = Items {
        f,
        out,
        levels: build::Levels::default(),
        rd: spechead::Reader::default(),
        spec: 0,
        chrom: 0,
        read: 0,
        inside: None,
        broken: None,
        skipping: false,
        closed: false,
        outside: None,
    };
    it.rd.keep_binary = true;
    let mut in_analyzer = false;
    // items the lists declare and the items met: a file that declares some and shows none was not understood
    let (mut declared, mut met) = (0usize, 0usize);
    // the spectra the list declares, and whether the document opens and closes
    let (mut spec_declared, mut opened) = (0usize, false);
    loop {
        let at = xml.buffer_position();
        let ev = match xml.read_event_into(&mut buf) {
            // every syntax error of the reader is input that ends inside a markup: a cut file, read up to its last whole item
            Err(quick_xml::Error::Syntax(_)) => break,
            // the source itself failed (a disk, a cancelled build): never a damage of the file
            Err(e @ quick_xml::Error::Io(_)) => return Err(xml_error(e)),
            Err(e) if xml.buffer_position() > at => {
                it.torn(xml_error(e));
                // the reader keeps the broken element open: end tags are not matched from here on
                xml.config_mut().check_end_names = false;
                xml.config_mut().allow_unmatched_ends = true;
                buf.clear();
                continue;
            }
            ev => ev.map_err(xml_error)?,
        };
        match ev {
            Event::Eof => break,
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(ev, Event::Empty(_));
                let name = local(e.local_name().into_inner());
                let (a, bad) = attrs(e);
                let item = matches!(name, "spectrum" | "chromatogram");
                match name {
                    TORN => {
                        it.torn(xml_error("broken tag"));
                        xml.config_mut().check_end_names = false;
                        xml.config_mut().allow_unmatched_ends = true;
                        buf.clear();
                        continue;
                    }
                    "mzML" => opened = true,
                    "analyzer" if !empty => in_analyzer = true,
                    "cvParam" if in_analyzer => it.out.item(
                        Item::Analyzer(get(&a, "name").unwrap_or("").to_string()),
                        it.f,
                    )?,
                    "spectrumList" | "chromatogramList" => {
                        let c = list_count(&a);
                        declared += c;
                        // the first list, as in the scan table: a second one is a copy of a damaged file
                        if name == "spectrumList" && spec_declared == 0 {
                            spec_declared = c;
                        }
                    }
                    _ if item => {
                        met += 1;
                        it.open(name == "chromatogram")?;
                    }
                    _ => {}
                }
                if !it.skipping {
                    it.rd.start(name, &a, empty && !item);
                }
                // `<spectrum .../>` is a whole item with nothing in it
                if item && empty {
                    it.end(name)?;
                }
                // a tag whose attributes do not read is broken as a cut one is
                if bad {
                    it.torn(xml_error("broken attribute"));
                }
            }
            Event::Text(ref t) if it.rd.in_binary() => {
                // base64 has no entities and decode_array drops white space itself: take the raw text unless it has a reference
                if t.contains('&') {
                    it.rd.text(&t.xml10_content());
                } else {
                    it.rd.text(t);
                }
            }
            Event::CData(ref t) if it.rd.in_binary() => it.rd.text(&t[..]),
            Event::End(ref e) => {
                let name = local(e.local_name().into_inner());
                match name {
                    "analyzer" => in_analyzer = false,
                    "mzML" => it.closed = true,
                    _ => {}
                }
                it.end(name)?;
            }
            _ => {}
        }
        buf.clear();
    }
    if met == 0 && declared > 0 {
        return Err(Error::new("err.file.mzmlNoItems").with("count", declared));
    }
    // a broken place outside the items, or an end that is missing with every declared spectrum read: something of the file is lost, and it is told
    if it.outside.is_some() || (opened && !it.closed && it.read >= spec_declared) {
        // with no item at all there is nothing to open
        if let Some(e) = it.outside.filter(|_| met == 0) {
            return Err(e);
        }
        it.out.item(Item::Damaged { chromatogram: true }, it.f)?;
    }
    let cause = if it.closed {
        FEWER
    } else {
        crate::readers::TRUNCATED
    };
    Ok(Losses::of(spec_declared, it.read, cause))
}
