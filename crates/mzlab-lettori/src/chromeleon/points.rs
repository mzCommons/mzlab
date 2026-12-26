//! The points of a Chromeleon channel (docs/agenti/traces.md): sections of a tag of 8 bytes, a length (`u64`, with the tag and itself) and a body, each with
//! about a minute of the run.
use super::lzma2::unpack;

const HEAD: usize = 16;
/// Pairs of `f64` (minutes, value), packed.
const PAIRS: &[u8] = b"PtsDDCmp";
/// Whole numbers, each the step from the one before.
const STEPS: &[u8] = b"PtsLDiff";
/// The most bytes a section unpacks to: a real one takes some kB.
const UNPACKED: u64 = 1 << 26;

/// The points of a channel and whether every section of it could be read.
pub(super) fn read(b: &[u8]) -> (Vec<(f64, f64)>, bool) {
    let mut out = Vec::new();
    let mut whole = true;
    let mut at = 0;
    while let Some(head) = b.get(at..at + HEAD) {
        let (tag, size) = head.split_at(8);
        let size = u64::from_le_bytes(size.try_into().unwrap_or_default());
        let end = usize::try_from(size).ok().and_then(|n| at.checked_add(n));
        let end = end.filter(|e| *e >= at + HEAD);
        let cut = end.is_none_or(|e| e > b.len());
        let body = &b[at + HEAD..end.unwrap_or(b.len()).min(b.len())];
        let read = match tag {
            PAIRS => pairs(body, &mut out),
            STEPS => steps(body, &mut out),
            _ => Some(()), // the name of the channel and its injection
        };
        whole &= read.is_some() && !cut;
        match end {
            Some(e) => at = e,
            None => return (out, false),
        }
    }
    (out, whole && at == b.len())
}

/// A whole number at the start of `b`: bit 7 says that another byte follows, bit 6 of the first is the sign, the lowest bits come first.
fn number(b: &mut &[u8]) -> Option<(bool, i64)> {
    let mut next = || {
        let (&c, rest) = b.split_first()?;
        *b = rest;
        Some(c)
    };
    let mut c = next()?;
    let minus = c & 0x40 != 0;
    let mut v = u64::from(c & 0x3f);
    let mut shift = 6;
    while c & 0x80 != 0 {
        c = next()?;
        if shift > 62 {
            return None;
        }
        v |= u64::from(c & 0x7f) << shift;
        shift += 7;
    }
    let v = i64::try_from(v).ok()?;
    Some((minus, if minus { -v } else { v }))
}

fn pairs(mut b: &[u8], out: &mut Vec<(f64, f64)>) -> Option<()> {
    let b = &mut b;
    let (_version, _zero) = (number(b)?, number(b)?);
    let size = u64::try_from(number(b)?.1).ok().filter(|n| *n <= UNPACKED)?;
    let _packed = number(b)?;
    // the size of the window: the output is one
    let (_, stream) = b.split_first()?;
    let (raw, whole) = unpack(stream, size as usize);
    let f = |v: &[u8; 8]| f64::from_le_bytes(*v);
    let both = raw.as_chunks::<8>().0.as_chunks::<2>().0.iter();
    out.extend(both.map(|[t, y]| (f(t), f(y))));
    whole.then_some(())
}

fn steps(b: &[u8], out: &mut Vec<(f64, f64)>) -> Option<()> {
    let first = f64::from_le_bytes(b.get(..8)?.try_into().ok()?);
    let b = &mut &b[8..];
    let _version = number(b)?;
    let (_, rate) = number(b)?;
    let (up, down) = (number(b)?.1, number(b)?.1);
    if rate <= 0 || down == 0 {
        return None;
    }
    // as the maker's program does: the whole number times the ratio
    let scale = up as f64 / down as f64;
    let mut v = number(b)?.1;
    let mut k = 0u32;
    loop {
        out.push((first + f64::from(k) / rate as f64, v as f64 * scale));
        // a zero with a minus ends the section
        match number(b)? {
            (true, 0) => return Some(()),
            (_, step) => v = v.checked_add(step)?,
        }
        k += 1;
    }
}

#[cfg(test)]
#[path = "points_tests.rs"]
mod tests;
