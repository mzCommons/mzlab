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
    if write_sci_as_plain(out, b) {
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

/// Rewrites `{v:.7e}` ASCII bytes directly into Rust's `Display for f64` form (no `parse::<f64>()`).
/// Returns `false` outside `-12..=20` so extreme exponents fall back to `parse::<f64>()`.
fn write_sci_as_plain(out: &mut String, b: &[u8]) -> bool {
    let (neg, rest) = match b.first() {
        Some(b'-') => (true, &b[1..]),
        _ => (false, b),
    };
    let Some(epos) = rest.iter().position(|&c| c == b'e') else {
        return false;
    };
    let mant = &rest[..epos];
    let exp_bytes = &rest[epos + 1..];
    if mant.len() != 9 || mant[1] != b'.' || exp_bytes.is_empty() {
        return false;
    }
    let (exp_neg, exp_digits) = match exp_bytes[0] {
        b'-' => (true, &exp_bytes[1..]),
        b'+' => (false, &exp_bytes[1..]),
        _ => (false, exp_bytes),
    };
    let mut exp: i32 = 0;
    for &d in exp_digits {
        if !d.is_ascii_digit() {
            return false;
        }
        exp = exp * 10 + i32::from(d - b'0');
    }
    if exp_neg {
        exp = -exp;
    }
    if !(-12..=20).contains(&exp) {
        return false;
    }
    let mut digits = [0u8; 8];
    digits[0] = mant[0];
    digits[1..].copy_from_slice(&mant[2..9]);
    let mut n = 8;
    while n > 1 && digits[n - 1] == b'0' {
        n -= 1;
    }
    if n == 1 && digits[0] == b'0' {
        out.push('0');
        return true;
    }
    if neg {
        out.push('-');
    }
    if exp >= 0 {
        let int_digits = (exp + 1) as usize;
        if int_digits >= n {
            out.push_str(std::str::from_utf8(&digits[..n]).unwrap_or(""));
            for _ in 0..(int_digits - n) {
                out.push('0');
            }
        } else {
            out.push_str(std::str::from_utf8(&digits[..int_digits]).unwrap_or(""));
            out.push('.');
            out.push_str(std::str::from_utf8(&digits[int_digits..n]).unwrap_or(""));
        }
    } else {
        out.push_str("0.");
        for _ in 0..((-exp - 1) as usize) {
            out.push('0');
        }
        out.push_str(std::str::from_utf8(&digits[..n]).unwrap_or(""));
    }
    true
}

/// Appends `v` rounded to `d` decimals, without trailing zeros (the way the page writes `+x.toFixed(d)`).
pub fn write_fix(out: &mut String, v: f64, d: usize) {
    let start = out.len();
    let _ = write!(out, "{v:.d$}");
    if out[start..].contains('.') {
        let keep = out[start..]
            .trim_end_matches('0')
            .trim_end_matches('.')
            .len();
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

#[cfg(test)]
mod tests {
    use super::*;

    fn old_sig8(v: f64) -> String {
        if v == 0.0 || !v.is_finite() {
            return "0".into();
        }
        format!("{v:.7e}")
            .parse::<f64>()
            .map_or_else(|_| "0".into(), |x| format!("{x}"))
    }

    #[test]
    fn sig8_fast_path_matches_parse_display() {
        let mut vals = vec![
            0.0,
            -0.0,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            1.0,
            -1.0,
            9.9999999,
            9.99999995,
            9.99999999,
            0.0000001,
            12345678.0,
            12345678.9,
            -0.000123456789,
            f64::MIN_POSITIVE,
            1e-310,
        ];
        for e in -15..=25 {
            let p = 10f64.powi(e);
            for m in [1.0, 1.2345678, 1.2000004, 3.45678901, 9.99999996, -7.5] {
                vals.push(m * p);
            }
        }
        let mut out = String::new();
        for v in vals {
            out.clear();
            write_sig8(&mut out, v);
            assert_eq!(out, old_sig8(v), "v={v:e}");
        }
    }
}
