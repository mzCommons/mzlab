//! imzML (imaging mass spectrometry, imzml.org): an mzML whose arrays are in a second file, `NAME.ibd`, beside `NAME.imzML`. The XML names each array with
//! IMS:1000102 (offset), IMS:1000103 (number of values) and IMS:1000104 (bytes); a continuous file gives every pixel the same m/z array, a processed one
//! gives each its own, and both are read by the offsets. The XML goes to the mzML reader of `mzml_numpress`; this layer puts the arrays of the ONE spectrum it
//! asks for back inline. The two files carry the same UUID (IMS:1000080 and the first 16 bytes of the `.ibd`), so the `.ibd` of another image is refused.
use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::readers::{Fiducia, FileSet, Limits, Reader, ReaderEntry, CONTRATTO};
use mzlab_core::scantable::Row;

use super::external::{cv_value, drop_term, each_array, with_data, ZLIB};
use super::mzml_numpress::open_data;
use super::np_rewrite::Externals;

pub const ENTRY: ReaderEntry = ReaderEntry {
    id: "imzml",
    contratto: CONTRATTO,
    estensioni: &[".imzml", ".ibd"],
    riconosci: recognize,
    open,
};

const OFFSET: &str = "IMS:1000102";
const COUNT: &str = "IMS:1000103";
const BYTES: &str = "IMS:1000104";
/// "external data", "true" on every array of the `.ibd`.
const EXTERNAL: &str = "IMS:1000101";
/// The UUID, with its own accession or with the `MS:` one that RAW2IMZML gives it.
const UUID: [&str; 2] = ["IMS:1000080", "MS:1000080"];

/// The type of an array: its accession, the bytes of a value in the `.ibd` and the term the mzML reader knows it by. The first integers of the imaging
/// vocabulary were replaced by those of the PSI-MS one; the short ones have no term there and are widened to 32 bits.
const TYPES: [(&str, u64, &str); 8] = [
    ("MS:1000521", 4, "MS:1000521"),
    ("MS:1000523", 8, "MS:1000523"),
    ("MS:1000519", 4, "MS:1000519"),
    ("MS:1000522", 8, "MS:1000522"),
    ("IMS:1000141", 4, "MS:1000519"),
    ("IMS:1000142", 8, "MS:1000522"),
    ("IMS:1100000", 1, "MS:1000519"),
    ("IMS:1100001", 2, "MS:1000519"),
];

/// Either half of the pair is taken: a lone one is refused by `open` with a message that names the other.
fn recognize(fs: &mut FileSet) -> Fiducia {
    match (fs.find(".imzml"), fs.find(".ibd")) {
        (Some(i), _) => {
            let head = fs.testa(i, 4096);
            if crate::open_kind(&head) == Some("mzML") {
                Fiducia::Si
            } else {
                Fiducia::No
            }
        }
        (None, Some(_)) if fs.members.len() == 1 => Fiducia::Si,
        _ => Fiducia::No,
    }
}

fn bad(why: &str) -> Error {
    Error::new("err.file.xml").with("detail", why)
}

fn open(mut fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    let short = |n: &str| n.rsplit(['/', '\\']).next().unwrap_or(n).to_string();
    let (Some(x), Some(b)) = (fs.find(".imzml"), fs.find(".ibd")) else {
        let name = fs.members.first().map(|m| short(&m.name));
        return Err(Error::new("err.file.imzmlPair").with("name", name.unwrap_or_default()));
    };
    let name = short(&fs.members[x].name);
    let head = fs.testa(x, 1 << 16);
    let start = fs.testa(b, 16);
    let head = String::from_utf8_lossy(&head);
    let uuid = UUID.iter().find_map(|a| cv_value(&head, a));
    let uuid = uuid.unwrap_or_default();
    if !same_uuid(&uuid, &start) {
        return Err(Error::new("err.file.imzmlOther")
            .with("name", name)
            .with("other", short(&fs.members[b].name)));
    }
    let mut take = |i: usize| {
        let m = &mut fs.members[i];
        let data: Box<dyn ReadAt> = std::mem::replace(&mut m.data, Box::new(Vec::<u8>::new()));
        (data, m.dim)
    };
    let (xml, dim) = take(x);
    let (data, size) = take(b);
    let ibd = Ibd {
        data,
        size,
        most: limits.byte,
    };
    open_data(
        name,
        xml,
        dim,
        limits,
        Some((Box::new(ibd), "imzml", false)),
    )
}

/// Whether the UUID of the XML is the one at the start of the `.ibd`, in the order it is written or in that of a Windows GUID. A file that gives no
/// UUID, or an `.ibd` too short to have one (it is cut), is not refused here.
fn same_uuid(text: &str, start: &[u8]) -> bool {
    let digits: Vec<u32> = text.chars().filter_map(|c| c.to_digit(16)).collect();
    if digits.len() != 32 || start.len() < 16 || digits.iter().all(|d| *d == 0) {
        return true;
    }
    let mut u: Vec<u8> = digits
        .chunks_exact(2)
        .map(|d| (d[0] * 16 + d[1]) as u8)
        .collect();
    if u == start[..16] {
        return true;
    }
    u[..4].reverse();
    u[4..6].reverse();
    u[6..8].reverse();
    u == start[..16]
}

