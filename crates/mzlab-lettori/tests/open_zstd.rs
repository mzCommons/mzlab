//! Synthetic mzML arrays with plain, shuffled and dictionary zstd compression.
#![cfg(all(feature = "aperti", feature = "zstd"))]

mod common;

use common::*;
use mzlab_core::readers::Limits;

fn open(name: &str, b: Vec<u8>) -> Result<Box<dyn mzlab_core::readers::Reader>, String> {
    mzlab_lettori::open(file_set(name, b), &Limits::sito())
        .map_err(|e| format!("{} {:?}", e.key, e.params))
}

#[test]
fn plain_zstd_arrays_give_the_exact_values() {
    let scan = scans();
    let mut z = open("run.mzML", mzml_di(&scan, Cod::Zstd, None)).unwrap();
    assert_eq!(z.samples()[0].scansioni, scan.len());
    for (k, x) in scan.iter().enumerate() {
        let s = z.scan(0, k).unwrap();
        assert_eq!(s.mz, x.mz, "scan {k} m/z");
        // whole counts fit in 32 bits: the scan has no 64-bit copy, the values are the same
        assert!(s.wide.is_none(), "scan {k}");
        let y: Vec<f64> = (0..s.intensity.len()).map(|i| s.intensity_f64(i)).collect();
        assert_eq!(y, x.intensities, "scan {k} intensities");
    }
}

#[test]
fn a_zstd_term_that_is_not_read_yet_is_named_never_read_as_plain() {
    for term in ["MS:1003783", "MS:1003784", "MS:1003785"] {
        let b = mzml_di(&scans(), Cod::ZstdTerm(term), None);
        let r = open("run.mzML", b).and_then(|mut l| {
            l.scan(0, 0)
                .map(|_| ())
                .map_err(|e| format!("{} {:?}", e.key, e.params))
        });
        let e = r.expect_err("must refuse");
        assert!(
            e.contains("err.file.mzmlCompression") && e.contains(term),
            "{term}: {e}"
        );
    }
}

fn planes<const N: usize>(words: &[[u8; N]]) -> Vec<u8> {
    (0..N)
        .flat_map(|k| words.iter().map(move |x| x[k]))
        .collect()
}

fn packed(raw: &[u8]) -> String {
    b64(&ruzstd::encoding::compress_to_vec(
        raw,
        ruzstd::encoding::CompressionLevel::Fastest,
    ))
}

fn twin(dict: &[u8]) -> Vec<u8> {
    let mut scan = scans().remove(0);
    scan.mz = vec![105.25, 117.375, 130.0, 144.875, 170.125];
    scan.intensities = vec![1.5, 80., 1.5, 80., 80.];
    let shuffled = planes(&scan.mz.iter().map(|x| x.to_le_bytes()).collect::<Vec<_>>());
    let xml = String::from_utf8(mzml_di(&[scan], Cod::Zstd, None)).unwrap();
    let mut chunks = xml.split("<binary>");
    let mut out = chunks.next().unwrap().replace("1003780", "1003781");
    for (bytes, chunk) in [&shuffled[..], dict].into_iter().zip(chunks) {
        let (_, tail) = chunk.split_once("</binary>").unwrap();
        out.push_str(&format!("<binary>{}</binary>", packed(bytes)));
        out.push_str(
            &tail
                .replace("1003780", "1003782")
                .replace("1000523", "1000521")
                .replace("64-bit float", "32-bit float"),
        );
    }
    out.into_bytes()
}

fn dictionary() -> Vec<u8> {
    let mut d = 24u64.to_le_bytes().to_vec();
    d.extend(2u64.to_le_bytes());
    d.extend(planes(&[1.5f32.to_le_bytes(), 80f32.to_le_bytes()]));
    d.extend([0, 1, 0, 1, 1]);
    d
}

#[test]
fn shuffled_masses_and_dictionary_intensities() {
    let mut reader = open("test.mzML", twin(&dictionary())).unwrap();
    let scan = reader.scan(0, 0).unwrap();
    assert_eq!(scan.mz, [105.25, 117.375, 130., 144.875, 170.125]);
    assert_eq!(scan.intensity, [1.5, 80., 1.5, 80., 80.]);
}

#[test]
fn reject_invalid_dictionary() {
    for d in [
        vec![0; 15],
        vec![255; 29],
        dictionary()[..28].to_vec(),
        {
            let mut d = dictionary();
            d[24] = 2;
            d
        },
        vec![0; 60],
    ] {
        if let Ok(mut reader) = open("bad.mzML", twin(&d)) {
            assert!(reader.scan(0, 0).is_err());
        }
    }
}
