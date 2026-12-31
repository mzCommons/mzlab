//! The encodings an mzML comes in (UTF-16, a Latin one, or UTF-8 with stray Latin bytes) and its bytes as UTF-8: the reader `open/mzml_enc.rs` and the rewrite `mzml_rewrite`.

use std::io::Read;

/// How the bytes of the file are to be read.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Enc {
    Utf16Le,
    Utf16Be,
    /// ISO-8859-1 and windows-1252 (they differ only at 0x80..0x9F).
    Latin,
}

/// `Ok(None)`: UTF-8 or ASCII (nothing to do); `Err(label)`: an encoding this reader does not know.
pub(crate) fn sniff(head: &[u8]) -> std::result::Result<Option<Enc>, String> {
    match head {
        [0xFF, 0xFE, ..] => return Ok(Some(Enc::Utf16Le)),
        [0xFE, 0xFF, ..] => return Ok(Some(Enc::Utf16Be)),
        [b'<', 0, b'?', 0, ..] => return Ok(Some(Enc::Utf16Le)),
        [0, b'<', 0, b'?', ..] => return Ok(Some(Enc::Utf16Be)),
        _ => {}
    }
    let start = if head.starts_with(&[0xEF, 0xBB, 0xBF]) {
        3
    } else {
        0
    };
    let prolog = &head[start..head.len().min(start + 200)];
    let text = String::from_utf8_lossy(prolog).to_ascii_lowercase();
    if !text.trim_start().starts_with("<?xml") {
        return Ok(None);
    }
    let Some((a, z)) = label_span(&text) else {
        return Ok(None);
    };
    let label = text[a..z].to_string();
    match label.as_str() {
        "utf-8" | "utf8" | "us-ascii" | "ascii" => Ok(None),
        "iso-8859-1" | "iso_8859-1" | "latin1" | "latin-1" | "windows-1252" | "cp1252" => {
            Ok(Some(Enc::Latin))
        }
        "utf-16" | "utf-16le" | "utf-16be" => Ok(None), // a BOM-less, ASCII-looking file with this label is not UTF-16
        _ => Err(label),
    }
}

/// The bytes of `inner` as UTF-8, whatever `Enc` the file has. A BOM is dropped; a lone surrogate becomes U+FFFD; the prolog's label is left as it is (the reader ignores it).
pub(crate) struct Utf8Of<R: Read> {
    inner: R,
    enc: Enc,
    raw: Vec<u8>,
    out: Vec<u8>,
    pos: usize,
    pending_hi: Option<u16>,
    first: bool,
    done: bool,
}

impl<R: Read> Utf8Of<R> {
    pub(crate) fn new(inner: R, enc: Enc) -> Self {
        Utf8Of {
            inner,
            enc,
            raw: Vec::new(),
            out: Vec::new(),
            pos: 0,
            pending_hi: None,
            first: true,
            done: false,
        }
    }

    fn push(&mut self, c: u32) {
        let ch = char::from_u32(c).unwrap_or('\u{FFFD}');
        let mut b = [0u8; 4];
        self.out
            .extend_from_slice(ch.encode_utf8(&mut b).as_bytes());
    }

    fn fill(&mut self) -> std::io::Result<()> {
        let mut buf = vec![0u8; 1 << 16];
        let n = self.inner.read(&mut buf)?;
        if n == 0 {
            self.done = true;
            if self.pending_hi.take().is_some() || !self.raw.is_empty() {
                self.push(0xFFFD);
            }
            return Ok(());
        }
        self.raw.extend_from_slice(&buf[..n]);
        let raw = std::mem::take(&mut self.raw);
        let mut i = 0;
        match self.enc {
            Enc::Latin => {
                if self.first && raw.starts_with(&[0xEF, 0xBB, 0xBF]) {
                    i = 3;
                }
                for &b in &raw[i..] {
                    self.push(mzlab_core::mzml::windows_1252(b) as u32);
                }
                i = raw.len();
            }
            Enc::Utf16Le | Enc::Utf16Be => {
                if self.first
                    && raw.len() >= 2
                    && matches!((raw[0], raw[1]), (0xFF, 0xFE) | (0xFE, 0xFF))
                {
                    i = 2;
                }
                while i + 1 < raw.len() {
                    let u = if self.enc == Enc::Utf16Le {
                        u16::from_le_bytes([raw[i], raw[i + 1]])
                    } else {
                        u16::from_be_bytes([raw[i], raw[i + 1]])
                    };
                    i += 2;
                    let hi = self.pending_hi.take();
                    if let (Some(h), 0xDC00..=0xDFFF) = (hi, u) {
                        self.push(0x10000 + (((h as u32) - 0xD800) << 10) + (u as u32 - 0xDC00));
                        continue;
                    }
                    if hi.is_some() {
                        self.push(0xFFFD);
                    }
                    match u {
                        0xD800..=0xDBFF => self.pending_hi = Some(u),
                        0xDC00..=0xDFFF => self.push(0xFFFD),
                        _ => self.push(u as u32),
                    }
                }
            }
        }
        self.raw = raw[i..].to_vec();
        self.first = false;
        Ok(())
    }
}

/// The byte span of the quoted value of `encoding=` in a lowercased prolog.
fn label_span(lower: &str) -> Option<(usize, usize)> {
    let p = lower.find("encoding")? + 8;
    let open = p + lower[p..].find(['"', '\''])?;
    if lower[p..open].trim() != "=" {
        return None;
    }
    let close = open + 1 + lower[open + 1..].find(lower.as_bytes()[open] as char)?;
    Some((open + 1, close))
}

impl<R: Read> Read for Utf8Of<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        while self.pos >= self.out.len() && !self.done {
            self.out.clear();
            self.pos = 0;
            self.fill()?;
        }
        let n = buf.len().min(self.out.len() - self.pos);
        buf[..n].copy_from_slice(&self.out[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}
