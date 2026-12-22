//! MS-Numpress arrays of one spectrum or chromatogram (the bytes of one `<spectrum>`/`<chromatogram>` element) rewritten as plain 64-bit arrays,
//! so that the engine's mzML parser (`mzml::parse`, `Mzml::chromatogram`), which does not know numpress, reads them unchanged.

use std::borrow::Cow;

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::numarray::ZSTD_ACCESSIONS;
use mzlab_core::numpress;
use mzlab_core::readers::Limits;

const FULL: [&str; 6] = [
    "MS:1002312",
    "MS:1002313",
    "MS:1002314",
    "MS:1002746",
    "MS:1002747",
    "MS:1002748",
];
/// The cvParams of an array that say how it is stored: they are replaced by "64-bit float" and "no compression".
const SHAPE: [&str; 6] = [
    "MS:1000574",
    "MS:1000521",
    "MS:1000523",
    "MS:1000576",
    "MS:1000519",
    "MS:1000522",
];

const CLOSE: &str = "</cvParam>";

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let da = tag.find(&key)? + key.len();
    let until = tag[da..].find('"')?;
    tag.get(da..da + until)
}

fn error(why: &str) -> Error {
    Error::new("err.file.xml").with("detail", why)
}

/// The terms of the group `id` in the file header `head` (empty when there is none).
fn group<'a>(head: &'a str, id: &str) -> &'a str {
    let mut rest = head;
    while let Some(i) = rest.find("<referenceableParamGroup ") {
        rest = &rest[i + 1..];
        let Some(e) = rest.find('>') else { break };
        if attribute(&rest[..e], "id") == Some(id) && !rest[..e].ends_with('/') {
            let body = &rest[e + 1..];
            return body
                .find("</referenceableParamGroup>")
                .map_or("", |n| &body[..n]);
        }
    }
    ""
}

/// Arrays kept outside the XML (the datasets of an mzMLb): `fill` gives the fragment of one spectrum or chromatogram its arrays inline, as plain base64.
pub trait Externals {
    fn fill(&mut self, xml: Vec<u8>) -> Result<Vec<u8>>;
}

/// `xml` with each `referenceableParamGroupRef` replaced by the terms of its group in `head`, where it stands (as `spechead` replays it; an unknown one adds nothing).
pub fn expand(xml: Vec<u8>, head: &str) -> Vec<u8> {
    const REF: &str = "<referenceableParamGroupRef";
    let Ok(s) = std::str::from_utf8(&xml) else {
        return xml;
    };
    if !s.contains(REF) {
        return xml;
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find(REF) {
        out.push_str(&rest[..i]);
        rest = &rest[i + REF.len()..];
        let e = rest.find('>').map_or(rest.len(), |e| e + 1);
        out.push_str(group(head, attribute(&rest[..e], "ref").unwrap_or("")));
        rest = &rest[e..];
    }
    out.push_str(rest);
    out.into_bytes()
}

/// `xml` with every numpress array decoded and written as a plain 64-bit one (borrowed when it has none).
pub fn rewrite<'a>(xml: &'a [u8], limits: &Limits) -> Result<Cow<'a, [u8]>> {
    let Ok(s) = std::str::from_utf8(xml) else {
        return Ok(Cow::Borrowed(xml));
    };
    if !FULL.iter().chain(&ZSTD_ACCESSIONS).any(|a| s.contains(a)) {
        return Ok(Cow::Borrowed(xml));
    }
    let expected = s
        .find("defaultArrayLength=\"")
        .and_then(|i| attribute(s.get(i.saturating_sub(1)..)?, "defaultArrayLength"))
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    let mut out = String::with_capacity(s.len());
    let mut da = 0usize;
    while let Some(rel) = s[da..].find("<binaryDataArray") {
        let a = da + rel;
        let after = s.as_bytes().get(a + "<binaryDataArray".len()).copied();
        if !matches!(after, Some(b' ' | b'>' | b'\n' | b'\r' | b'\t')) {
            // `<binaryDataArrayList`
            out.push_str(&s[da..a + 1]);
            da = a + 1;
            continue;
        }
        let fine = s[a..]
            .find("</binaryDataArray>")
            .map(|e| a + e + "</binaryDataArray>".len())
            .ok_or_else(|| error("unclosed binaryDataArray"))?;
        out.push_str(&s[da..a]);
        out.push_str(&block(&s[a..fine], expected, limits)?);
        da = fine;
    }
    out.push_str(&s[da..]);
    Ok(Cow::Owned(out.into_bytes()))
}

