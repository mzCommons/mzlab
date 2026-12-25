//! Shared: the text of small mzML files with invented values, and their index.
#![allow(dead_code)]

use mzlab_core::idxread::Index;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;

pub fn b64(vals: &[f64]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = vals.iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut s = String::new();
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() {
                A[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    s
}

pub fn array(acc: &str, name: &str, vals: &[f64]) -> String {
    format!("<binaryDataArray encodedLength=\"{}\"><cvParam cvRef=\"MS\" accession=\"MS:1000523\" name=\"64-bit float\"/><cvParam cvRef=\"MS\" accession=\"MS:1000576\" name=\"no compression\"/><cvParam cvRef=\"MS\" accession=\"{acc}\" name=\"{name}\"/><binary>{}</binary></binaryDataArray>", vals.len() * 12, b64(vals))
}

/// A spectrum with 3 peaks; `scan_cv` goes in its `<scan>`, `extra` after the m/z and intensity arrays.
pub fn spectrum(i: usize, rt: f64, scan_cv: &str, extra: &str) -> String {
    format!(
        "<spectrum index=\"{i}\" id=\"scan={}\" defaultArrayLength=\"3\"><cvParam cvRef=\"MS\" accession=\"MS:1000511\" name=\"ms level\" value=\"1\"/><cvParam cvRef=\"MS\" accession=\"MS:1000130\" name=\"positive scan\"/><cvParam cvRef=\"MS\" accession=\"MS:1000127\" name=\"centroid spectrum\"/><cvParam cvRef=\"MS\" accession=\"MS:1000285\" name=\"total ion current\" value=\"30\"/><scanList count=\"1\"><scan><cvParam cvRef=\"MS\" accession=\"MS:1000016\" name=\"scan start time\" value=\"{rt}\" unitCvRef=\"UO\" unitAccession=\"UO:0000031\" unitName=\"minute\"/>{scan_cv}</scan></scanList><binaryDataArrayList count=\"3\">{}{}{extra}</binaryDataArrayList></spectrum>",
        i + 1,
        array("MS:1000514", "m/z array", &[100.0, 200.0, 300.0]),
        array("MS:1000515", "intensity array", &[10.0, 20.0, 30.0]),
    )
}

pub fn mzml(spectra: &[String]) -> Vec<u8> {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<mzML xmlns=\"http://psi.hupo.org/ms/mzml\" version=\"1.1.0\"><cvList count=\"1\"><cv id=\"MS\" fullName=\"PSI-MS\" version=\"4.1.0\" URI=\"x\"/></cvList><run id=\"r\"><spectrumList count=\"{}\" defaultDataProcessingRef=\"d\">{}</spectrumList></run></mzML>",
        spectra.len(),
        spectra.concat()
    )
    .into_bytes()
}

pub fn index_of(bytes: &[u8]) -> Index<Vec<u8>> {
    let mut src = bytes.to_vec();
    let p = prepare(&mut src, bytes.len() as u64, "t.mzML").unwrap();
    let (idx, _) = build_mzml_to_vec(&p.table, bytes, 64 << 20).unwrap();
    let len = idx.len() as u64;
    Index::open(idx, len).unwrap()
}
