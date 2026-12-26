//! Read the measurement history of a Jet 4 QMP file. Only the 29-column
//! history schema is supported. Ignore pages belonging to other tables.
use std::collections::HashSet;

const PAGE: usize = 4096;

fn u16_at(data: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn word(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn history(page: &[u8]) -> bool {
    if page[0] != 2 || u16_at(page, 45) != Some(29) {
        return false;
    }
    // Column names in a Jet 4 table definition are length-prefixed UTF-16LE.
    // Skip the table header, real index descriptors and column descriptors.
    let Some(indexes) = word(page, 51).filter(|&n| n <= 256) else {
        return false;
    };
    let indexes = indexes as usize;
    let mut pos = 63 + 12 * indexes + 25 * 29;
    for index in 0..29 {
        let Some(len) = u16_at(page, pos) else {
            return false;
        };
        pos += 2;
        let Some(name) = page.get(pos..pos + len) else {
            return false;
        };
        pos += len;
        let expected = match index {
            0 => "MeasureDataHistoryID",
            1 => "DeviceComponentDataID",
            26 => "MeasureDataHistoryZDataBlob",
            27 => "MeasureDataHistoryYDataBlob",
            28 => "MeasureDataHistoryXDataBlob",
            _ => continue,
        };
        if !name
            .iter()
            .copied()
            .eq(expected.encode_utf16().flat_map(u16::to_le_bytes))
        {
            return false;
        }
    }
    true
}

fn row(page: &[u8], i: usize) -> Option<&[u8]> {
    let count = u16_at(page, 12)?;
    if i >= count || count > (PAGE - 14) / 2 {
        return None;
    }
    let offset = 14 + i * 2;
    let start = u16_at(page, offset)?;
    let end = if i == 0 {
        PAGE
    } else {
        u16_at(page, offset - 2)? & 0x1fff
    };
    if start < 14 + count * 2 {
        return None;
    }
    page.get(start..end)
}

/// The last four bytes are the null bitmap, preceded by the variable
/// column count and the offsets in reverse order, including the end.
fn field(record: &[u8], index: usize) -> Option<&[u8]> {
    let count = record.len().checked_sub(6)?;
    if u16_at(record, 0)? != 29 || u16_at(record, count)? != 10 || index >= 10 {
        return None;
    }
    let table = count.checked_sub(22)?;
    let off = count - (index + 1) * 2;
    let start = u16_at(record, off)?;
    let end = u16_at(record, off - 2)?;
    if start < 80 || end > table {
        return None;
    }
    record.get(start..end)
}

fn blob(file: &[u8], value: &[u8], size: usize) -> Option<Vec<u8>> {
    let header = word(value, 0)?;
    if (header & 0x3fff_ffff) as usize != size || size > file.len() {
        return None;
    }
    if header >> 30 == 2 {
        return (value.len() == 12 + size).then(|| value[12..].to_vec());
    }
    if header >> 30 > 1 || value.len() != 12 {
        return None;
    }
    let mut id = word(value, 4)?;
    let mut seen = HashSet::new();
    let mut bytes = Vec::new();
    while id != 0 {
        let at = ((id >> 8) as usize).checked_mul(PAGE)?;
        let page = file.get(at..)?.get(..PAGE)?;
        if page[0] != 1 || &page[4..8] != b"LVAL" || !seen.insert(id) {
            return None;
        }
        let chunk = row(page, (id & 255) as usize)?;
        let data = if header >> 30 == 1 {
            id = 0;
            chunk
        } else {
            id = word(chunk, 0)?;
            &chunk[4..]
        };
        if data.is_empty() || data.len() > size - bytes.len() {
            return None;
        }
        bytes.extend_from_slice(data);
    }
    (bytes.len() == size).then_some(bytes)
}

pub(super) struct Block {
    pub component: u32,
    pub mass: Option<f64>,
    pub unit: usize,
    pub points: Vec<(i64, f64)>,
}

fn block(file: &[u8], record: &[u8]) -> Option<Block> {
    let n = word(record, 56)? as usize;
    if n == 0 || word(record, 68)? as usize != n {
        return None;
    }
    let mass = match word(record, 44)? {
        0 => None,
        1 => Some(f64::from_le_bytes(
            blob(file, field(record, 7)?, 8)?.try_into().ok()?,
        )),
        _ => return None,
    };
    if mass.is_some_and(|m| !m.is_finite() || m < 0.0)
        || u16_at(record, 66)? != 11
        || u16_at(record, 78)? != 3
    {
        return None;
    }
    let bytes = n.checked_mul(8)?;
    let time = blob(file, field(record, 9)?, bytes)?;
    let signal = blob(file, field(record, 8)?, bytes)?;
    let mut points = Vec::with_capacity(n);
    for (x, y) in time.chunks_exact(8).zip(signal.chunks_exact(8)) {
        let ticks = i64::from_le_bytes(x.try_into().ok()?);
        let value = f64::from_le_bytes(y.try_into().ok()?);
        if !value.is_finite() || ticks < 0 {
            return None;
        }
        points.push((ticks, value));
    }
    Some(Block {
        component: word(record, 6)?,
        unit: u16_at(record, 62)?,
        mass,
        points,
    })
}

pub(super) fn read(file: &[u8], limit: usize) -> Option<(Vec<Block>, usize)> {
    if file.get(..20)? != b"\x00\x01\x00\x00Standard Jet DB\x00" || word(file, 20)? != 1 {
        return None;
    }
    let table = file.chunks_exact(PAGE).position(history)?;
    let declared = word(&file[table * PAGE..], 16)? as usize;
    let mut blocks = Vec::new();
    let mut left = limit;
    let mut lost = 0;
    for page in file.chunks_exact(PAGE) {
        if page[0] != 1 || word(page, 4)? as usize != table {
            continue;
        }
        let count = u16_at(page, 12)?;
        if count > (PAGE - 14) / 2 {
            lost += 1;
            continue;
        }
        for i in 0..count {
            if u16_at(page, 14 + i * 2)? & 0x8000 != 0 {
                continue;
            }
            let record = row(page, i);
            if record
                .and_then(|r| word(r, 56))
                .is_some_and(|n| n as usize > left)
            {
                return None;
            }
            if let Some(b) = record.and_then(|r| block(file, r)) {
                left -= b.points.len();
                blocks.push(b);
            } else {
                lost += 1;
            }
        }
    }
    lost = lost.max(declared.saturating_sub(blocks.len()));
    Some((blocks, lost))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(data: &[u8]) -> Vec<u8> {
        let mut page = vec![0; PAGE];
        page[0] = 1;
        page[4..8].copy_from_slice(b"LVAL");
        page[12] = 1;
        let start = PAGE - data.len();
        page[14..16].copy_from_slice(&(start as u16).to_le_bytes());
        page[start..].copy_from_slice(data);
        page
    }

    #[test]
    fn inline_and_external_values() {
        let mut value = [0u8; 12];
        value[0] = 3;
        value[3] = 0x80;
        let inline = [&value[..], b"abc"].concat();
        assert_eq!(blob(b"abc", &inline, 3).unwrap(), b"abc");
        let mut file = vec![0; PAGE];
        file.extend(page(b"abc"));
        value[3] = 0x40;
        value[5] = 1;
        assert_eq!(blob(&file, &value, 3).unwrap(), b"abc");
        assert!(blob(&file[..PAGE + 50], &value, 3).is_none());
    }

    #[test]
    fn chained_values_must_end_and_match_the_declared_length() {
        let mut value = [0u8; 12];
        value[0] = 6;
        value[5] = 1;
        let mut file = vec![0; PAGE];
        file.extend(page(b"\x00\x02\x00\x00abc"));
        file.extend(page(b"\x00\x00\x00\x00def"));
        assert_eq!(blob(&file, &value, 6).unwrap(), b"abcdef");
        file[3 * PAGE - 6] = 1;
        assert!(blob(&file, &value, 6).is_none());
        assert!(blob(&file, &value, 7).is_none());
    }

    #[test]
    fn a_removed_first_slot_can_end_at_the_page_boundary() {
        let mut bytes = page(b"abc");
        bytes[12] = 2;
        bytes.copy_within(14..16, 16);
        bytes[14..16].copy_from_slice(&0xd000u16.to_le_bytes());
        assert!(row(&bytes, 0).is_none());
        assert_eq!(row(&bytes, 1).unwrap(), b"abc");
    }
}