/// One `<binaryDataArray>`; unchanged when it is not numpress. Its own `arrayLength`, when it has one, overrides the `defaultArrayLength` of the spectrum.
fn block<'a>(b: &'a str, expected: usize, limits: &Limits) -> Result<Cow<'a, str>> {
    let expected = b
        .find('>')
        .and_then(|e| attribute(&b[..e], "arrayLength"))
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(expected);
    // the cvParams of the array: (start, end, accession)
    let mut cv: Vec<(usize, usize, &str)> = Vec::new();
    let mut da = 0usize;
    while let Some(rel) = b[da..].find("<cvParam") {
        let a = da + rel;
        let mut fine = a + b[a..].find('>').ok_or_else(|| error("unclosed cvParam"))? + 1;
        let acc = attribute(&b[a..fine], "accession").unwrap_or("");
        // some writers close the term with a tag of its own: it goes with the term
        if !b[a..fine].ends_with("/>") {
            let rest = b[fine..].trim_start();
            if rest.starts_with(CLOSE) {
                fine = b.len() - rest.len() + CLOSE.len();
            }
        }
        cv.push((a, fine, acc));
        da = fine;
    }
    if let Some((_, _, acc)) = cv.iter().find(|(_, _, a)| ZSTD_ACCESSIONS.contains(a)) {
        return zstd_block(b, &cv, acc, expected, limits);
    }
    let Some((np, z)) = cv
        .iter()
        .find_map(|(_, _, acc)| numpress::of_accession(acc))
    else {
        return Ok(Cow::Borrowed(b));
    };
    let zlib = z || cv.iter().any(|(_, _, acc)| *acc == "MS:1000574");
    let (text, bin_a, bin_f) = match b.find("<binary>") {
        Some(i) => {
            let f = b[i..]
                .find("</binary>")
                .ok_or_else(|| error("unclosed binary"))?;
            (
                &b[i + "<binary>".len()..i + f],
                i,
                i + f + "</binary>".len(),
            )
        }
        None => match b.find("<binary/>") {
            Some(i) => ("", i, i + "<binary/>".len()),
            None => return Ok(Cow::Borrowed(b)),
        },
    };
    let values = numpress::decode_text(np, zlib, text, expected)?;
    if (values.len() as u64).saturating_mul(8) > limits.byte {
        return Err(Error::fixed_limit("numpress array", limits.byte));
    }
    let mut out = String::with_capacity(b.len() + values.len() * 11);
    let mut da = 0usize;
    for (a, f, acc) in &cv {
        if *a >= bin_a {
            break;
        }
        if FULL.contains(acc) || SHAPE.contains(acc) {
            out.push_str(&b[da..*a]);
            da = *f;
        }
    }
    out.push_str(&b[da..bin_a]);
    out.push_str(
        "<cvParam cvRef=\"MS\" accession=\"MS:1000523\" name=\"64-bit float\" value=\"\"/>\
         <cvParam cvRef=\"MS\" accession=\"MS:1000576\" name=\"no compression\" value=\"\"/>",
    );
    out.push_str("<binary>");
    out.push_str(&numpress::plain_base64(&values));
    out.push_str("</binary>");
    out.push_str(&b[bin_f..]);
    Ok(Cow::Owned(out))
}

