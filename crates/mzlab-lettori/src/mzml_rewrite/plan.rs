//! The first pass: walks the elements and notes every change of the structure as an `Edit` of the bytes. A broken place inside a spectrum or a chromatogram takes that
//! one out, as arrays that cannot be decoded do; the walk goes on from the next place it knows. A list or a run that was never closed is closed, a list whose start
//! is lost is opened again.
use std::io::BufRead;

use mzlab_core::error::{Error, Result};
use mzlab_core::mzml::TORN;
use mzlab_core::mzmlwrite::esc;
use mzlab_core::sortc::SortC as _;

use super::arrays::Arrays;
use super::tags::{attr, is_aside, is_empty, is_sound, name, set, Tags};
use super::xml;

/// The bytes `at..end` become `text`.
#[derive(Debug)]
pub struct Edit {
    pub at: u64,
    pub end: u64,
    pub text: String,
}

/// A `<dataProcessing>`: the order and the program of its last method.
#[derive(Debug, Default)]
pub struct Processing {
    pub order: u64,
    pub software: String,
}

#[derive(Debug, Default)]
pub struct Plan {
    /// In the order of the file.
    pub edits: Vec<Edit>,
    /// Id and version of each `<software>`.
    pub software: Vec<(String, String)>,
    pub processing: Vec<Processing>,
    /// The id the file gives the PSI-MS vocabulary.
    pub cv: String,
    pub lost: u64,
    pub counts: u64,
    pub cut: bool,
}

/// An element that is open.
struct Open {
    name: String,
    /// The place of its start tag, and the tag when it has a `count`.
    at: (u64, u64),
    tag: String,
    /// Children but the parameters: what `count` counts.
    kids: u64,
}

const LISTS: [&str; 2] = ["spectrumList", "chromatogramList"];

/// 0 for a spectrum and its list, 1 for a chromatogram and its list.
fn kind(name: &str) -> Option<usize> {
    match name {
        "spectrum" | "spectrumList" => Some(0),
        "chromatogram" | "chromatogramList" => Some(1),
        _ => None,
    }
}

fn is_param(name: &str) -> bool {
    matches!(name, "cvParam" | "userParam" | "referenceableParamGroupRef")
}

/// Tags the walk can go on from after a broken place.
fn is_landmark(name: &str) -> bool {
    let bare = name.strip_prefix('/').unwrap_or(name);
    let item = matches!(name, "spectrum" | "chromatogram");
    item || LISTS.contains(&bare) || matches!(name, "/run" | "/mzML") || is_tail(name)
}

/// What comes after `</mzML>` in an indexed file.
fn is_tail(name: &str) -> bool {
    matches!(
        name,
        "indexList" | "indexListOffset" | "fileChecksum" | "/indexedmzML"
    )
}

#[derive(Default)]
struct Walk {
    plan: Plan,
    stack: Vec<Open>,
    /// The depth of the spectrum or chromatogram that is open.
    item: Option<usize>,
    /// Where the bytes to leave out start, after a broken place.
    skip: Option<u64>,
    /// The lists that were opened, with the number of items the file declares.
    lists: [Option<u64>; 2],
    kept: [u64; 2],
    dropped: [u64; 2],
    default_processing: Option<String>,
    run: bool,
    done: bool,
    arrays: Arrays,
}

impl Walk {
    fn top(&self) -> &str {
        self.stack.last().map_or("", |o| &o.name)
    }

    fn edit(&mut self, at: u64, end: u64, text: impl Into<String>) {
        let text = text.into();
        self.plan.edits.push(Edit { at, end, text });
    }

    fn push(&mut self, name: &str, tag: &str, at: (u64, u64)) {
        let counted = name.ends_with("List");
        self.stack.push(Open {
            name: name.into(),
            at,
            tag: if counted { tag.into() } else { String::new() },
            kids: 0,
        });
    }

    fn pop(&mut self) {
        let Some(o) = self.stack.pop() else { return };
        self.closed(o);
    }

    /// An element has ended: its `count` is what it holds.
    fn closed(&mut self, mut o: Open) {
        if let Some(up) = self.stack.last_mut().filter(|_| !is_param(&o.name)) {
            up.kids += 1;
        }
        let ours = LISTS.contains(&o.name.as_str());
        let count = attr(&o.tag, "count").map(|c| c.trim().parse::<u64>());
        // a list made here (`at` empty) has no start tag in the file
        if count == Some(Ok(o.kids)) || (count.is_none() && !ours) {
            return;
        }
        set(&mut o.tag, "count", &o.kids.to_string());
        if o.at.0 < o.at.1 {
            self.plan.counts += 1;
        }
        self.edit(o.at.0, o.at.1, o.tag);
    }

