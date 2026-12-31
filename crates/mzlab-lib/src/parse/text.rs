//! Text of one line of a library file: UTF-8, or else Windows-1252. Old exports (GNPS, MoNA) write «²» and «é» as single bytes; read as UTF-8 they would
//! lose the character, and a name such as «tetracyclo[7.6.1.0²,⁷…]» would reach the table with question marks.

use std::borrow::Cow;

/// The characters of Windows-1252 at 0x80..=0x9F; the five bytes it leaves undefined give U+FFFD.
const C1: [char; 32] = [
    '€', '\u{fffd}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{fffd}', 'Ž',
    '\u{fffd}', '\u{fffd}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{fffd}',
    'ž', 'Ÿ',
];

/// `bytes` as text: valid UTF-8 as it is, anything else byte by byte as Windows-1252 (Latin-1 plus the printable C1 range).
pub(super) fn decode_line(bytes: &[u8]) -> Cow<'_, str> {
    match std::str::from_utf8(bytes) {
        Ok(s) => Cow::Borrowed(s),
        Err(_) => Cow::Owned(
            bytes
                .iter()
                .map(|&b| match b {
                    0x80..=0x9f => C1.get(usize::from(b - 0x80)).copied().unwrap_or('\u{fffd}'),
                    _ => char::from(b),
                })
                .collect(),
        ),
    }
}

/// A UTF-16 file (byte order mark first, as Windows programs save "Unicode" text) arriving in chunks, given on as UTF-8. Any other file passes as it is.
#[derive(Default)]
pub(super) struct Wide {
    big: Option<Option<bool>>,
    held: Vec<u8>,
}

impl Wide {
    pub(super) fn feed<'a>(&mut self, data: &'a [u8]) -> Cow<'a, [u8]> {
        if self.big == Some(None) {
            return Cow::Borrowed(data);
        }
        let mut all = std::mem::take(&mut self.held);
        all.extend_from_slice(data);
        let mut from = 0;
        let big = match self.big.flatten() {
            Some(big) => big,
            None => match all.as_slice() {
                [0xFF, 0xFE, ..] => {
                    from = 2;
                    false
                }
                [0xFE, 0xFF, ..] => {
                    from = 2;
                    true
                }
                [] | [0xFF | 0xFE] => {
                    self.held = all;
                    return Cow::Borrowed(&[]);
                }
                _ => {
                    self.big = Some(None);
                    return Cow::Owned(all);
                }
            },
        };
        self.big = Some(Some(big));
        let body = all.get(from..).unwrap_or_default();
        let mut units: Vec<u16> = body
            .chunks_exact(2)
            .map(|c| {
                let pair = <[u8; 2]>::try_from(c).unwrap_or_default();
                if big {
                    u16::from_be_bytes(pair)
                } else {
                    u16::from_le_bytes(pair)
                }
            })
            .collect();
        // half a unit, or half a surrogate pair, waits for the next chunk
        let mut rest = body.len() % 2;
        if units.last().is_some_and(|u| (0xD800..0xDC00).contains(u)) {
            units.pop();
            rest += 2;
        }
        self.held = body.get(body.len() - rest..).unwrap_or_default().to_vec();
        let text: String = char::decode_utf16(units)
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect();
        Cow::Owned(text.into_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::{decode_line, Wide};

    #[test]
    fn utf16_in_any_chunks_is_the_same_text() {
        let text = "BEGIN IONS\n\u{1F600} ²\n";
        for big in [false, true] {
            let mut bytes = Vec::new();
            for u in std::iter::once(0xFEFF).chain(text.encode_utf16()) {
                bytes.extend(if big {
                    u.to_be_bytes()
                } else {
                    u.to_le_bytes()
                });
            }
            for size in 1..=7 {
                let mut wide = Wide::default();
                let out: Vec<u8> = bytes
                    .chunks(size)
                    .flat_map(|c| wide.feed(c).into_owned())
                    .collect();
                assert_eq!(out, text.as_bytes(), "{big} {size}");
            }
        }
        let mut plain = Wide::default();
        assert_eq!(&*plain.feed(b"N"), b"N");
        assert_eq!(&*plain.feed(b"ame"), b"ame");
    }

    #[test]
    fn utf8_is_kept_and_single_bytes_are_windows_1252() {
        assert_eq!(decode_line("NAME=0²,⁷".as_bytes()), "NAME=0²,⁷");
        assert_eq!(
            decode_line(b"NAME=0\xb2,caf\xe9 \x96 x"),
            "NAME=0²,café – x"
        );
    }
}
