//! An imzML pair written by the tests: the XML and the `.ibd` it points into, every value from a formula (docs/agenti/imzml.md). Invented numbers only.
#![allow(dead_code)]

use std::io::Write;

/// How the values of an array are stored.
#[derive(Clone, Copy, PartialEq)]
pub enum Num {
    F32,
    F64,
    I32,
    I64,
    /// The two short integers of the imaging vocabulary.
    I8,
    I16,
    /// 32-bit integers under the first term of the imaging vocabulary.
    OldI32,
}

impl Num {
    fn term(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Num::F32 => ("MS", "MS:1000521", "32-bit float"),
            Num::F64 => ("MS", "MS:1000523", "64-bit float"),
            Num::I32 => ("MS", "MS:1000519", "32-bit integer"),
            Num::I64 => ("MS", "MS:1000522", "64-bit integer"),
            Num::I8 => ("IMS", "IMS:1100000", "8-bit integer"),
            Num::I16 => ("IMS", "IMS:1100001", "16-bit integer"),
            Num::OldI32 => ("IMS", "IMS:1000141", "32-bit integer"),
        }
    }

    fn bytes(self, v: &[f64]) -> Vec<u8> {
        let mut o = Vec::new();
        for x in v {
            match self {
                Num::F32 => o.extend((*x as f32).to_le_bytes()),
                Num::F64 => o.extend(x.to_le_bytes()),
                Num::I32 | Num::OldI32 => o.extend((*x as i32).to_le_bytes()),
                Num::I64 => o.extend((*x as i64).to_le_bytes()),
                Num::I8 => o.extend((*x as i8).to_le_bytes()),
                Num::I16 => o.extend((*x as i16).to_le_bytes()),
            }
        }
        o
    }
}

#[derive(Clone)]
pub struct Image {
    /// One m/z array for every pixel, or one each.
    pub continuous: bool,
    /// The terms of the arrays in param groups of the header (as most writers do), or on each array.
    pub groups: bool,
    pub zlib: bool,
    pub mz: Num,
    pub intensity: Num,
    /// Values of each pixel (all the same in a continuous file).
    pub points: Vec<usize>,
    /// Values the XML adds to the length of every array (IMsol does it in some MS/MS images).
    pub too_long: usize,
}

pub const UUID: [u8; 16] = [
    0x10, 0x21, 0x32, 0x43, 0x54, 0x65, 0x46, 0x87, 0x98, 0xA9, 0xBA, 0xCB, 0xDC, 0xED, 0xFE, 0x0F,
];

impl Image {
    pub fn continuous() -> Image {
        Image {
            continuous: true,
            groups: true,
            zlib: false,
            mz: Num::F32,
            intensity: Num::F32,
            points: vec![7; 6],
            too_long: 0,
        }
    }

    pub fn processed() -> Image {
        Image {
            continuous: false,
            groups: false,
            zlib: false,
            mz: Num::F64,
            intensity: Num::F32,
            points: vec![5, 3, 9, 1, 0, 4],
            too_long: 0,
        }
    }

    /// The m/z of pixel `k`: whole numbers and quarters, exact in 32 bits.
    pub fn mz_of(&self, k: usize) -> Vec<f64> {
        let from = if self.continuous { 0 } else { k };
        (0..self.points[k])
            .map(|i| 150.0 + 10.0 * from as f64 + 0.25 * i as f64)
            .collect()
    }

    pub fn intensity_of(&self, k: usize) -> Vec<f64> {
        (0..self.points[k])
            .map(|i| (3 + 2 * k + i) as f64)
            .collect()
    }

