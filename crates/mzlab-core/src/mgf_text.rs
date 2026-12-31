//! The text of an MGF, for every reader of one: what a line is, what its numbers are and what a block says of its spectrum.
//! The run reader (`mzlab-lettori`, `peaktext`) keeps the places in the file and takes the lines from here; `read` gives whole blocks to the
//! readers of feature tables and of the review, whose files are in memory. Docs: `docs/agenti/peak-text.md`.

use crate::csv_safe::decoded;

/// The text of a line: UTF-8, else one character per byte.
pub fn decode(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(t) => t.to_string(),
        Err(_) => b.iter().map(|&c| char::from(c)).collect(),
    }
}

/// A finite number; `500,12` is one too, as some programs write it in the language of the computer.
pub fn number(w: &str) -> Option<f64> {
    let v = match w.parse::<f64>() {
        Ok(v) => v,
        Err(_) if !w.contains('.') => w.replacen(',', ".", 1).parse().ok()?,
        Err(_) => return None,
    };
    v.is_finite().then_some(v)
}

/// The words of a line: parted by spaces, tabs or semicolons, else by commas.
pub fn words(line: &str) -> Vec<&str> {
    let part = |c: char| c.is_whitespace() || c == ';';
    let found: Vec<&str> = line
        .split(part)
        .map(|w| w.trim_end_matches(','))
        .filter(|w| !w.is_empty())
        .collect();
    match found[..] {
        [one] => one.split(',').filter(|w| !w.is_empty()).collect(),
        _ => found,
    }
}

/// All the numbers of a line; `None` when a word of it is not a number.
pub fn numbers(line: &[u8]) -> Option<Vec<f64>> {
    let t = std::str::from_utf8(line).ok()?;
    let all: Option<Vec<f64>> = words(t).into_iter().map(number).collect();
    all.filter(|v| !v.is_empty())
}

/// The m/z and the intensity at the start of a line; what follows (the charge of a fragment, a note) is not read.
pub fn peak(line: &[u8]) -> Option<(f64, f64)> {
    let t = std::str::from_utf8(line).ok()?;
    let mut w = words(t).into_iter().map(number);
    let (x, y) = (w.next()??, w.next()??);
    (x > 0.0).then_some((x, y))
}

/// `2.0` as `2` (ProteinLynx writes it so); any other word as it is.
fn whole(w: &str) -> &str {
    match w.split_once('.') {
        Some((n, zeros)) if zeros.bytes().all(|b| b == b'0') => n,
        _ => w,
    }
}

/// `2+`, `+2`, `2` or `1-`: the charge without its sign (`None` for 0 or for more than one, `2+ and 3+`) and the sign, 0 when it is not written.
pub fn charge(t: &str) -> (Option<i32>, i8) {
    let sign = match (t.contains('+'), t.contains('-')) {
        (true, false) => 1,
        (false, true) => -1,
        _ => 0,
    };
    let mut all = t
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .filter(|w| !w.is_empty());
    let one = all.next().filter(|_| all.next().is_none());
    let n = one.and_then(|w| whole(w).parse().ok()).filter(|n| *n > 0);
    (n, sign)
}

/// The first number of a value, also with a decimal comma.
fn first(value: &str) -> Option<f64> {
    let positive = |w: &str| number(w).filter(|v| *v > 0.0);
    match value.split_whitespace().next() {
        Some(w) => positive(w).or_else(|| words(w).first().and_then(|w| positive(w))),
        None => None,
    }
}

/// The start of a time or of a range, `6e-1-1.2` or `60,5-61`; a list is parted by commas.
fn start(value: &str) -> Option<f64> {
    let range = value
        .match_indices('-')
        .map(|(at, _)| value.split_at(at).0)
        .find(|prefix| !prefix.is_empty() && !prefix.ends_with(['e', 'E']));
    let one = range.unwrap_or(value).trim();
    number(one).or_else(|| number(one.split(',').next()?.trim()))
}

/// NaN and infinity start with letters but still belong to the peak list.
pub fn nonfinite_mass(line: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(line.trim_ascii_start()) else {
        return false;
    };
    let Some((first, rest)) =
        text.split_once(|c: char| c.is_whitespace() || matches!(c, ',' | ';'))
    else {
        return false;
    };
    !rest.trim_start().starts_with('=') && first.parse::<f64>().is_ok_and(|v| !v.is_finite())
}