/// mzML stores each byte position as a plane, including dictionary indices.
/// Read directly from the planes to avoid a second copy of the dictionary.
fn expand_planes(
    values: &[u8],
    width: usize,
    indices: Option<(&[u8], usize)>,
    expected: usize,
    cap: u64,
) -> Result<Vec<u8>> {
    let bad = || error("invalid shuffled mzML array");
    let entries = values.len() / width;
    let count = match indices {
        Some((bytes, w)) if bytes.len().is_multiple_of(w) => bytes.len() / w,
        Some(_) => return Err(bad()),
        None => entries,
    };
    let len = count.checked_mul(width).ok_or_else(bad)?;
    if entries * width != values.len() || len as u64 > cap || (expected != 0 && count != expected) {
        return Err(bad());
    }
    let mut result = Vec::new();
    result.try_reserve_exact(len).map_err(|_| bad())?;
    for i in 0..count {
        let j = if let Some((bytes, w)) = indices {
            let mut index = [0; 8];
            for k in 0..w {
                index[k] = bytes[k * count + i];
            }
            usize::try_from(u64::from_le_bytes(index)).map_err(|_| bad())?
        } else {
            i
        };
        if j >= entries {
            return Err(bad());
        }
        for k in 0..width {
            result.push(values[k * entries + j]);
        }
    }
    Ok(result)
}

fn index_width(n: u64) -> usize {
    match n {
        0..=255 => 1,
        256..=65535 => 2,
        65536..=4294967295 => 4,
        _ => 8,
    }
}

/// MS:1003782 has two little-endian u64 fields before the two shuffled arrays.
fn dictionary(raw: &[u8], width: usize, expected: usize, cap: u64) -> Result<Vec<u8>> {
    if raw.is_empty() && expected == 0 {
        return Ok(Vec::new());
    }
    let bad = || error("invalid mzML dictionary");
    let header = raw.get(..16).ok_or_else(bad)?;
    let offset =
        usize::try_from(u64::from_le_bytes(header[..8].try_into().unwrap())).map_err(|_| bad())?;
    let n = u64::from_le_bytes(header[8..].try_into().unwrap());
    let values = raw.get(16..offset).ok_or_else(bad)?;
    let bytes = &raw[offset..];
    if n.checked_mul(width as u64) != Some(values.len() as u64) || (n == 0) != bytes.is_empty() {
        return Err(bad());
    }
    // Writers differ at 255/256 and 65535/65536. Only accept alternate
    // widths when the actual length and the declared count agree exactly.
    let mut w = index_width(n);
    if expected > 0 && bytes.len().is_multiple_of(expected) {
        let actual = bytes.len() / expected;
        if actual == index_width(n.saturating_sub(1)) || actual == index_width(n + 1) {
            w = actual;
        }
    }
    expand_planes(values, width, Some((bytes, w)), expected, cap)
}

/// Undo the byte transform after zstd, preserving the original number type.
fn zstd_block<'a>(
    b: &'a str,
    cv: &[(usize, usize, &str)],
    acc: &str,
    expected: usize,
    limits: &Limits,
) -> Result<Cow<'a, str>> {
    if !matches!(acc, "MS:1003780" | "MS:1003781" | "MS:1003782") {
        return Err(Error::new("err.file.mzmlCompression").with("term", acc));
    }
    let Some(i) = b.find("<binary>") else {
        if expected != 0 && acc != "MS:1003780" {
            return Err(error("missing shuffled array"));
        }
        // `<binary/>` or none: an empty array, only the compression term goes
        return Ok(Cow::Owned(swap_compression(b, cv, 0, 0, "")));
    };
    let f = b[i..]
        .find("</binary>")
        .ok_or_else(|| error("unclosed binary"))?;
    let text = &b[i + "<binary>".len()..i + f];
    let bin_f = i + f + "</binary>".len();
    let width = cv
        .iter()
        .find_map(|(_, _, a)| mzlab_core::numarray::Num::of_accession(a))
        .map_or(8, |n| n.width());
    // an array holds what the spectrum declares; when it declares nothing, no more than the limit of the run
    let cap = match expected.saturating_mul(width) {
        0 => limits.byte,
        n => (n as u64).min(limits.byte),
    };
    // no points declared and no text: an empty array, with no zstd frame to open
    if expected == 0 && text.trim().is_empty() {
        return Ok(Cow::Owned(swap_compression(b, cv, i, bin_f, "")));
    }
    let packed = base64::Engine::decode(
        &mzlab_core::numarray::BASE64,
        text.split_ascii_whitespace().collect::<String>(),
    )
    .map_err(|e| Error::new("err.file.base64").with("detail", e))?;
    // A dictionary can contain one value per point plus its indices.
    let bound = if acc == "MS:1003782" {
        cap.saturating_mul(2).saturating_add(16).min(limits.byte)
    } else {
        cap
    };
    let raw = crate::zstd_hook::unpack(&packed, bound)?;
    let raw = match acc {
        "MS:1003781" => expand_planes(&raw, width, None, expected, cap)?,
        "MS:1003782" => dictionary(&raw, width, expected, cap)?,
        _ => raw,
    };
    let plain = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &raw);
    Ok(Cow::Owned(swap_compression(b, cv, i, bin_f, &plain)))
}

