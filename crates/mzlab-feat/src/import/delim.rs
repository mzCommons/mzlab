//! Delimited text (streaming over a string) and the tolerant reading of cells: the rules of `eachRow`, `num`, `txt` and `colMap` of the table readers.

use super::ImportError;
use std::cell::RefCell;

/// A JavaScript `trim`: the white space of the language plus the byte order mark.
pub fn jstrim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// A JavaScript `Number(s)` for the strings the tables hold: decimal (with exponent), `0x`/`0o`/`0b` and the empty string (0); `None` is NaN.
pub fn js_number(s: &str) -> Option<f64> {
    let t = jstrim(s);
    if t.is_empty() {
        return Some(0.0);
    }
    let radix = match t.get(..2) {
        Some("0x") | Some("0X") => 16,
        Some("0o") | Some("0O") => 8,
        Some("0b") | Some("0B") => 2,
        _ => 0,
    };
    if radix > 0 {
        return u64::from_str_radix(&t[2..], radix).ok().map(|v| v as f64);
    }
    let b = t.as_bytes();
    let ok = b
        .iter()
        .all(|c| c.is_ascii_digit() || matches!(c, b'+' | b'-' | b'.' | b'e' | b'E'));
    if t == "Infinity" || t == "+Infinity" || t == "-Infinity" {
        return t
            .starts_with('-')
            .then_some(f64::NEG_INFINITY)
            .or(Some(f64::INFINITY));
    }
    if !ok {
        return None;
    }
    t.parse::<f64>().ok()
}

/// `num`: a finite number from a cell, with «na», «nan», «null», «none», «-» and the empty cell as missing; a decimal comma is accepted.
pub fn num(v: &str) -> Option<f64> {
    let s = jstrim(v);
    if s.is_empty()
        || ["na", "nan", "null", "none", "-"]
            .iter()
            .any(|k| s.eq_ignore_ascii_case(k))
    {
        return None;
    }
    js_number(&s.replacen(',', ".", 1)).filter(|x| x.is_finite())
}

/// `txt`: the trimmed text of a cell.
pub fn txt(v: &str) -> &str {
    jstrim(v)
}

/// The cell of column `i` (empty when the column is missing or the row is short).
pub fn cell(r: &[String], i: Option<usize>) -> &str {
    i.and_then(|i| r.get(i)).map_or("", |s| s.as_str())
}

/// Position of each column name (lower case, first one wins) and the columns a reader asked for.
pub struct Cols(Vec<(String, usize)>, RefCell<Vec<usize>>);

impl Cols {
    pub fn new(hdr: &[String]) -> Cols {
        let mut v: Vec<(String, usize)> = Vec::new();
        for (i, h) in hdr.iter().enumerate() {
            let k = h.to_lowercase();
            if !v.iter().any(|(x, _)| *x == k) {
                v.push((k, i));
            }
        }
        Cols(v, RefCell::default())
    }
    /// The first of `names` (in order of preference, exact, case-insensitive) that the header has.
    pub fn pick(&self, names: &[&str]) -> Option<usize> {
        let i = names.iter().find_map(|n| {
            let k = n.to_lowercase();
            self.0.iter().find(|(x, _)| *x == k).map(|(_, i)| *i)
        });
        self.1.borrow_mut().extend(i);
        i
    }
    /// The named columns of the header `h` that nobody asked for with `pick` and that are not in `read`.
    pub fn unread(&self, h: &[String], read: &[usize]) -> Vec<String> {
        let asked = self.1.borrow();
        let left = |i: &usize| !h[*i].is_empty() && !asked.contains(i) && !read.contains(i);
        (0..h.len()).filter(left).map(|i| h[i].clone()).collect()
    }
}

/// `splitQuoted`: one line with quoted fields (a doubled quote is a quote). After a closing quote anything but the delimiter ends the row.
pub fn split_quoted(line: &str, d: u8) -> Vec<String> {
    let b = line.as_bytes();
    let n = b.len();
    let mut out = Vec::new();
    let mut i = 0;
    while i <= n {
        if b.get(i) == Some(&b'"') {
            let mut j = i + 1;
            let mut s = String::new();
            loop {
                match line[j..].find('"').map(|k| k + j) {
                    None => {
                        s.push_str(&line[j..]);
                        j = n;
                        break;
                    }
                    Some(k) if b.get(k + 1) == Some(&b'"') => {
                        s.push_str(&line[j..=k]);
                        j = k + 2;
                    }
                    Some(k) => {
                        s.push_str(&line[j..k]);
                        j = k + 1;
                        break;
                    }
                }
            }
            out.push(s);
            i = if b.get(j) == Some(&d) { j + 1 } else { n + 1 };
        } else {
            match line[i..].find(d as char) {
                None => {
                    out.push(line[i..].to_string());
                    break;
                }
                Some(k) => {
                    out.push(line[i..i + k].to_string());
                    i += k + 1;
                }
            }
        }
    }
    out
}