/// A line that belongs to a peak list, whether or not its numbers can be read.
pub fn point_line(line: &[u8]) -> bool {
    !line.first().is_some_and(u8::is_ascii_alphabetic) || nonfinite_mass(line)
}

/// What a line of an MGF is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Line<'a> {
    Begin,
    End,
    /// It holds zero bytes, what an interrupted copy leaves: nothing on it can be trusted.
    Zeros,
    /// Empty, or a comment.
    Nothing,
    Point(&'a [u8]),
    Field(&'a [u8]),
}

/// The line, and whether it holds zero bytes: a marker is trusted also after them.
pub fn line_of(line: &[u8]) -> (Line<'_>, bool) {
    let zeros = line.contains(&0);
    let line = line.trim_ascii();
    let from = line.iter().position(|&b| b != 0).unwrap_or(line.len());
    let line = line.get(from..).unwrap_or_default().trim_ascii();
    let what = if line.eq_ignore_ascii_case(b"BEGIN IONS") {
        Line::Begin
    } else if line.eq_ignore_ascii_case(b"END IONS") {
        Line::End
    } else if zeros {
        Line::Zeros
    } else if matches!(line.first(), None | Some(b'#' | b';' | b'!' | b'/')) {
        Line::Nothing
    } else if point_line(line) {
        Line::Point(line)
    } else {
        Line::Field(line)
    };
    (what, zeros)
}

/// The name and the value of a line `NAME=value`.
pub fn field_of(line: &[u8]) -> (String, String) {
    let t = decode(line);
    let (name, value) = t.split_once('=').unwrap_or((&t, ""));
    (name.trim().to_string(), value.trim().to_string())
}

/// What the lines `NAME=value` of a block say of its spectrum. Each program names things its own way: the key of the Mascot guide wins, the others
/// fill what it left out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Header {
    /// `MSLEVEL`, `None` when it is not written or cannot be read.
    pub level: Option<u8>,
    /// Without its sign.
    pub charge: Option<i32>,
    pepmass: Option<f64>,
    pepmass_height: Option<f64>,
    /// `PRECURSOR_MZ`: cleaned libraries write it instead of `PEPMASS`.
    precursor: Option<f64>,
    precursor_height: Option<f64>,
    seconds: Option<f64>,
    /// `RTINMINUTES`, as MS-DIAL writes it.
    minutes: Option<f64>,
    /// The signs of the ion mode, of the charge and of the adduct.
    mode: i8,
    charge_sign: i8,
    adduct_sign: i8,
}

impl Header {
    pub fn precursor(&self) -> Option<f64> {
        self.pepmass.or(self.precursor)
    }

    /// The intensity of the precursor.
    pub fn height(&self) -> Option<f64> {
        self.pepmass_height.or(self.precursor_height)
    }

    /// The retention time in minutes. `RETENTION_TIME` states no unit and is not used.
    pub fn time(&self) -> Option<f64> {
        self.seconds.map(|s| s / 60.0).or(self.minutes)
    }

    /// 1, -1, or 0 when the block does not say.
    pub fn polarity(&self) -> i8 {
        [self.mode, self.charge_sign, self.adduct_sign]
            .into_iter()
            .find(|s| *s != 0)
            .unwrap_or(0)
    }

    /// Reads one field. `false` when its value is still to be kept as text: a name not known here, or more than what was read.
    pub fn take(&mut self, name: &str, value: &str) -> bool {
        match name.to_ascii_uppercase().as_str() {
            // more than one: a mixed isolation, the first is the chosen ion
            "PEPMASS" if self.pepmass.is_some() => return false,
            "PEPMASS" => {
                let w: Vec<&str> = value.split_whitespace().collect();
                let w = if w.len() > 1 || number(value).is_some() {
                    w
                } else {
                    words(value)
                };
                let n = |k: usize| w.get(k).and_then(|v| first(v));
                self.pepmass = n(0);
                self.pepmass_height = n(1);
                self.charge = self.charge.or_else(|| charge(w.get(2)?).0);
            }
            "PRECURSOR_MZ" | "PRECURSORMZ" => self.precursor = first(value),
            "PRECURSOR_INTENSITY" => self.precursor_height = first(value),
            "CHARGE" => {
                let (z, sign) = charge(value);
                self.charge = z;
                if self.charge_sign == 0 {
                    self.charge_sign = sign;
                }
                return z.is_some();
            }
            "RTINSECONDS" => self.seconds = start(value),
            "RTINMINUTES" => self.minutes = start(value),
            "MSLEVEL" | "MS_LEVEL" => {
                let v = value.to_ascii_uppercase();
                let level = match v.as_str() {
                    "MSMS" | "MS/MS" => Ok(2),
                    v => whole(v.strip_prefix("MS").unwrap_or(v)).parse(),
                };
                match level {
                    Ok(n @ 1..=20) => self.level = Some(n),
                    _ => return false,
                }
            }
            "IONMODE" | "ION_MODE" | "POLARITY" => {
                let low = value.to_ascii_lowercase();
                let of = |t: &str| i8::from(low.starts_with(t));
                self.mode = of("pos") + of("+") + i8::from(low == "1") - of("neg") - of("-");
            }
            "ADDUCT" | "ION" | "PRECURSORTYPE" | "PRECURSOR_TYPE" => {
                // `[M+H]+`, `[M]+.`, `[M-2H]2-`: the sign after the bracket
                let tail = value.rsplit_once(']').map_or("", |(_, t)| t);
                self.adduct_sign = i8::from(tail.contains('+')) - i8::from(tail.contains('-'));
                return false;
            }
            _ => return false,
        }
        true
    }
}