/// `b` with the zstd term replaced by "no compression" and the text of `<binary>` (from `bin_a` to `bin_f`; both 0 for no `<binary>`) by `plain`.
fn swap_compression(
    b: &str,
    cv: &[(usize, usize, &str)],
    bin_a: usize,
    bin_f: usize,
    plain: &str,
) -> String {
    let mut out = String::with_capacity(b.len() + plain.len());
    let mut da = 0usize;
    for (a, f, acc) in cv {
        if ZSTD_ACCESSIONS.contains(acc) {
            out.push_str(&b[da..*a]);
            out.push_str("<cvParam cvRef=\"MS\" accession=\"MS:1000576\" name=\"no compression\" value=\"\"/>");
            da = *f;
        }
    }
    if bin_f == 0 {
        out.push_str(&b[da..]);
    } else {
        out.push_str(&b[da..bin_a]);
        out.push_str("<binary>");
        out.push_str(plain);
        out.push_str("</binary>");
        out.push_str(&b[bin_f..]);
    }
    out
}

/// Yes when the last bytes of the file are its closing tag (`</indexedmzML>` or `</mzML>`).
pub(super) fn closed(data: &mut dyn ReadAt, dim: u64) -> bool {
    let n = dim.min(64);
    let mut tail = vec![0u8; n as usize];
    if data.read_at(dim - n, &mut tail).is_err() {
        return false;
    }
    let tail = tail.trim_ascii_end();
    tail.ends_with(b"</indexedmzML>") || tail.ends_with(b"</mzML>")
}

/// The `<mzML ...>` start tag of a header when it names a `version` (the drafts before 1.0 have big-endian arrays); empty otherwise.
pub(super) fn root_tag(head: &str) -> &str {
    head.find("<mzML")
        .and_then(|a| head[a..].find('>').map(|e| &head[a..a + e + 1]))
        .filter(|t| t.contains("version="))
        .unwrap_or("")
}

#[cfg(test)]
#[path = "np_rewrite_tests.rs"]
mod tests;

#[cfg(test)]
mod crafted {
    use super::*;

    #[test]
    fn a_multibyte_character_before_the_length_attribute_is_no_panic() {
        let xml =
            "<spectrum é defaultArrayLength=\"3\"><cvParam accession=\"MS:1002312\"/></spectrum>";
        let _ = rewrite(xml.as_bytes(), &Limits::sito());
    }
}

#[test]
fn dictionary_indices_have_their_own_planes() {
    let mut raw = (16u64 + 256 * 4).to_le_bytes().to_vec();
    raw.extend(256u64.to_le_bytes());
    raw.extend(0..=255u8);
    raw.resize(16 + 256 * 4, 0);
    raw.extend([255, 0, 3, 0, 0, 0]);
    let expected = [255u8, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0];
    assert_eq!(dictionary(&raw, 4, 3, 12).unwrap(), expected);
    assert!(dictionary(&raw, 4, 3, 11).is_err());
    raw.pop();
    raw.pop();
    raw.pop();
    assert_eq!(dictionary(&raw, 4, 3, 12).unwrap(), expected);
    assert!(expand_planes(&[0; 7], 4, None, 2, 8).is_err());
    assert!(dictionary(&[0; 16], 4, 0, 8).is_err());
    assert_eq!(
        dictionary(&16u128.to_le_bytes(), 4, 0, 8).unwrap(),
        Vec::<u8>::new()
    );
}