/// The line ends inside a quoted field, so the record goes on in the next one. A quote inside a bare field is text, as in `split_quoted`: MS-DIAL writes
/// names such as `3-O-(6"-malonylglucoside)` without quoting them, and counting quotes would join that row with the ones that follow.
fn open_quote(line: &str, d: u8) -> bool {
    let b = line.as_bytes();
    let mut i = 0;
    loop {
        if b.get(i) == Some(&b'"') {
            i += 1;
            loop {
                match line[i..].find('"') {
                    None => return true,
                    Some(k) if b.get(i + k + 1) == Some(&b'"') => i += k + 2,
                    Some(k) => {
                        i += k + 1;
                        break;
                    }
                }
            }
            if b.get(i) != Some(&d) {
                return false;
            }
            i += 1;
        } else {
            match line[i..].find(d as char) {
                None => return false,
                Some(k) => i += k + 1,
            }
        }
    }
}

/// A test of the cells of a candidate header row.
pub type HeaderTest<'a> = Option<&'a dyn Fn(&[String]) -> bool>;

fn feed_row<S>(
    state: &mut Option<S>,
    on_header: &mut Option<impl FnOnce(&[String]) -> Result<S, ImportError>>,
    on_row: &mut impl FnMut(&mut S, &[String], usize) -> Result<(), ImportError>,
    is_header: HeaderTest,
    cells: &[String],
    no: &mut usize,
) -> Result<(), ImportError> {
    match state.as_mut() {
        None => {
            if is_header.is_some_and(|f| !f(cells)) {
                return Ok(());
            }
            let h: Vec<String> = cells.iter().map(|c| jstrim(c).to_string()).collect();
            *state = Some((on_header.take().expect("one header"))(&h)?);
        }
        Some(s) => {
            *no += 1;
            on_row(s, cells, *no)?;
        }
    }
    Ok(())
}

/// `eachRow`: `on_header(names)` runs for the first row (or the first one `is_header` accepts) and gives the state of the reader (the columns it found);
/// `on_row(state, cells, row number)` runs for each following one. Quoted newlines are joined, empty lines after the header are skipped.
/// Returns the state, or `None` when the text has no header.
pub fn each_row<S>(
    text: &str,
    d: u8,
    is_header: HeaderTest,
    on_header: impl FnOnce(&[String]) -> Result<S, ImportError>,
    mut on_row: impl FnMut(&mut S, &[String], usize) -> Result<(), ImportError>,
) -> Result<Option<S>, ImportError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text.is_empty() {
        return Ok(None);
    }
    let (mut state, mut on_header): (Option<S>, Option<_>) = (None, Some(on_header));
    let (mut no, mut pend) = (0, String::new());
    for raw in text.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        let line: std::borrow::Cow<str> = if pend.is_empty() {
            raw.into()
        } else {
            format!("{}\n{}", std::mem::take(&mut pend), raw).into()
        };
        if line.contains('"') && open_quote(&line, d) {
            pend = line.into_owned();
            continue;
        }
        if line.is_empty() && state.is_some() {
            continue;
        }
        let cells: Vec<String> = if line.contains('"') {
            split_quoted(&line, d)
        } else {
            line.split(d as char).map(String::from).collect()
        };
        feed_row(
            &mut state,
            &mut on_header,
            &mut on_row,
            is_header,
            &cells,
            &mut no,
        )?;
    }
    if !pend.is_empty() {
        let cells = split_quoted(&pend, d);
        feed_row(
            &mut state,
            &mut on_header,
            &mut on_row,
            is_header,
            &cells,
            &mut no,
        )?;
    }
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_quoted_row_at_eof_is_flushed_not_dropped() {
        let mut rows: Vec<Vec<String>> = Vec::new();
        let header = each_row(
            "id,mz,rt,name\n1,200.5,1.2,\"alpha\"\n2,300.5,2.4,\"beta cut",
            b',',
            None,
            |h| Ok(h.to_vec()),
            |_, r, _| {
                rows.push(r.to_vec());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(header.unwrap(), ["id", "mz", "rt", "name"]);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1], ["2", "300.5", "2.4", "beta cut"]);
    }
}
