//! The elements of an mzML as small trees, one spectrum or chromatogram at a time: the text of a binary array is never kept, only where it is in the file.
use std::collections::HashMap;
use std::io::Read;

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

/// Bytes read from the file at once.
const BLOCK: usize = 256 << 10;

#[derive(Debug, Default, Clone)]
pub struct El {
    pub name: String,
    attrs: Vec<(String, String)>,
    pub kids: Vec<El>,
    /// Offset and bytes of the text, for a `<binary>`.
    pub text: (u64, usize),
}

impl El {
    fn of(e: &BytesStart) -> El {
        let attrs = e
            .attributes()
            .with_checks(false)
            .filter_map(|a| a.ok())
            .map(|a| {
                let v = a.normalized_value(quick_xml::XmlVersion::Implicit1_0);
                (
                    a.key.into_inner().to_string(),
                    v.unwrap_or_default().into_owned(),
                )
            })
            .collect();
        El {
            name: e.name().into_inner().to_string(),
            attrs,
            ..Default::default()
        }
    }
    pub fn attr(&self, name: &str) -> Option<&str> {
        let a = self.attrs.iter().find(|(k, _)| k == name)?;
        (!a.1.is_empty()).then_some(a.1.as_str())
    }
    pub fn num<T: std::str::FromStr>(&self, name: &str) -> Option<T> {
        self.attr(name)?.trim().parse().ok()
    }
    pub fn kid(&self, name: &str) -> Option<&El> {
        self.kids.iter().find(|k| k.name == name)
    }
    /// The items of the list `list` below this element.
    pub fn items(&self, list: &str) -> &[El] {
        self.kid(list).map_or(&[], |l| &l.kids)
    }
}

/// The parameters of a file that several elements share (`referenceableParamGroup`).
pub type Groups = HashMap<String, Vec<El>>;

/// A part of the file, in the order the format gives them.
pub enum Part<'a> {
    /// `<mzML>` with everything before the run, and the run with its attributes and parameters alone.
    Head(&'a El),
    /// Before its first list, whose default data processing comes with it.
    Run(&'a El, Option<&'a str>),
    /// A spectrum or a chromatogram; the list it is in gives the default data processing.
    Item(&'a El, &'a El),
}

struct Stream<'a> {
    src: &'a mut dyn ReadAt,
    size: u64,
    pos: u64,
}

impl Read for Stream<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = usize::try_from(self.size - self.pos).unwrap_or(usize::MAX);
        let n = buf.len().min(left);
        self.src
            .read_at(self.pos, &mut buf[..n])
            .map_err(|e| std::io::Error::other(e.to_json()))?;
        self.pos += n as u64;
        Ok(n)
    }
}

fn xml(e: impl ToString) -> Error {
    Error::new("err.file.xml").with("detail", e)
}

/// Takes a part, the place reached in the file and the file, to read an array of the part.
type Sink<'a> = dyn FnMut(Part, u64, &mut dyn ReadAt) -> Result<()> + 'a;

/// Reads the mzML once from start to end and gives its parts to `sink`.
pub fn walk(src: &mut dyn ReadAt, size: u64, sink: &mut Sink) -> Result<()> {
    let s = Stream { src, size, pos: 0 };
    let mut r = Reader::from_reader(std::io::BufReader::with_capacity(BLOCK, s));
    let (mut buf, mut stack) = (Vec::new(), Vec::<El>::new());
    let mut run = false;
    loop {
        let at = r.buffer_position();
        let ev = r.read_event_into(&mut buf).map_err(xml)?;
        let empty = matches!(ev, Event::Empty(_));
        match &ev {
            Event::Eof => return Err(xml("no </mzML>")),
            Event::Start(e) | Event::Empty(e) => {
                let el = El::of(e);
                match (el.name.as_str(), stack.last()) {
                    ("run", Some(head)) => sink(Part::Head(head), at, r.get_mut().get_mut().src)?,
                    ("spectrumList" | "chromatogramList", Some(up)) if !run => {
                        run = true;
                        let part = Part::Run(up, el.attr("defaultDataProcessingRef"));
                        sink(part, at, r.get_mut().get_mut().src)?;
                    }
                    _ => {}
                }
                stack.push(el);
            }
            Event::Text(_) => {
                if let Some(e) = stack.last_mut().filter(|e| e.name == "binary") {
                    e.text = (at, (r.buffer_position() - at) as usize);
                }
            }
            _ => {}
        }
        if empty || matches!(ev, Event::End(_)) {
            let el = stack.pop().ok_or_else(|| xml("an end without a start"))?;
            match (el.name.as_str(), stack.last_mut()) {
                ("mzML", _) => return Ok(()),
                ("spectrum" | "chromatogram", Some(list)) => {
                    sink(Part::Item(&el, list), at, r.get_mut().get_mut().src)?;
                }
                ("run", _) if !run => {
                    sink(Part::Run(&el, None), at, r.get_mut().get_mut().src)?;
                }
                (_, Some(up)) => up.kids.push(el),
                _ => return Err(xml("not an mzML")),
            }
        }
        buf.clear();
    }
}
