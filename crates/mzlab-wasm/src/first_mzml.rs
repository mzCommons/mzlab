//! An early spectrum from a prepared mzML table. Only one physical row and its byte range are decoded.
//! Unavailable previews leave the request to the normal index, including arrays requiring file-level groups.

use js_sys::Function;
use mzlab_core::idxread::ReadAt;
use mzlab_core::json::{parse, Value};
use mzlab_core::mzml::{self, Item};
use mzlab_core::readers::ScanEntry;
use mzlab_core::spechead::tags;
use wasm_bindgen::prelude::*;

const MAX_TABLE: usize = 8 << 20;
const MAX_ROW: usize = 64 << 10;
const MAX_SPAN: u64 = 4 << 20;
const MAX_POINTS: usize = 250_000;

/// Locate row k and count the rows of prepare_upload's compact JSON without materializing the table.
/// Filter strings can contain quotes, commas and brackets. Extra columns can contain nested arrays.
fn row(json: &[u8], k: usize) -> Option<(Value, usize)> {
    if json.len() > MAX_TABLE {
        return None;
    }
    let body = json.strip_prefix(b"[")?.strip_suffix(b"]")?;
    let (mut depth, mut count, mut start) = (0usize, 0, 0);
    let (mut quoted, mut escaped) = (false, false);
    let mut selected = None;
    for (i, &b) in body.iter().enumerate() {
        if escaped {
            escaped = false;
        } else if b == b'"' {
            quoted = !quoted;
        } else if quoted {
            escaped = b == b'\\';
        } else if b == b'[' {
            if depth == 0 {
                start = i;
            }
            depth += 1;
        } else if b == b']' {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                if count == k {
                    selected = Some(body.get(start..=i)?);
                }
                count += 1;
            }
        } else if depth == 0 && b != b',' {
            return None;
        }
    }
    let bytes = selected?;
    if depth != 0 || quoted || bytes.len() > MAX_ROW {
        return None;
    }
    Some((parse(bytes).ok()?, count))
}

/// A standalone fragment cannot tell the decoder to byte-swap the arrays of a pre-1.0 draft.
fn modern(read: &mut impl ReadAt, start: u64) -> Option<()> {
    let mut prefix = vec![0; start.min(4096) as usize];
    read.read_at(0, &mut prefix).ok()?;
    let text = std::str::from_utf8(&prefix).ok()?;
    for item in tags::items(text) {
        if let tags::Item::Tag(t) = item {
            match t.name {
                "indexedmzML" => continue,
                "mzML" => {
                    return t
                        .get("version")
                        .is_none_or(|v| v.trim().starts_with("1."))
                        .then_some(())
                }
                _ => return None,
            }
        }
    }
    None
}

/// Bound zlib output before the core decoder runs. Accept one complete, self-contained spectrum only.
fn point_count(bytes: &[u8]) -> Option<usize> {
    // Limit tag and attribute allocations even if the purported binary data are really markup.
    if bytes.iter().filter(|&&b| b == b'<').take(513).count() > 512
        || bytes.iter().filter(|&&b| b == b'=').take(4097).count() > 4096
    {
        return None;
    }
    let mut tags = tags::items(std::str::from_utf8(bytes).ok()?);
    let tags::Item::Tag(first) = tags.next()? else {
        return None;
    };
    if first.name != "spectrum" || first.kind != tags::Kind::Open {
        return None;
    }
    let n: usize = first.get("defaultArrayLength")?.parse().ok()?;
    if !(1..=MAX_POINTS).contains(&n) {
        return None;
    }
    let (mut arrays, mut closed) = (0, false);
    for item in tags {
        let tags::Item::Tag(tag) = item else { continue };
        // a damaged tag: the whole read answers, with its warning
        if closed || tag.broken {
            return None;
        }
        match tag.name {
            "spectrum" if tag.kind == tags::Kind::Close => closed = true,
            "spectrum"
            | "chromatogram"
            | "spectrumList"
            | "chromatogramList"
            | "mzML"
            | "paramGroupRef"
            | "referenceableParamGroupRef" => return None,
            "binaryDataArray" if tag.kind != tags::Kind::Close => arrays += 1,
            _ => {}
        }
    }
    (closed && (2..=4).contains(&arrays)).then_some(n)
}