    /// Something is broken at `at`: it goes, with the spectrum or chromatogram it is in.
    fn broken(&mut self, at: u64) -> Result<()> {
        if !self.run {
            return Err(xml("the header of the mzML is damaged"));
        }
        let from = match self.item.take() {
            Some(depth) => {
                let from = self.stack.get(depth).map_or(at, |o| o.at.0);
                self.stack.truncate(depth);
                self.plan.edits.retain(|e| e.at < from);
                from
            }
            None => at,
        };
        let k = kind(self.top()).unwrap_or(usize::from(self.lists[1].is_some()));
        self.dropped[k] += 1;
        self.skip = Some(from);
        Ok(())
    }

    fn close_list(&mut self, at: u64) {
        if let Some(k) = kind(self.top())
            && !self.emptied(at)
        {
            self.edit(at, at, format!("</{}>\n", LISTS[k]));
            self.pop();
        }
    }

    /// A `chromatogramList` that lost all it had goes, up to `end`: the schema wants one chromatogram at least.
    fn emptied(&mut self, end: u64) -> bool {
        let gone = |o: &&Open| o.name == LISTS[1] && o.kids == 0 && self.dropped[1] > 0;
        let Some(from) = self.stack.last().filter(gone).map(|o| o.at.0) else {
            return false;
        };
        self.stack.pop();
        self.plan.edits.retain(|e| e.at < from);
        self.edit(from, end, "");
        true
    }

    /// The spectrum or chromatogram that ends at `end` goes: its data cannot be read.
    fn leave_out(&mut self, end: u64) {
        self.item = None;
        let Some(o) = self.stack.pop() else { return };
        let from = o.at.0;
        self.plan.edits.retain(|e| e.at < from);
        self.dropped[kind(&o.name).unwrap_or(0)] += 1;
        self.edit(from, end, "");
    }

    /// A spectrum or a chromatogram starts: its list is open, or is opened when its start was lost.
    fn item(&mut self, k: usize, tag: &str, at: (u64, u64)) -> Result<()> {
        if self.top() != LISTS[k] {
            if self.lists[k].is_some() || (self.top() != "run" && kind(self.top()).is_none()) {
                return self.broken(at.0);
            }
            self.close_list(at.0);
            let by = self.default_processing.clone().unwrap_or_default();
            let start = format!("<{} defaultDataProcessingRef=\"{}\">", LISTS[k], esc(&by));
            self.lists[k] = Some(0);
            self.push(LISTS[k], &start, (at.0, at.0));
        }
        self.arrays.start(tag);
        if is_empty(tag) {
            if let Some(o) = self.stack.last_mut() {
                o.kids += 1;
            }
            self.kept[k] += 1;
        } else {
            self.item = Some(self.stack.len());
            self.push(["spectrum", "chromatogram"][k], tag, at);
        }
        Ok(())
    }

    fn list(&mut self, k: usize, tag: &str, at: (u64, u64)) -> Result<()> {
        if self.lists[k].is_some() {
            return self.broken(at.0);
        }
        self.close_list(at.0);
        if self.top() != "run" {
            return self.broken(at.0);
        }
        let declared = attr(tag, "count").and_then(|c| c.trim().parse().ok());
        self.lists[k] = Some(declared.unwrap_or(0));
        self.push(LISTS[k], tag, at);
        if is_empty(tag) {
            self.pop();
        }
        Ok(())
    }

    /// Closes what is open; `from`: the rest of the file is left out.
    fn end(&mut self, at: u64, from: Option<u64>) {
        self.close_list(at);
        let mut text = String::new();
        while let Some(o) = self.stack.pop() {
            text += &format!("</{}>\n", o.name);
        }
        text.truncate(text.trim_end().len());
        self.edit(from.unwrap_or(at), from.map_or(at, |_| u64::MAX), text);
        self.done = true;
    }

