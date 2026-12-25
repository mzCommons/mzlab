//! Shared UTF-8 / UTF-16 BOM text decoder for CSV/TSV table inputs (Excel "Unicode Text").
//! Handles `FF FE` (UTF-16 LE), `FE FF` (UTF-16 BE), `EF BB BF` (UTF-8 BOM), plain UTF-8 and windows-1252.

use std::io::{self, ErrorKind};

/// Decodes raw table bytes to a UTF-8 `String` without the BOM.
/// The plain CSV of a spreadsheet on Windows (windows-1252) is read too. Rejects odd-length UTF-16, unpaired surrogates, damaged UTF-8 and bytes that are no text.
pub(crate) fn decode_text(bytes: &[u8]) -> Result<String, &'static str> {
    if let Some(body) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return decode_utf16(body, u16::from_le_bytes);
    }
    if let Some(body) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return decode_utf16(body, u16::from_be_bytes);
    }
    let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let text = mzlab_core::csv_safe::decoded(body);
    // a replaced character that the file does not hold itself: damaged UTF-8, or no text at all
    if text.contains(char::REPLACEMENT_CHARACTER) && std::str::from_utf8(body).is_err() {
        return Err("not a text file");
    }
    Ok(text.into_owned())
}

fn decode_utf16(body: &[u8], from: fn([u8; 2]) -> u16) -> Result<String, &'static str> {
    if !body.len().is_multiple_of(2) {
        return Err("truncated UTF-16 text");
    }
    let units: Vec<u16> = body
        .chunks_exact(2)
        .map(|c| {
            let pair = [
                c.first().copied().unwrap_or(0),
                c.get(1).copied().unwrap_or(0),
            ];
            from(pair)
        })
        .collect();
    String::from_utf16(&units).map_err(|_| "invalid UTF-16 text")
}

/// Reads a text table from disk, decoding UTF-16 LE/BE BOM and stripping UTF-8 BOM.
pub(crate) fn read_text(path: &str) -> io::Result<String> {
    let bytes = std::fs::read(path)?;
    decode_text(&bytes).map_err(|msg| io::Error::new(ErrorKind::InvalidData, msg))
}

#[cfg(test)]
mod tests {
    use super::decode_text;

    #[test]
    fn decodes_utf8_and_utf16_boms_identically() {
        let want = "file\tsample\tcafé\t🧪\n";
        assert_eq!(decode_text(want.as_bytes()).unwrap(), want);
        let mut u8_bom = vec![0xEF, 0xBB, 0xBF];
        u8_bom.extend_from_slice(want.as_bytes());
        assert_eq!(decode_text(&u8_bom).unwrap(), want);

        let mut le = vec![0xFF, 0xFE];
        le.extend(want.encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(decode_text(&le).unwrap(), want);

        let mut be = vec![0xFE, 0xFF];
        be.extend(want.encode_utf16().flat_map(u16::to_be_bytes));
        assert_eq!(decode_text(&be).unwrap(), want);
    }

    #[test]
    fn rejects_broken_utf16_and_invalid_utf8() {
        assert!(decode_text(&[0xFF, 0xFE, 0x41]).is_err());
        assert!(decode_text(&[0xFF, 0xFE, 0x00, 0xD8]).is_err());
        assert!(decode_text(&[0xFE, 0xFF, 0xD8, 0x00]).is_err());
        assert!(decode_text(&[0xFF, 0x00, 0x80]).is_err());
        assert!(decode_text(b"\xc2\xb5g/L \xb5").is_err());
    }

    #[test]
    fn reads_the_plain_csv_of_a_spreadsheet_on_windows() {
        assert_eq!(
            decode_text(b"file;unit\nCaf\xe9;\xb5g/L\n").unwrap(),
            "file;unit\nCafé;µg/L\n"
        );
    }
}
