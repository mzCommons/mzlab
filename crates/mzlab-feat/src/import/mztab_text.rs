//! The text of an mzTab-M file (`mztab`): its metadata, its three table sections, and the small notations of its cells (`null`, `|` lists, parameters).

use super::delim::jstrim;
use std::cell::RefCell;

/// A cell as text: `null` is the empty string.
pub fn known(s: &str) -> &str {
    let s = jstrim(s);
    if s.eq_ignore_ascii_case("null") {
        ""
    } else {
        s
    }
}

/// One table section: its header and its rows, without the line code, and the columns a reader asked for.
#[derive(Default)]
pub struct Part<'a> {
    pub head: Vec<&'a str>,
    pub rows: Vec<Vec<&'a str>>,
    pub read: RefCell<Vec<usize>>,
}

impl<'a> Part<'a> {
    pub fn col(&self, name: &str) -> Option<usize> {
        let i = self.head.iter().position(|h| h.eq_ignore_ascii_case(name));
        self.read.borrow_mut().extend(i);
        i
    }

    /// The columns `PREFIX[n]SUFFIX`, by `n`.
    pub fn numbered(&self, prefix: &str, suffix: &str) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = self
            .head
            .iter()
            .enumerate()
            .filter_map(|(i, h)| Some((index_of(h, prefix, suffix)?, i)))
            .collect();
        self.read.borrow_mut().extend(out.iter().map(|c| c.1));
        crate::sortc::by(&mut out, |a, b| a.cmp(b));
        out
    }

    /// The columns with a value in some row that nobody asked for, one name for all the numbers of a column.
    pub fn unread(&self, code: &str) -> Vec<String> {
        let read = self.read.borrow();
        let mut out: Vec<String> = Vec::new();
        for (i, h) in self.head.iter().enumerate() {
            let has = || self.rows.iter().any(|r| !at(r, Some(i)).is_empty());
            if !h.is_empty() && !read.contains(&i) && has() {
                push_new(&mut out, format!("{code} {}", any_number(h)));
            }
        }
        out
    }
}

pub fn at<'a>(r: &[&'a str], i: Option<usize>) -> &'a str {
    i.and_then(|i| r.get(i)).map_or("", |s| known(s))
}

pub fn push_new(out: &mut Vec<String>, s: String) {
    if !out.contains(&s) {
        out.push(s);
    }
}

/// `n` of `PREFIX[n]SUFFIX`.
pub fn index_of(s: &str, prefix: &str, suffix: &str) -> Option<usize> {
    let r = s.strip_prefix(prefix)?.strip_prefix('[')?;
    let (n, rest) = r.split_once(']')?;
    (rest == suffix).then(|| n.parse().ok())?
}

/// `assay[12]` as `assay[n]`.
pub fn any_number(s: &str) -> String {
    let mut out = String::new();
    for (i, p) in s.split('[').enumerate() {
        match p.split_once(']') {
            Some((n, rest)) if i > 0 && n.bytes().all(|b| b.is_ascii_digit()) => {
                out.push_str("[n]");
                out.push_str(rest);
            }
            _ => {
                out.push_str(if i > 0 { "[" } else { "" });
                out.push_str(p);
            }
        }
    }
    out
}

/// The items of a `|` list; an empty item keeps its place.
pub fn items(s: &str) -> Vec<&str> {
    if s.is_empty() {
        return vec![];
    }
    s.split('|').map(known).collect()
}

/// The name in a parameter `[CV, accession, name, value]`; other text as it is.
pub fn param_name(s: &str) -> &str {
    let inner = s.strip_prefix('[').and_then(|r| r.strip_suffix(']'));
    let Some(inner) = inner else { return s };
    let rest = inner.splitn(3, ',').nth(2).unwrap_or(inner).trim();
    match rest.strip_prefix('"').and_then(|r| r.split_once('"')) {
        Some((quoted, _)) => quoted,
        None => rest.rsplit_once(',').map_or(rest, |p| p.0).trim(),
    }
}

/// The metadata: the lines `MTD key value` and the ones a reader asked for.
#[derive(Default)]
pub struct Meta<'a> {
    pub lines: Vec<(&'a str, &'a str)>,
    pub read: RefCell<Vec<usize>>,
}

impl<'a> Meta<'a> {
    pub fn all(&self, want: impl Fn(&str) -> bool) -> Vec<(&'a str, &'a str)> {
        let hit = |i: &usize| want(self.lines[*i].0);
        let found: Vec<usize> = (0..self.lines.len()).filter(hit).collect();
        self.read.borrow_mut().extend(&found);
        found.iter().map(|i| self.lines[*i]).collect()
    }
    pub fn get(&self, key: &str) -> &'a str {
        self.all(|k| k == key).first().map_or("", |l| l.1)
    }
}

pub struct File<'a> {
    pub meta: Meta<'a>,
    pub molecules: Part<'a>,
    pub features: Part<'a>,
    pub evidence: Part<'a>,
}

pub fn sections(text: &str) -> File<'_> {
    let (mut meta, mut parts) = (
        Meta::default(),
        [Part::default(), Part::default(), Part::default()],
    );
    for line in text.trim_start_matches('\u{feff}').lines() {
        let Some((code, rest)) = line.split_once('\t') else {
            continue;
        };
        let which = match code {
            "MTD" => {
                let (k, v) = rest.split_once('\t').unwrap_or((rest, ""));
                meta.lines.push((jstrim(k), known(v)));
                continue;
            }
            "SMH" | "SML" => 0,
            "SFH" | "SMF" => 1,
            "SEH" | "SME" => 2,
            _ => continue,
        };
        let cells = rest.split('\t').map(jstrim).collect();
        if code.ends_with('H') {
            parts[which].head = cells;
        } else {
            parts[which].rows.push(cells);
        }
    }
    let [molecules, features, evidence] = parts;
    File {
        meta,
        molecules,
        features,
        evidence,
    }
}