/// One spectrum of an MGF, its peaks in the order of the file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Block {
    pub header: Header,
    /// Every field, the name in capitals.
    fields: Vec<(String, String)>,
    pub mz: Vec<f64>,
    pub it: Vec<f64>,
    /// Some of it was not read: the block has no end, or a line among the peaks is not one.
    pub partial: bool,
}

impl Block {
    /// The value of a field, the last one when it is written twice; `None` when it is empty.
    pub fn get(&self, name: &str) -> Option<&str> {
        let one = self.fields.iter().rfind(|(n, _)| n == name)?;
        Some(one.1.as_str()).filter(|v| !v.is_empty())
    }

    /// The MS level, 2 when the block does not say.
    pub fn level(&self) -> u8 {
        self.header.level.unwrap_or(2)
    }

    fn line(&mut self, line: &[u8]) {
        match peak(line) {
            Some((x, y)) => {
                self.mz.push(x);
                self.it.push(y);
            }
            None => self.partial = true,
        }
    }
}

/// Gives `each` the blocks of an MGF held in memory (UTF-8, or UTF-16 with a byte order mark), by the rules of the run reader: a block with no end is
/// kept without its last line when that was cut, zero bytes cost only the block they are in. Returns how many blocks were not read whole, at least 1
/// when a part of the file belongs to no block.
pub fn read(data: &[u8], mut each: impl FnMut(Block)) -> usize {
    let wide;
    let data = match data {
        [0xFF, 0xFE, ..] | [0xFE, 0xFF, ..] => {
            wide = decoded(data);
            wide.as_bytes()
        }
        _ => data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(data),
    };
    let (mut open, mut partial, mut lost) = (None::<Block>, 0usize, false);
    let (mut skip, mut seen) = (false, false);
    let mut close = |open: &mut Option<Block>, cut: bool| {
        if let Some(mut b) = open.take() {
            b.partial |= cut;
            partial += usize::from(b.partial);
            each(b);
        }
    };
    let mut lines = data.split(|b| matches!(b, b'\n' | b'\r')).peekable();
    while let Some(line) = lines.next() {
        let last = lines.peek().is_none();
        let (what, zeros) = line_of(line);
        lost |= zeros;
        match what {
            Line::Begin => {
                close(&mut open, true);
                (open, skip, seen) = (Some(Block::default()), false, true);
            }
            Line::End => close(&mut open, false),
            Line::Zeros => {
                // what comes after may be of another block: this one ends here
                skip |= open.is_some();
                close(&mut open, true);
            }
            _ if skip => {}
            Line::Nothing => {}
            // no `END IONS` and no line end: the last number may be cut short
            _ if last && open.is_some() => close(&mut open, true),
            Line::Point(l) => match open.as_mut() {
                Some(b) => b.line(l),
                // before the first block: the masses of the MS1; after one: a block that lost its first line
                None => lost |= seen && peak(l).is_some(),
            },
            Line::Field(l) => {
                if let Some(b) = open.as_mut() {
                    let (name, value) = field_of(l);
                    b.header.take(&name, &value);
                    b.fields.push((name.to_uppercase(), value));
                }
            }
        }
    }
    close(&mut open, true);
    partial.max(usize::from(lost))
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
#[path = "mgf_text_tests.rs"]
mod tests;
