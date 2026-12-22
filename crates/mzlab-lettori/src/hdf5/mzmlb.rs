//! mzMLb (HUPO-PSI): an mzML kept in the dataset `mzML` of an HDF5 file, with the arrays in datasets of their own that the XML names with
//! MS:1002841 (dataset), MS:1002842 (first element) and MS:1002843 (number of elements). The XML goes to the mzML reader of `open::mzml_numpress`;
//! this layer puts each array back inline (plain base64) in the one spectrum or chromatogram the reader asks for, so the file is never expanded as a whole.
//! The compression terms of the XML are not those of the data: HDF5 filters already undid them, so they are dropped and the dataset's own type decides the precision.
use std::collections::HashMap;

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::readers::{Fiducia, FileSet, Limits, Reader, ReaderEntry, CONTRATTO};

use super::{bad, named, Dataset, File, MAGIC};
use crate::open::mzml_numpress::open_data;
use crate::open::np_rewrite::Externals;

pub const ENTRY: ReaderEntry = ReaderEntry {
    id: "mzmlb",
    contratto: CONTRATTO,
    estensioni: &[".mzmlb"],
    riconosci: recognize,
    open,
};

fn recognize(fs: &mut FileSet) -> Fiducia {
    match fs.find(".mzmlb") {
        Some(i) if fs.testa(i, 8) == MAGIC => Fiducia::Si,
        _ => Fiducia::No,
    }
}

fn open(fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    let (name, size) = fs
        .members
        .first()
        .map(|m| (m.name.clone(), m.dim))
        .unwrap_or_default();
    read(fs, limits).map_err(|e| named(e, &name, size, "mzMLb"))
}

fn read(mut fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    let i = fs.find(".mzmlb").ok_or_else(|| fs.not_accepted())?;
    let refused = fs.not_accepted();
    let m = fs.members.get_mut(i).ok_or(refused)?;
    let name = m
        .name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("x.mzMLb")
        .to_string();
    let data: Box<dyn ReadAt> = std::mem::replace(&mut m.data, Box::new(Vec::<u8>::new()));
    let mut file = File::open(data, m.dim, limits)?;
    let mut xml = file
        .dataset("mzML")?
        .ok_or_else(|| bad("no dataset mzML: this is not an mzMLb file"))?;
    let n = xml.len;
    let bytes = file.read_le(&mut xml, 0, n)?;
    if !bytes
        .iter()
        .find(|b| !b.is_ascii_whitespace())
        .is_some_and(|&b| b == b'<' || b == 0xEF)
    {
        return Err(bad("the dataset mzML does not hold XML"));
    }
    let dim = bytes.len() as u64;
    let cut = file.cut;
    open_data(
        name,
        Box::new(bytes),
        dim,
        limits,
        Some((Box::new(Fill::new(file)), "mzmlb", cut)),
    )
}

pub(super) struct Fill {
    file: File,
    sets: HashMap<String, Dataset>,
    /// Datasets stored as differences within each array (mz5 `deltaMZ`): summed back on reading.
    deltas: Vec<String>,
}

const EXTERNAL: [&str; 3] = ["MS:1002841", "MS:1002842", "MS:1002843"];
/// The type terms and the compression terms of an array: the first four say the precision, the last two the compression.
const PRECISION: [(&str, &str); 4] = [
    ("MS:1000521", "32-bit float"),
    ("MS:1000523", "64-bit float"),
    ("MS:1000519", "32-bit integer"),
    ("MS:1000522", "64-bit integer"),
];
const ZLIB: &str = "MS:1000574";
const NO_COMPRESSION: &str = "MS:1000576";

impl Externals for Fill {
    fn fill(&mut self, xml: Vec<u8>) -> Result<Vec<u8>> {
        let Ok(s) = std::str::from_utf8(&xml) else {
            return Ok(xml);
        };
        if !s.contains(EXTERNAL[0]) {
            return Ok(xml);
        }
        const TAG: &str = "</binaryDataArray>";
        let mut out = String::with_capacity(s.len());
        let mut at = 0usize;
        while let Some(rel) = s[at..].find("<binaryDataArray") {
            let a = at + rel;
            // `<binaryDataArrayList` is not an array
            if !s
                .as_bytes()
                .get(a + 16)
                .is_some_and(|b| b.is_ascii_whitespace() || *b == b'>')
            {
                out.push_str(&s[at..a + 1]);
                at = a + 1;
                continue;
            }
            let Some(end) = s[a..].find(TAG).map(|e| a + e + TAG.len()) else {
                break;
            };
            out.push_str(&s[at..a]);
            out.push_str(&if s[a..end].contains(EXTERNAL[0]) {
                self.array(&s[a..end])?
            } else {
                s[a..end].to_string()
            });
            at = end;
        }
        out.push_str(&s[at..]);
        Ok(out.into_bytes())
    }
}

impl Fill {
    pub(super) fn new(file: File) -> Fill {
        Fill {
            file,
            sets: HashMap::new(),
            deltas: Vec::new(),
        }
    }