/// The binary half of the pair.
struct Ibd {
    data: Box<dyn ReadAt>,
    size: u64,
    /// The most bytes of one array (`Limits::byte`).
    most: u64,
}

/// The number a term of `block` gives (some writers put a decimal point or a space in it).
fn number(block: &str, acc: &str) -> Option<u64> {
    let v = cv_value(block, acc)?;
    let v = v.trim();
    v.split_once('.').map_or(v, |(i, _)| i).parse().ok()
}

impl Externals for Ibd {
    fn fill(&mut self, xml: Vec<u8>) -> Result<Vec<u8>> {
        let mut points = None;
        let out = each_array(xml, OFFSET, |block| {
            let (text, n) = self.array(block)?;
            points.get_or_insert(n);
            Ok(text)
        })?;
        Ok(match points {
            Some(n) => with_length(out, n),
            None => out,
        })
    }

    /// One pass over the XML: a spectrum stays when each of its arrays ends inside the `.ibd`.
    fn leave_out(&mut self, xml: &mut dyn ReadAt, rows: &mut Vec<Row>) -> Result<bool> {
        let before = rows.len();
        let Some(end) = rows.iter().map(|r| r.end).max() else {
            return Ok(false);
        };
        let (mut buf, mut from) = (Vec::new(), 0u64);
        let mut keep = Vec::with_capacity(before);
        for r in rows.iter() {
            if r.start < from || r.end > from + buf.len() as u64 {
                from = r.start;
                let n = (r.end - r.start).max(WINDOW).min(end.saturating_sub(from));
                buf.resize(n as usize, 0);
                xml.read_at(from, &mut buf)?;
            }
            let at = |x: u64| (x - from) as usize;
            keep.push(self.holds(&buf[at(r.start)..at(r.end)]));
        }
        let mut k = keep.into_iter();
        rows.retain(|_| k.next().unwrap_or(true));
        Ok(rows.len() < before)
    }
}

/// How much XML `leave_out` reads at once.
const WINDOW: u64 = 4 << 20;

impl Ibd {
    /// Whether the arrays the spectrum `xml` names end inside the file.
    fn holds(&self, xml: &[u8]) -> bool {
        let text = String::from_utf8_lossy(xml);
        text.split("</binaryDataArray>")
            .filter(|a| a.contains(OFFSET))
            .all(|a| {
                let n = |acc| number(a, acc).unwrap_or(0);
                // the type may be in a param group: without the length in bytes a value is at least one byte
                let bytes = match n(BYTES) {
                    0 => n(COUNT),
                    b => b.min(n(COUNT).saturating_mul(8)),
                };
                n(OFFSET).saturating_add(bytes) <= self.size
            })
    }

    /// One `<binaryDataArray>` of the XML with its data read from the `.ibd`, and how many values it has.
    fn array(&mut self, block: &str) -> Result<(String, u64)> {
        let offset = number(block, OFFSET).ok_or_else(|| bad("external offset"))?;
        let count = number(block, COUNT).ok_or_else(|| bad("external array length"))?;
        let has = |acc: &str| block.contains(&format!("accession=\"{acc}\""));
        let &(acc, size, known) = TYPES
            .iter()
            .find(|t| has(t.0))
            .ok_or_else(|| bad("external array without its number type"))?;
        let zlib = has(ZLIB);
        let bytes = if zlib {
            number(block, BYTES).ok_or_else(|| bad("external encoded length"))?
        } else {
            count.saturating_mul(size)
        };
        if bytes > self.most {
            return Err(Error::fixed_limit("imzML array", self.most));
        }
        if offset.saturating_add(bytes) > self.size {
            return Err(bad("external array past the end of the .ibd"));
        }
        let mut data = vec![0u8; bytes as usize];
        self.data.read_at(offset, &mut data)?;
        if size < 4 {
            if zlib {
                return Err(bad("compressed 8-bit or 16-bit external array"));
            }
            data = widened(&data, size as usize);
        }
        let mut b = block.replace(
            &format!("accession=\"{acc}\""),
            &format!("accession=\"{known}\""),
        );
        for term in [EXTERNAL, OFFSET, COUNT, BYTES] {
            b = drop_term(&b, term);
        }
        Ok((with_data(b, &data), count))
    }
}

/// Little-endian signed integers of `size` bytes (1 or 2) as 32-bit ones.
fn widened(data: &[u8], size: usize) -> Vec<u8> {
    data.chunks_exact(size)
        .flat_map(|c| {
            let v = match *c {
                [a, b] => i32::from(i16::from_le_bytes([a, b])),
                _ => i32::from(c[0] as i8),
            };
            v.to_le_bytes()
        })
        .collect()
}

/// The element `xml` with `defaultArrayLength` set to `n`: most writers leave it 0.
fn with_length(mut xml: Vec<u8>, n: u64) -> Vec<u8> {
    const KEY: &[u8] = b"defaultArrayLength=\"";
    let end = xml.iter().position(|b| *b == b'>').unwrap_or(0);
    let at = xml[..end]
        .windows(KEY.len())
        .position(|w| w == KEY)
        .map(|i| i + KEY.len());
    if let Some(a) = at
        && let Some(len) = xml[a..end].iter().position(|b| *b == b'"')
    {
        xml.splice(a..a + len, n.to_string().into_bytes());
    }
    xml
}