fn scan(size: f64, read: &mut impl ReadAt, json: &[u8], k: usize) -> Option<Vec<u8>> {
    let (r, count) = row(json, k)?;
    let start = r.at(0)?.f64()?;
    let end = r.at(1)?.f64()?;
    if !(0.0..=9_007_199_254_740_991.0).contains(&size)
        || size.fract() != 0.0
        || start < 0.0
        || end > size
        || start.fract() != 0.0
        || end.fract() != 0.0
        || r.at(2)?.f64()? != 1.0
    {
        return None;
    }
    let len = (end as u64).checked_sub(start as u64)?;
    if !(1..=MAX_SPAN).contains(&len) {
        return None;
    }
    modern(read, start as u64)?;
    let mut bytes = vec![0; len as usize];
    read.read_at(start as u64, &mut bytes).ok()?;
    let n = point_count(&bytes)?;
    let mut spectrum = None;
    let losses = mzml::parse_counted(&bytes[..], |item| {
        if let Item::Spectrum(s) = item {
            spectrum = Some(s);
        }
    })
    .ok()?;
    drop(bytes);
    let s = spectrum?;
    if losses.damaged() != 0
        || s.mz.len() != n
        || s.intensity.len() != n
        || s.level != 1
        || s.rt != r.at(3)?.f64()?
        || f64::from(s.polarity) != r.at(4)?.f64()?
        || s.profile != r.at(9)?.bool()?
        || tags::unescape(r.at(19)?.str()?, true) != s.id
    {
        return None;
    }
    let entry = ScanEntry {
        id: s.id.clone(),
        rt: s.rt,
        livello: s.level,
        polarita: s.polarity,
        tic: r.at(5)?.f64()?,
        base_peak: None,
        filtro: r.at(8)?.str()?.to_owned(),
        precursore: s.precursor,
        position: None,
    };
    Some(mzlab_core::early_scan::bytes_of(&entry, k, count, &s))
}

/// Zero-based MS1 row of prepare_upload's scans_json, as early_scan/1. No write on fallback.
#[wasm_bindgen]
pub fn early_mzml_scan(size: f64, read: Function, rows: &[u8], k: usize, write: Function) -> bool {
    use mzlab_core::mzidx::Output;
    let Some(packet) = scan(size, &mut crate::JsReader { read }, rows, k) else {
        return false;
    };
    crate::natives::JsOutput { write }
        .write_at(0, &packet)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mzlab_core::mzmlwrite::{Header, MzmlWriter};

    #[test]
    fn prepared_offsets_select_one_of_two_equal_times() {
        let mut writer = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
        writer.open_spectra(2).unwrap();
        let mut s = mzml::Spectrum {
            level: 1,
            polarity: 1,
            rt: 1.25,
            profile: true,
            filter: "MS [50,200]".into(),
            mz: vec![111.25, 115.5],
            intensity: vec![2.5, 6.25],
            ..Default::default()
        };
        for k in 0..2 {
            s.id = format!("scan={k}");
            s.intensity[0] += 1.0;
            writer.spectrum(&s).unwrap();
        }
        writer.close_spectra().unwrap();
        let mut file = writer.finish().unwrap();
        let len = file.len() as u64;
        let prepared = mzlab_core::upload::prepare(&mut file, len, "test.mzML").unwrap();
        let rows = &prepared.table.scans_json;
        let packet = scan(len as f64, &mut file, rows, 1).unwrap();
        let e = ScanEntry {
            id: s.id.clone(),
            rt: s.rt,
            livello: 1,
            polarita: 1,
            tic: 0.0,
            base_peak: None,
            filtro: s.filter.clone(),
            precursore: None,
            position: None,
        };
        assert_eq!(packet, mzlab_core::early_scan::bytes_of(&e, 1, 2, &s));
        assert!(scan(len as f64, &mut file, rows, 2).is_none());
        assert!(scan(1.0, &mut file, rows, 1).is_none());
        let mut old = b"<mzML version='0.99.2'>".to_vec();
        let n = old.len() as u64;
        assert!(modern(&mut old, n).is_none());
    }

    #[test]
    fn invalid_ranges_do_not_read() {
        struct NoRead;
        impl ReadAt for NoRead {
            fn read_at(&mut self, _: u64, _: &mut [u8]) -> mzlab_core::Result<()> {
                panic!("unexpected read")
            }
        }
        for r in [
            "[[9,8,1]]",
            "[[0,10000000,1]]",
            "[[1,8,2]]",
            "[[0,1.5,1]]",
            "[[null,1,1]]",
        ] {
            assert!(scan(1e8, &mut NoRead, r.as_bytes(), 0).is_none());
        }
        let huge = b"<spectrum defaultArrayLength='999999999'><binaryDataArray/><binaryDataArray/></spectrum>";
        assert!(point_count(huge).is_none());
    }
}