    pub(super) fn deltas<const N: usize>(&mut self, names: [&str; N]) {
        self.deltas = names.iter().map(|n| n.to_string()).collect();
    }

    /// One `<binaryDataArray>` of the XML with its array read from the dataset it names.
    fn array(&mut self, block: &str) -> Result<String> {
        let name = cv_value(block, EXTERNAL[0])
            .ok_or_else(|| bad("external array without a dataset name"))?;
        let first = cv_value(block, EXTERNAL[1])
            .map_or(Ok(0), |v| v.parse::<u64>())
            .map_err(|_| bad("external offset"))?;
        let count = cv_value(block, EXTERNAL[2])
            .ok_or_else(|| bad("external array without a length"))?
            .parse::<u64>()
            .map_err(|_| bad("external array length"))?;
        if !self.sets.contains_key(&name) {
            let ds = self
                .file
                .dataset(&name)?
                .ok_or_else(|| bad(format!("dataset {name} is missing")))?;
            self.sets.insert(name.clone(), ds);
        }
        let ds = self
            .sets
            .get_mut(&name)
            .ok_or_else(|| Error::new("error.badIndex"))?;
        let t = ds.dtype;
        let mut bytes = self.file.read_le(ds, first, count)?;
        if self.deltas.contains(&name) {
            sum_back(&mut bytes, t.size);
        }
        let mut b = block.to_string();
        for acc in EXTERNAL.iter().chain(&[ZLIB]) {
            b = drop_term(&b, acc);
        }
        // a numeric dataset has the precision it holds: the terms of the XML are replaced by the right ones (byte datasets keep theirs: they carry numpress)
        let number = matches!((t.class, t.size), (0, 4 | 8) | (1, 4 | 8));
        if number {
            for (acc, _) in PRECISION.iter().chain(&[(NO_COMPRESSION, "")]) {
                b = drop_term(&b, acc);
            }
            let prec = match (t.class, t.size) {
                (1, 4) => PRECISION[0],
                (1, _) => PRECISION[1],
                (_, 4) => PRECISION[2],
                _ => PRECISION[3],
            };
            let terms = format!(
                "<cvParam cvRef=\"MS\" accession=\"{}\" name=\"{}\" value=\"\"/><cvParam cvRef=\"MS\" accession=\"{NO_COMPRESSION}\" name=\"no compression\" value=\"\"/>",
                prec.0, prec.1
            );
            let at = [b.find("<binary/>"), b.find("<binary>")]
                .into_iter()
                .flatten()
                .min()
                .or_else(|| b.rfind("</binaryDataArray>"))
                .unwrap_or(b.len());
            b.insert_str(at, &terms);
        }
        let text = base64_of(&bytes);
        let (open, close) = (b.find("<binary/>"), b.find("<binary>"));
        match (open, close) {
            (Some(i), _) => b.replace_range(
                i..i + "<binary/>".len(),
                &format!("<binary>{text}</binary>"),
            ),
            (None, Some(i)) => {
                let e = b[i..]
                    .find("</binary>")
                    .map_or(b.len(), |e| i + e + "</binary>".len());
                b.replace_range(i..e, &format!("<binary>{text}</binary>"));
            }
            _ => {
                let i = b.rfind("</binaryDataArray>").unwrap_or(b.len());
                b.insert_str(i, &format!("<binary>{text}</binary>"));
            }
        }
        Ok(b)
    }
}

fn base64_of(b: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(b)
}

/// The `value` of the cvParam with accession `acc` in `block`.
fn cv_value(block: &str, acc: &str) -> Option<String> {
    let at = block.find(&format!("accession=\"{acc}\""))?;
    let start = block[..at].rfind("<cvParam")?;
    let tag = &block[start..start + block[start..].find('>')? + 1];
    let v = tag.find(" value=\"")? + " value=\"".len();
    Some(tag[v..v + tag[v..].find('"')?].to_string())
}

/// `block` without the cvParam with accession `acc` (all its occurrences).
fn drop_term(block: &str, acc: &str) -> String {
    let key = format!("accession=\"{acc}\"");
    let mut out = block.to_string();
    while let Some(at) = out.find(&key) {
        let Some(start) = out[..at].rfind("<cvParam") else {
            break;
        };
        let Some(e) = out[start..].find('>') else {
            break;
        };
        out.replace_range(start..start + e + 1, "");
    }
    out
}

/// Running sum of little-endian floats of `size` bytes (4 or 8): the values of a delta-coded array back to what they were.
fn sum_back(b: &mut [u8], size: usize) {
    let mut acc = 0f64;
    match size {
        8 => b.chunks_exact_mut(8).for_each(|c| {
            acc += f64::from_le_bytes(c.try_into().unwrap_or([0; 8]));
            c.copy_from_slice(&acc.to_le_bytes());
        }),
        4 => b.chunks_exact_mut(4).for_each(|c| {
            acc += f64::from(f32::from_le_bytes(c.try_into().unwrap_or([0; 4])));
            c.copy_from_slice(&(acc as f32).to_le_bytes());
        }),
        _ => {}
    }
}