    /// The `.imzML` and the `.ibd`.
    pub fn bytes(&self) -> (Vec<u8>, Vec<u8>) {
        let mut ibd = UUID.to_vec();
        let mut put = |num: Num, v: &[f64]| {
            let raw = num.bytes(v);
            let raw = if self.zlib { zlib(&raw) } else { raw };
            let at = ibd.len();
            ibd.extend(&raw);
            let long = self.too_long * num.bytes(&[0.0]).len();
            (at, v.len() + self.too_long, raw.len() + long)
        };
        let shared = self.continuous.then(|| put(self.mz, &self.mz_of(0)));
        let mut spectra = String::new();
        for k in 0..self.points.len() {
            let mz = shared.unwrap_or_else(|| put(self.mz, &self.mz_of(k)));
            let it = put(self.intensity, &self.intensity_of(k));
            spectra += &format!(
                "<spectrum id=\"spectrum={}\" index=\"{k}\" defaultArrayLength=\"0\">{}{}<scanList count=\"1\">{}<scan>{}{}</scan></scanList><binaryDataArrayList count=\"2\">{}{}</binaryDataArrayList></spectrum>\n",
                k + 1,
                cv("MS", "MS:1000511", "ms level", "1"),
                cv("MS", "MS:1000130", "positive scan", ""),
                cv("MS", "MS:1000795", "no combination", ""),
                cv("IMS", "IMS:1000050", "position x", &(k % 3 + 1).to_string()),
                cv("IMS", "IMS:1000051", "position y", &(k / 3 + 1).to_string()),
                self.array("mzArray", true, mz),
                self.array("intensityArray", false, it),
            );
        }
        let groups = if self.groups {
            format!(
                "<referenceableParamGroupList count=\"2\"><referenceableParamGroup id=\"mzArray\">{}</referenceableParamGroup><referenceableParamGroup id=\"intensityArray\">{}</referenceableParamGroup></referenceableParamGroupList>",
                self.terms(true),
                self.terms(false)
            )
        } else {
            String::new()
        };
        let uuid: String = UUID.iter().map(|b| format!("{b:02x}")).collect();
        let kind = if self.continuous {
            cv("IMS", "IMS:1000030", "continuous", "")
        } else {
            cv("IMS", "IMS:1000031", "processed", "")
        };
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\n<mzML xmlns=\"http://psi.hupo.org/ms/mzml\" version=\"1.1\"><cvList count=\"2\"><cv id=\"MS\" fullName=\"PSI-MS\" URI=\"\"/><cv id=\"IMS\" fullName=\"Imaging MS\" URI=\"\"/></cvList>\
             <fileDescription><fileContent>{}{}{kind}</fileContent></fileDescription>{groups}\
             <run id=\"image\"><spectrumList count=\"{}\" defaultDataProcessingRef=\"p\">\n{spectra}</spectrumList></run></mzML>\n",
            cv("MS", "MS:1000579", "MS1 spectrum", ""),
            cv("IMS", "IMS:1000080", "universally unique identifier", &format!("{{{uuid}}}")),
            self.points.len()
        );
        (xml.into_bytes(), ibd)
    }

    fn terms(&self, mz: bool) -> String {
        let (kind, num) = if mz {
            (cv("MS", "MS:1000514", "m/z array", ""), self.mz)
        } else {
            (
                cv("MS", "MS:1000515", "intensity array", ""),
                self.intensity,
            )
        };
        let (r, acc, name) = num.term();
        let packed = if self.zlib {
            cv("MS", "MS:1000574", "zlib compression", "")
        } else {
            cv("MS", "MS:1000576", "no compression", "")
        };
        kind + &cv(r, acc, name, "") + &packed + &cv("IMS", "IMS:1000101", "external data", "true")
    }

    fn array(&self, group: &str, mz: bool, (at, n, bytes): (usize, usize, usize)) -> String {
        let terms = if self.groups {
            format!("<referenceableParamGroupRef ref=\"{group}\"/>")
        } else {
            self.terms(mz)
        };
        format!(
            "<binaryDataArray encodedLength=\"0\">{terms}{}{}{}<binary/></binaryDataArray>",
            cv("IMS", "IMS:1000102", "external offset", &at.to_string()),
            cv(
                "IMS",
                "IMS:1000103",
                "external array length",
                &n.to_string()
            ),
            cv(
                "IMS",
                "IMS:1000104",
                "external encoded length",
                &bytes.to_string()
            ),
        )
    }
}

fn cv(r: &str, acc: &str, name: &str, value: &str) -> String {
    format!("<cvParam cvRef=\"{r}\" accession=\"{acc}\" name=\"{name}\" value=\"{value}\"/>")
}

fn zlib(b: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(b).unwrap();
    e.finish().unwrap()
}
