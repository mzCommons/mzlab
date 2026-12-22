#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
//! The mzML drafts before 1.0 store binary arrays big-endian: they read as the same values as their little-endian 1.1 twin.
use crate::mzml::read;
use base64::Engine;
use std::io::Write;

fn b64(raw: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(raw)
}

fn file(version: &str, zlib: bool, mz: &[u8], inten: &[u8]) -> String {
    let z = |raw: &[u8]| {
        if zlib {
            let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            e.write_all(raw).unwrap();
            e.finish().unwrap()
        } else {
            raw.to_vec()
        }
    };
    let comp = if zlib {
        r#"<cvParam accession="MS:1000574"/>"#
    } else {
        ""
    };
    let a = |acc: &str, raw: &[u8]| {
        format!(
            r#"<binaryDataArray><cvParam accession="MS:1000523"/>{comp}<cvParam accession="{acc}"/><binary>{}</binary></binaryDataArray>"#,
            b64(&z(raw))
        )
    };
    format!(
        r#"<mzML version="{version}"><run><spectrumList count="1"><spectrum index="0" id="scan=1" defaultArrayLength="3"><binaryDataArrayList>{}{}</binaryDataArrayList></spectrum></spectrumList></run></mzML>"#,
        a("MS:1000514", mz),
        a("MS:1000515", inten)
    )
}

fn bytes(v: &[f64], big: bool) -> Vec<u8> {
    v.iter()
        .flat_map(|x| {
            if big {
                x.to_be_bytes()
            } else {
                x.to_le_bytes()
            }
        })
        .collect()
}

#[test]
fn draft_arrays_read_big_endian() {
    let (mz, it) = ([100.25, 200.5, 300.75], [10.0, 20.0, 30.0]);
    for zlib in [false, true] {
        for v in ["0.93", "0.99.0", "0.99.1", "0.99.8"] {
            let run = read(file(v, zlib, &bytes(&mz, true), &bytes(&it, true)).as_bytes()).unwrap();
            assert_eq!(run.spectra[0].mz, mz, "{v} zlib={zlib}");
            assert_eq!(run.spectra[0].intensity, [10.0f32, 20.0, 30.0]);
            assert!(!run.losses.partial());
        }
    }
}

/// Some files of the drafts hold little-endian values: read the other way round they are absurd numbers.
#[test]
fn a_draft_with_little_endian_values_is_read_as_such() {
    let (mz, it) = ([100.25, 200.5, 300.75], [10.0, 0.0, 30.0]);
    for zlib in [false, true] {
        let text = file("0.99.1", zlib, &bytes(&mz, false), &bytes(&it, false));
        let run = read(text.as_bytes()).unwrap();
        assert_eq!(run.spectra[0].mz, mz);
        assert_eq!(run.spectra[0].intensity, [10.0f32, 0.0, 30.0]);
    }
}

#[test]
fn later_versions_stay_little_endian() {
    let (mz, it) = ([100.25, 200.5, 300.75], [10.0, 20.0, 30.0]);
    for v in ["0.99.9", "0.99.10", "1.0.0", "1.0.1"] {
        let run = read(file(v, false, &bytes(&mz, false), &bytes(&it, false)).as_bytes()).unwrap();
        assert_eq!(run.spectra[0].mz, mz, "{v}");
    }
}

/// A draft array that inflates far past the undeclared cap reads under its declared length, and a broken extra array leaves the peaks.
#[test]
fn draft_zlib_ratio_and_broken_extra() {
    let n = 300_000usize;
    let zeros = bytes(&vec![0.0f64; n], true);
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    e.write_all(&zeros).unwrap();
    let z = b64(&e.finish().unwrap());
    let arr = |acc: &str, zl: bool, data: &str| {
        let c = if zl {
            r#"<cvParam accession="MS:1000574"/>"#
        } else {
            ""
        };
        format!(
            r#"<binaryDataArray arrayLength="{n}"><cvParam accession="MS:1000523"/>{c}<cvParam accession="{acc}"/><binary>{data}</binary></binaryDataArray>"#
        )
    };
    let xml = format!(
        r#"<mzML version="0.99.8"><run><spectrumList count="1"><spectrum index="0" id="scan=1" defaultArrayLength="{n}"><binaryDataArrayList>{}{}{}</binaryDataArrayList></spectrum></spectrumList></run></mzML>"#,
        arr("MS:1000514", true, &z),
        arr("MS:1000515", true, &z),
        r#"<binaryDataArray arrayLength="3"><cvParam accession="MS:1000523"/><cvParam accession="MS:1000786" name="x" value="x"/><binary>!!!</binary></binaryDataArray>"#
    );
    let run = read(xml.as_bytes()).unwrap();
    assert_eq!(run.spectra[0].mz.len(), n);
    assert!(!run.losses.partial());
}

/// A declared length past the memory budget is refused before anything is inflated.
#[test]
fn draft_declared_length_over_budget_is_refused() {
    let z = b64(&[0x78, 0x9c, 3, 0]);
    let e =
        crate::mzmlarray::big_to_little(crate::numarray::Num::F64, true, &z, 1 << 40).unwrap_err();
    assert_eq!(e.key, crate::error::Error::memory_budget().key);
}

/// A chromatogram read by chunk (`Mzml::chromatogram`) sees the draft version through the header, as the full parse does.
#[test]
fn draft_chromatogram_chunk_reads_big_endian() {
    let (t, y) = ([1.5f64, 2.5, 3.5], [10.0f64, 20.0, 30.0]);
    let arr = |acc: &str, v: &[f64]| {
        format!(
            r#"<binaryDataArray arrayLength="3"><cvParam accession="MS:1000523"/><cvParam accession="{acc}"/><binary>{}</binary></binaryDataArray>"#,
            b64(&bytes(v, true))
        )
    };
    let xml = format!(
        r#"<mzML version="0.99.1"><run><spectrumList count="0"></spectrumList><chromatogramList count="1"><chromatogram index="0" id="TIC" defaultArrayLength="3"><cvParam accession="MS:1000235"/><binaryDataArrayList>{}{}</binaryDataArrayList></chromatogram></chromatogramList></run></mzML>"#,
        arr("MS:1000595", &t),
        arr("MS:1000515", &y)
    );
    let size = xml.len() as u64;
    let mut m = crate::mzmlhead::Mzml::new(xml.into_bytes(), size);
    let cs = m.chromatograms(0).unwrap();
    assert_eq!(m.chromatogram(&cs[0]).unwrap(), (t.to_vec(), y.to_vec()));
}

/// A draft array with no `arrayLength` of its own reads under the spectrum's `defaultArrayLength`.
#[test]
fn draft_zlib_array_uses_the_default_length() {
    let n = 300_000usize;
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    e.write_all(&bytes(&vec![0.0f64; n], true)).unwrap();
    let z = b64(&e.finish().unwrap());
    let arr = |acc: &str| {
        format!(
            r#"<binaryDataArray><cvParam accession="MS:1000523"/><cvParam accession="MS:1000574"/><cvParam accession="{acc}"/><binary>{z}</binary></binaryDataArray>"#
        )
    };
    let xml = format!(
        r#"<mzML version="0.99.1"><run><spectrumList count="1"><spectrum index="0" id="scan=1" defaultArrayLength="{n}"><binaryDataArrayList>{}{}</binaryDataArrayList></spectrum></spectrumList></run></mzML>"#,
        arr("MS:1000514"),
        arr("MS:1000515")
    );
    assert_eq!(read(xml.as_bytes()).unwrap().spectra[0].mz.len(), n);
}