    /// The tags that make the structure around the spectra; true when `n` is one of them.
    fn landmark(&mut self, n: &str, tag: &str, at: (u64, u64)) -> Result<bool> {
        match (n, n.strip_prefix('/')) {
            ("spectrum" | "chromatogram", _) => self.item(kind(n).unwrap_or(0), tag, at)?,
            ("spectrumList" | "chromatogramList", _) => self.list(kind(n).unwrap_or(0), tag, at)?,
            (_, Some(l @ ("spectrumList" | "chromatogramList"))) => {
                if self.top() == l {
                    if !self.emptied(at.1) {
                        self.pop();
                    }
                } else {
                    self.edit(at.0, at.1, "");
                }
            }
            ("/run", _) => {
                self.close_list(at.0);
                if self.top() == "run" {
                    self.pop();
                } else {
                    self.edit(at.0, at.1, "");
                }
            }
            ("/mzML", _) => {
                self.close_list(at.0);
                if self.top() == "run" {
                    self.edit(at.0, at.0, "</run>\n");
                    self.pop();
                }
                self.done = true;
            }
            _ if is_tail(n) => self.end(at.0, Some(at.0)),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// What the header says that the copy needs.
    fn note(&mut self, n: &str, tag: &str) {
        let of = |k| attr(tag, k).unwrap_or_default().to_string();
        match n {
            "cv" if of("id") == "MS" || self.plan.cv.is_empty() => self.plan.cv = of("id"),
            "software" => self.plan.software.push((of("id"), of("version"))),
            "dataProcessing" => {
                self.default_processing.get_or_insert(of("id"));
                self.plan.processing.push(Processing::default());
            }
            "processingMethod" => {
                if let Some(p) = self.plan.processing.last_mut() {
                    p.order = of("order").trim().parse().unwrap_or(p.order + 1);
                    p.software = of("softwareRef");
                }
            }
            _ => {}
        }
    }

    /// A tag at `at`, after the text that starts at `before`; `stray`: that text has letters where there can be none.
    fn tag(&mut self, tag: &str, (before, at, end): (u64, u64, u64), stray: bool) -> Result<()> {
        let n = if is_sound(tag) { name(tag) } else { TORN };
        if let Some(from) = self.skip {
            if !is_landmark(n) {
                return Ok(());
            }
            self.skip = None;
            self.edit(from, at, "");
            self.landmark(n, tag, (at, end))?;
            return Ok(());
        }
        let binary = self.top() == "binary" && (n == "/binary" || is_aside(n));
        if n == TORN || (stray && !binary) {
            let from = if stray { before } else { at };
            self.broken(from)?;
            // the tag after a stray text can be sound
            return if n == TORN {
                Ok(())
            } else {
                self.tag(tag, (at, at, end), false)
            };
        }
        // the arrays of the item, and before the run the groups of parameters
        if n != TORN && (self.item.is_some() || !self.run) {
            self.arrays.tag(n, tag);
        }
        if is_aside(n) {
            return Ok(());
        }
        if matches!(
            n,
            "spectrumDescription" | "acquisitionList" | "softwareParam"
        ) {
            return Err(Error::new("err.file.mzmlDraft"));
        }
        if self.run && self.item.is_none() {
            if self.landmark(n, tag, (at, end))? {
                return Ok(());
            }
            if !is_param(n.trim_start_matches('/')) {
                return self.broken(at);
            }
        }
        if self.item.is_some() && is_landmark(n) {
            // the end of the spectrum was lost
            self.broken(at)?;
            return self.tag(tag, (at, at, end), false);
        }
        if let Some(closes) = n.strip_prefix('/') {
            if self.top() != closes {
                return self.broken(at);
            }
            let item_ends = self.item == Some(self.stack.len().saturating_sub(1));
            if item_ends && self.arrays.unreadable()? {
                self.leave_out(end);
                return Ok(());
            }
            self.pop();
            if self.item == Some(self.stack.len()) {
                self.item = None;
                self.kept[kind(closes).unwrap_or(0)] += 1;
            }
            return Ok(());
        }
        if !self.run {
            self.note(n, tag);
        }
        if n == "indexedmzML" && self.stack.is_empty() {
            return Ok(());
        }
        if self.stack.is_empty() && n != "mzML" {
            return Err(xml("the first element is not <mzML>"));
        }
        self.run |= n == "run";
        self.push(n, tag, (at, end));
        if is_empty(tag) {
            self.pop();
        }
        Ok(())
    }

    fn finish(mut self) -> Result<Plan> {
        let kept = self.kept[0] + self.kept[1];
        let hurt = self.plan.cut || self.dropped != [0, 0];
        if hurt {
            for k in 0..2 {
                let declared = self.lists[k].unwrap_or(0);
                let missing = declared.saturating_sub(self.kept[k]);
                self.plan.lost += missing.max(self.dropped[k]);
            }
            if kept == 0 {
                return Err(xml("no whole spectrum or chromatogram"));
            }
        }
        self.plan.edits.sortc_by_key(|e| e.at);
        Ok(self.plan)
    }
}

/// The changes the mzML `r` needs.
pub fn of(r: impl BufRead) -> Result<Plan> {
    let (mut tags, mut w) = (Tags::new(r), Walk::default());
    let mut tag = String::new();
    while !w.done {
        let before = tags.pos;
        let mut solid = false;
        let keep = w.arrays.in_binary && w.item.is_some() && w.skip.is_none();
        let more = tags.text(&mut |b| {
            solid |= b.iter().fold(false, |a, c| a | (*c > b' '));
            if keep {
                w.arrays.text(b);
            }
            Ok(())
        })?;
        let at = tags.pos;
        if !more || !tags.tag(&mut tag)? {
            // the file ends here: a spectrum that was open is not whole
            if !w.run {
                return Err(xml(if w.stack.is_empty() {
                    "no <mzML> element"
                } else {
                    "the file ends in its header"
                }));
            }
            if w.item.is_some() {
                w.broken(at)?;
            }
            let from = w.skip.unwrap_or(before);
            w.plan.cut = true;
            w.end(from, Some(from));
            break;
        }
        w.tag(&tag, (before, at, tags.pos), solid && !w.stack.is_empty())?;
    }
    w.finish()
}
