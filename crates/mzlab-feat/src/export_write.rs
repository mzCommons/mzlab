//! Number and cell writers that append to the output buffer, so the text exports of the table make no `String` per cell. Each one writes the same
//! bytes as its `String` twin in `export` (`sig8`, `fix`, the CSV quoting); a property test compares them.

use std::fmt::{self, Write};

/// Rows written before the size of the whole output is estimated from them (`reserve_rest`).
pub const SAMPLE_ROWS: usize = 64;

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
    let parsed = write!(s, "{v:.7e}").ok().and_then(|()| {
        std::str::from_utf8(&s.buf[..s.len])
            .ok()?
            .parse::<f64>()
            .ok()
    });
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

/// Reserves the rest of the output once, from the `done` rows written since `from`: their mean length plus 12.5 %, so a table of rows alike
/// grows the buffer one time instead of doubling it.
pub fn reserve_rest(out: &mut String, from: usize, done: usize, total: usize) {
    if done == 0 || total <= done {
        return;
    }
    let rest = (out.len() - from) / done * (total - done) + 1;
    out.reserve_exact(rest + rest / 8);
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
