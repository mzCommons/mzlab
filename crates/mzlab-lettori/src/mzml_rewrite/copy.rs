//! The second pass: the mzML with the edits of the plan, copied into an `indexedmzML` with the indexes, the ids and the names of the terms made right.
use std::collections::VecDeque;
use std::io::{BufRead, Read, Write};

use mzlab_core::error::Result;
use mzlab_core::mzml_validate::{is_former_name, term_name};
use mzlab_core::mzmlwrite::indexed_out::IndexedOut;
use mzlab_core::mzmlwrite::{ascii_refs, CV_VERSION};
use mzlab_core::spechead::tags::unescape;

use super::plan::{Edit, Plan};
use super::tags::{attr, escape_values, is_aside, name, set, Tags};
use super::Summary;
use crate::term_today;

/// The bytes of `inner` with the edits.
struct Edited<R> {
    inner: R,
    pos: u64,
    edits: VecDeque<Edit>,
    /// The text given in place of the last edit, how much of it was read, and where the file goes on.
    text: String,
    given: usize,
    skip_to: u64,
}

impl<R: BufRead> BufRead for Edited<R> {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        while self.given == self.text.len() {
            if self.pos < self.skip_to {
                let n = self.inner.fill_buf()?.len();
                if n == 0 {
                    break;
                }
                let n = n.min(usize::try_from(self.skip_to - self.pos).unwrap_or(n));
                self.inner.consume(n);
                self.pos += n as u64;
            } else if self.edits.front().is_some_and(|e| e.at <= self.pos) {
                let e = self.edits.pop_front();
                (self.text, self.skip_to) = e.map(|e| (e.text, e.end)).unwrap_or_default();
                self.given = 0;
            } else {
                break;
            }
        }
        if self.given < self.text.len() {
            return Ok(self.text.as_bytes().get(self.given..).unwrap_or_default());
        }
        let left = self.edits.front().map_or(u64::MAX, |e| e.at - self.pos);
        let b = self.inner.fill_buf()?;
        let n = b.len().min(usize::try_from(left).unwrap_or(usize::MAX));
        Ok(b.get(..n).unwrap_or_default())
    }

    fn consume(&mut self, n: usize) {
        if self.given < self.text.len() {
            self.given += n;
        } else {
            self.inner.consume(n);
            self.pos += n as u64;
        }
    }
}

impl<R: BufRead> Read for Edited<R> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let n = self.fill_buf()?.read(out)?;
        self.consume(n);
        Ok(n)
    }
}

/// The `<software>` of the rewrite.
struct Own {
    id: String,
    /// The file has it already: it was written by this version.
    there: bool,
}

impl Own {
    fn of(plan: &Plan) -> Own {
        let taken = |id: &str| plan.software.iter().find(|(i, _)| i == id);
        for n in 1u32.. {
            let id = match n {
                1 => "mzlab-rewrite".to_string(),
                n => format!("mzlab-rewrite-{n}"),
            };
            match taken(&id) {
                Some((_, v)) if v != mzlab_core::version() => {}
                found => {
                    return Own {
                        there: found.is_some(),
                        id,
                    }
                }
            }
        }
        Own {
            id: String::new(),
            there: true,
        }
    }
}

struct Copy<'a> {
    out: IndexedOut<'a>,
    plan: Plan,
    own: Own,
    sum: Summary,
    /// `<dataProcessing>` elements closed so far.
    processing: usize,
}

/// The name of today of the term `acc` that the file calls `now`, when it is another one. A name that never was the one of the term stays: the validator tells it.
fn renamed(acc: &str, now: &str) -> Option<&'static str> {
    let today = term_name(acc)?;
    let same = |n: &str| n.trim().eq_ignore_ascii_case(today);
    let old =
        || term_today::is_renamed(acc) || is_former_name(acc, now) || same(now) || now.is_empty();
    (today != now && old()).then_some(today)
}

