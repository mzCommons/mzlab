//! Number and cell writers that append to the output buffer, so the text exports of the table make no `String` per cell. Each one writes the same
//! bytes as its `String` twin in `export` (`sig8`, `fix`, the CSV quoting); a property test compares them.

use std::fmt::{self, Write};

/// A fixed buffer on the stack: the intermediate text of `sig8` (at most 15 bytes) never touches the heap.
struct Stack {
    buf: [u8; 40],
    len: usize,
}

impl Write for Stack {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let b = s.as_bytes();
        let end = self.len + b.len();
        if end > self.buf.len() {
            return Err(fmt::Error);
        }
        self.buf[self.len..end].copy_from_slice(b);
        self.len = end;
        Ok(())
    }
}

/// Formats `{v:.7e}` bytes straight into `out` as plain decimal for `-15 <= exp <= 20`, avoiding `parse::<f64>()` and a second float formatter.
fn format_sci8(b: &[u8], out: &mut String) -> bool {
    let (neg, rest) = match b.strip_prefix(b"-") {
        Some(r) => (true, r),
        None => (false, b),
    };
    let Some(ep) = rest.iter().position(|&c| c == b'e') else {
        return false;
    };
    let exp = std::str::from_utf8(&rest[ep + 1..])
        .ok()
        .and_then(|t| t.parse::<i32>().ok());
    let Some(e) = exp.filter(|&e| (-15..=20).contains(&e)) else {
        return false;
    };
    let mant = &rest[..ep];
    if mant.len() != 9 || mant[1] != b'.' {
        return false;
    }
    let mut digits = [0u8; 8];
    digits[0] = mant[0];
    digits[1..].copy_from_slice(&mant[2..9]);
    let mut sig_len = 8usize;
    while sig_len > 1 && digits[sig_len - 1] == b'0' {
        sig_len -= 1;
    }
    let sig = &digits[..sig_len];
    if neg {
        out.push('-');
    }
    let mut buf = [b'0'; 32];
    let n = if e >= 0 {
        let int_digits = e as usize + 1;
        if int_digits >= sig_len {
            buf[..sig_len].copy_from_slice(sig);
            int_digits
        } else {
            buf[..int_digits].copy_from_slice(&sig[..int_digits]);
            buf[int_digits] = b'.';
            let frac = sig_len - int_digits;
            buf[int_digits + 1..int_digits + 1 + frac].copy_from_slice(&sig[int_digits..]);
            int_digits + 1 + frac
        }
    } else {
        let z = (-e - 1) as usize;
        buf[0] = b'0';
        buf[1] = b'.';
        buf[2 + z..2 + z + sig_len].copy_from_slice(sig);
        2 + z + sig_len
    };
    out.push_str(std::str::from_utf8(&buf[..n]).unwrap_or("0"));
    true
}

/// Appends `v` with 8 significant digits (the way the page writes `toPrecision(8)`); 0, NaN and infinities give `0`.
pub fn write_sig8(out: &mut String, v: f64) {
    if v == 0.0 || !v.is_finite() {
        out.push('0');
        return;
    }
    let mut s = Stack {
        buf: [0; 40],
        len: 0,
    };
    if write!(s, "{v:.7e}").is_err() {
        out.push('0');
        return;
    }
    let b = &s.buf[..s.len];
    if format_sci8(b, out) {
        return;
    }
    let parsed = std::str::from_utf8(b)
        .ok()
        .and_then(|t| t.parse::<f64>().ok());
    match parsed {
        Some(x) => {
            let _ = write!(out, "{x}");
        }
        None => out.push('0'),
    }
}

/// Appends `v` rounded to `d` decimals, without trailing zeros (the way the page writes `+x.toFixed(d)`).
pub fn write_fix(out: &mut String, v: f64, d: usize) {
    let start = out.len();
    let _ = write!(out, "{v:.d$}");
    if out.as_bytes()[start..].contains(&b'.') {
        let bytes = &out.as_bytes()[start..];
        let mut keep = bytes.len();
        while keep > 0 && bytes[keep - 1] == b'0' {
            keep -= 1;
        }
        if keep > 0 && bytes[keep - 1] == b'.' {
            keep -= 1;
        }
        out.truncate(start + keep);
    }
}

/// Appends `s`, between quotes (doubled inside) when it holds the separator, a quote or a line break.
pub fn write_quoted(out: &mut String, s: &str, sep: char) {
    if s.contains([sep, '"', '\r', '\n']) {
        out.push('"');
        for ch in s.chars() {
            if ch == '"' {
                out.push('"');
            }
            out.push(ch);
        }
        out.push('"');
    } else {
        out.push_str(s);
    }
}

/// Pieces of this size go to the sink of an export, so no whole file is held in memory.
pub const CHUNK: usize = 64 * 1024;

/// A reusable piece buffer sized to avoid repeated doubling before the first `flush`.
pub(crate) fn chunk_buf() -> String {
    String::with_capacity(CHUNK + 1024)
}

/// Hands `out` to `emit` and empties it once it holds a piece; the writers call it after every row.
pub fn flush(out: &mut String, emit: &mut dyn FnMut(&str)) {
    if out.len() >= CHUNK {
        emit(out);
        out.clear();
    }
}

/// The text a `_to` writer emits, as one `String` (what the tests and the native steps keep using).
pub fn collect(f: impl FnOnce(&mut dyn FnMut(&str))) -> String {
    let mut s = String::new();
    f(&mut |p| s.push_str(p));
    // growth by doubling leaves up to half of the buffer unused; the whole text is kept as it is
    s.shrink_to_fit();
    s
}

/// The name of each file in the header of a table: without its extension, or with it where another file has the same stem (`S1.raw` beside `S1.mzML`).
pub(crate) fn columns(samples: &[crate::samples::Sample]) -> impl Iterator<Item = &str> {
    use crate::export::stem;
    samples.iter().map(move |s| {
        let name = stem(&s.file);
        // no map of the names: one more in the table module costs more than this scan
        let twin = samples
            .iter()
            .any(|o| o.file != s.file && stem(&o.file) == name);
        if twin {
            &s.file
        } else {
            name
        }
    })
}
