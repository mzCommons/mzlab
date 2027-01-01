//! The mzML as texts and tags in turn. The bytes come from `Mend`, so every tag has its end and is UTF-8.
use std::io::BufRead;
use std::ops::Range;

use mzlab_core::error::Result;
use mzlab_core::mzml::windows_1252;
use mzlab_core::mzmlwrite::esc;

use super::xml;

pub struct Tags<R> {
    r: R,
    /// The place reached in the bytes of `r`.
    pub pos: u64,
}

impl<R: BufRead> Tags<R> {
    pub fn new(r: R) -> Self {
        Tags { r, pos: 0 }
    }

    /// Gives the text up to the next `<` to `sink`; false at the end of the file.
    pub fn text(&mut self, sink: &mut dyn FnMut(&[u8]) -> Result<()>) -> Result<bool> {
        loop {
            let b = self.r.fill_buf().map_err(xml)?;
            if b.is_empty() {
                return Ok(false);
            }
            // blocks of a fixed length: base64 is looked at in vectors
            let at = b.iter().position(|c| *c == b'<');
            let n = at.unwrap_or(b.len());
            sink(b.get(..n).unwrap_or_default())?;
            self.r.consume(n);
            self.pos += n as u64;
            if at.is_some() {
                return Ok(true);
            }
        }
    }

    /// The tag that starts here, whole; a comment, an instruction and a CDATA section are one too. False when the file ends in it.
    pub fn tag(&mut self, tag: &mut String) -> Result<bool> {
        let mut t = std::mem::take(tag).into_bytes();
        t.clear();
        let (mut quote, mut seen) = (0u8, 0);
        let whole = 'tag: loop {
            let had = self.r.read_until(b'>', &mut t).map_err(xml)?;
            self.pos += had as u64;
            if had == 0 || t.last() != Some(&b'>') {
                break false;
            }
            for (open, end) in [
                (&b"<!--"[..], &b"-->"[..]),
                (b"<?", b"?>"),
                (b"<![CDATA[", b"]]>"),
            ] {
                if t.starts_with(open) {
                    if t.len() >= open.len() + end.len() && t.ends_with(end) {
                        break 'tag true;
                    }
                    continue 'tag;
                }
            }
            // a `>` in a value does not end the tag
            for &c in t.get(seen..).unwrap_or_default() {
                match c {
                    b'"' | b'\'' if quote == 0 => quote = c,
                    _ if c == quote => quote = 0,
                    _ => {}
                }
            }
            seen = t.len();
            if quote == 0 {
                break true;
            }
        };
        // `Mend` lends a comment or an instruction as it is: its stray bytes are read as those of a tag
        *tag = String::from_utf8(t)
            .unwrap_or_else(|e| e.as_bytes().iter().map(|&b| windows_1252(b)).collect());
        if whole {
            unprefix(tag);
        }
        Ok(whole)
    }
}

/// The name of a tag: `spectrum`, `/spectrum`, `?xml`, `!--`.
pub fn name(tag: &str) -> &str {
    let t = tag.get(1..).unwrap_or_default();
    if t.starts_with("!--") {
        return "!--";
    }
    let end = t
        .bytes()
        .enumerate()
        .position(|(i, c)| c.is_ascii_whitespace() || c == b'>' || (c == b'/' && i > 0));
    t.get(..end.unwrap_or(t.len())).unwrap_or_default()
}

/// A tag that is not an element: a comment, an instruction, a DOCTYPE, a CDATA section.
pub fn is_aside(name: &str) -> bool {
    name.starts_with(['!', '?'])
}

/// The element has no content: `<x/>`.
pub fn is_empty(tag: &str) -> bool {
    tag.ends_with("/>")
}

/// Removes the namespace prefix of an element name (`<ns0:mzML xmlns:ns0="...">`): many readers know the bare names only.
fn unprefix(tag: &mut String) {
    let n = name(tag);
    if is_aside(n) {
        return;
    }
    let Some((p, bare)) = n.split_once(':') else {
        return;
    };
    let declared = format!(" xmlns:{}=", p.trim_start_matches('/'));
    let end = p.starts_with('/');
    let at = 1 + usize::from(end);
    let gone = n.len() - bare.len() - usize::from(end);
    tag.replace_range(at..at + gone, "");
    if !end && !tag.contains(" xmlns=") {
        *tag = tag.replacen(&declared, " xmlns=", 1);
    }
}