impl Copy<'_> {
    fn terms(&mut self, tag: &mut String) {
        for (acc, key) in [("accession", "name"), ("unitAccession", "unitName")] {
            let Some(a) = attr(tag, acc) else { continue };
            let now = unescape(attr(tag, key).unwrap_or_default(), true);
            if let Some(today) = renamed(a, &now) {
                self.sum.terms += 1;
                set(tag, key, today);
            }
        }
    }

    /// The position, the id and the place in the index of a spectrum or a chromatogram.
    fn item(&mut self, tag: &mut String, spectrum: bool) {
        let (s, c) = self.out.counts();
        let n = if spectrum { s } else { c };
        let index = n.to_string();
        if attr(tag, "index") != Some(&index) {
            set(tag, "index", &index);
        }
        let had = attr(tag, "id").map(|i| unescape(i, true).into_owned());
        let had = had.filter(|i| !i.is_empty());
        let id = had.clone().unwrap_or_else(|| format!("index={n}"));
        let id = self.out.unique(spectrum, id);
        if had.as_ref() != Some(&id) {
            self.sum.ids += 1;
            set(tag, "id", &id);
        }
        self.out.mark(spectrum, id, self.out.at());
    }

    /// What is written before the end tag `n` to record the rewrite.
    fn record(&mut self, n: &str) -> String {
        let cv = &self.plan.cv;
        match n {
            "/softwareList" if !self.own.there => format!(
                "<software id=\"{}\" version=\"{}\"><cvParam cvRef=\"{cv}\" accession=\"MS:1000799\" name=\"custom unreleased software tool\" value=\"mzLab\"/></software>\n",
                self.own.id,
                mzlab_core::version(),
            ),
            "/dataProcessing" => {
                self.processing += 1;
                let p = self.plan.processing.get(self.processing - 1);
                p.filter(|p| p.software != self.own.id && !self.plan.software.is_empty())
                    .map(|p| {
                        format!(
                            "<processingMethod order=\"{}\" softwareRef=\"{}\"><cvParam cvRef=\"{cv}\" accession=\"MS:1000544\" name=\"Conversion to mzML\" value=\"\"/></processingMethod>\n",
                            p.order + 1,
                            self.own.id
                        )
                    })
                    .unwrap_or_default()
            }
            _ => String::new(),
        }
    }

    fn tag(&mut self, tag: &mut String) -> Result<()> {
        // a reference means nothing inside a comment or an instruction: they stay as they are
        if is_aside(name(tag)) {
            return self.out.put(tag.as_bytes());
        }
        if !tag.starts_with("</") {
            escape_values(tag);
            self.terms(tag);
        }
        match name(tag) {
            "spectrum" => self.item(tag, true),
            "chromatogram" => self.item(tag, false),
            "cv" if attr(tag, "id") == Some("MS") => set(tag, "version", CV_VERSION),
            "softwareList" if !self.own.there => {
                let n = self.plan.software.len() + 1;
                set(tag, "count", &n.to_string());
            }
            n @ ("/softwareList" | "/dataProcessing") => {
                let more = self.record(n);
                self.out.put(ascii_refs(&more).as_bytes())?;
            }
            _ => {}
        }
        self.out.put(ascii_refs(tag).as_bytes())
    }

    /// Up to the `<mzML>` tag: a new declaration, the comments of the file and the start of the index wrapper.
    fn prolog(&mut self, tags: &mut Tags<impl BufRead>, tag: &mut String) -> Result<()> {
        self.out
            .put(b"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n")?;
        while tags.text(&mut |_| Ok(()))? && tags.tag(tag)? {
            match name(tag) {
                "mzML" => break,
                "!--" => {
                    self.out.put(tag.as_bytes())?;
                    self.out.put(b"\n")?;
                }
                _ => {}
            }
        }
        self.out.open()?;
        for (key, v) in [
            ("xmlns", "http://psi.hupo.org/ms/mzml"),
            ("version", "1.1.0"),
        ] {
            if attr(tag, key).is_none() {
                set(tag, key, v);
            }
        }
        self.tag(tag)
    }
}

pub fn run(r: impl BufRead, mut plan: Plan, out: &mut dyn Write) -> Result<Summary> {
    let edits = std::mem::take(&mut plan.edits).into();
    let mut tags = Tags::new(Edited {
        inner: r,
        pos: 0,
        edits,
        text: String::new(),
        given: 0,
        skip_to: 0,
    });
    let sum = Summary {
        lost: plan.lost,
        cut: plan.cut,
        counts: plan.counts,
        ..Summary::default()
    };
    let mut c = Copy {
        out: IndexedOut::new(out),
        own: Own::of(&plan),
        plan,
        sum,
        processing: 0,
    };
    let mut tag = String::new();
    c.prolog(&mut tags, &mut tag)?;
    while name(&tag) != "/mzML" {
        if !tags.text(&mut |b| c.out.put(b))? || !tags.tag(&mut tag)? {
            return Err(super::xml("no </mzML>"));
        }
        c.tag(&mut tag)?;
    }
    let (spectra, chromatograms) = c.out.counts();
    let bytes = c.out.finish()?;
    Ok(Summary {
        spectra: spectra as u64,
        chromatograms: chromatograms as u64,
        bytes,
        ..c.sum
    })
}