/// The attributes of a tag: the name and the place of the value.
fn attrs(tag: &str) -> impl Iterator<Item = (&str, Range<usize>)> {
    let mut at = 1 + name(tag).len();
    std::iter::from_fn(move || {
        let rest = tag.get(at..)?;
        let eq = rest.find('=')?;
        let key = rest.get(..eq)?.trim();
        let after = rest.get(eq + 1..)?;
        let open = eq + 1 + after.find(['"', '\''])?;
        let quote = rest.get(open..open + 1)?;
        let end = open + 1 + rest.get(open + 1..)?.find(quote)?;
        let value = at + open + 1..at + end;
        at += end + 1;
        Some((key, value))
    })
}

/// Whether the inside of a tag is XML: attributes with a white space before each, a name, a quoted value, and no name twice.
pub fn is_sound(tag: &str) -> bool {
    let n = name(tag);
    if is_aside(n) {
        return true;
    }
    let is_name = |s: &str| {
        !s.is_empty()
            && !s.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '.')
            && s.chars().all(|c| c.is_alphanumeric() || "_-.:".contains(c))
    };
    let bare = n.strip_prefix('/').unwrap_or(n);
    let mut at = 1 + n.len();
    let mut seen: Vec<&str> = Vec::new();
    for (key, v) in attrs(tag) {
        let gap = tag.get(at..v.start - 1).unwrap_or_default();
        let spaced = gap.starts_with(|c: char| c.is_ascii_whitespace());
        let to_value = gap
            .split_once('=')
            .is_some_and(|(_, t)| t.trim().is_empty());
        if !spaced || !to_value || !is_name(key) || seen.contains(&key) {
            return false;
        }
        seen.push(key);
        at = v.end + 1;
    }
    let rest = tag.get(at..).unwrap_or_default().trim_start();
    is_name(bare) && (rest == ">" || (rest == "/>" && bare == n)) && (bare == n || seen.is_empty())
}

/// The value of the attribute `key`, as written.
pub fn attr<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let (_, v) = attrs(tag).find(|(k, _)| *k == key)?;
    tag.get(v)
}

/// Gives the attribute `key` the value `v`.
pub fn set(tag: &mut String, key: &str, v: &str) {
    let v = esc(v);
    let found = attrs(tag).find(|(k, _)| *k == key).map(|(_, r)| r);
    match found {
        Some(r) => tag.replace_range(r, &v),
        None => {
            let end = tag.len() - 1 - usize::from(is_empty(tag));
            tag.insert_str(end, &format!(" {key}=\"{v}\""));
        }
    }
}

/// Whether a reference starts at the `&` of `s`.
fn is_reference(s: &str) -> bool {
    let Some((r, _)) = s.get(1..).and_then(|s| s.split_once(';')) else {
        return false;
    };
    let digits = |d: &str, hex: bool| {
        !d.is_empty()
            && d.bytes().all(|c| {
                if hex {
                    c.is_ascii_hexdigit()
                } else {
                    c.is_ascii_digit()
                }
            })
    };
    match r.strip_prefix('#') {
        Some(n) => n
            .strip_prefix('x')
            .map_or(digits(n, false), |h| digits(h, true)),
        None => ["amp", "lt", "gt", "quot", "apos"].contains(&r),
    }
}

/// Escapes the `<` and `&` a writer left as they are in the values.
pub fn escape_values(tag: &mut String) {
    let bad = |t: &str, i: usize, c: char| match c {
        '<' => i > 0,
        '&' => !t.get(i..).is_some_and(is_reference),
        _ => false,
    };
    if !tag.char_indices().any(|(i, c)| bad(tag, i, c)) {
        return;
    }
    let mut out = String::with_capacity(tag.len() + 16);
    for (i, c) in tag.char_indices() {
        match c {
            _ if !bad(tag, i, c) => out.push(c),
            '<' => out.push_str("&lt;"),
            _ => out.push_str("&amp;"),
        }
    }
    *tag = out;
}
