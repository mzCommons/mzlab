//! Whether the arrays of one spectrum or chromatogram can be decoded: what the reader cannot decode, or arrays of two lengths, it gives with no points.
//! `file mzml` copies the arrays without reading them: it asks here which items to leave out.

use super::peaks::{decode_peaks, Arr};
use super::ArrayKind;
use crate::error::{Error, Result};
use crate::mzmlarray::{decode_array, Inflate, Want};
use crate::numarray::Num;

/// One `<binaryDataArray>` as the file writes it: the accessions of its terms, the declared length and the text of `<binary>`.
#[derive(Debug, Default)]
pub struct ArrayText {
    pub terms: Vec<String>,
    /// `arrayLength`, else the `defaultArrayLength` of the item; 0 when the file says neither.
    pub length: usize,
    pub text: String,
}

const ZLIB: &str = "MS:1000574";
const PLAIN: &str = "MS:1000576";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    X,
    Y,
    Other,
}

fn axis(terms: &[String]) -> Axis {
    for t in terms {
        match t.as_str() {
            // m/z, time, wavelength
            "MS:1000514" | "MS:1000595" | "MS:1000617" => return Axis::X,
            // intensity, pressure, temperature, flow rate
            "MS:1000515" | "MS:1000821" | "MS:1000822" | "MS:1000820" => return Axis::Y,
            _ => {}
        }
    }
    Axis::Other
}

/// The number of values of `a`, `None` when this build cannot tell (another compression, an array past a budget); an error of the data
/// (`err.file.*`) when they do not decode.
fn values(a: &ArrayText, along: Axis, inf: &mut Inflate) -> Result<Option<usize>> {
    let text = a.text.trim();
    if let Some((np, z)) = a
        .terms
        .iter()
        .find_map(|t| crate::numpress::of_accession(t))
    {
        return crate::numpress::decode_text(np, z, text, a.length).map(|v| Some(v.len()));
    }
    let zlib = a.terms.iter().any(|t| t == ZLIB);
    let named = zlib || a.terms.iter().any(|t| t == PLAIN);
    if !named {
        // a compression this build does not know: only the alphabet of base64 can be checked
        let sound =
            |c: u8| c.is_ascii_alphanumeric() || c.is_ascii_whitespace() || b"+/=".contains(&c);
        return match text.bytes().all(sound) {
            true => Ok(None),
            false => Err(Error::new("err.file.base64").with("detail", "not a base64 character")),
        };
    }
    let num = a.terms.iter().find_map(|t| Num::of_accession(t));
    let num = num.unwrap_or(Num::F64);
    // the reader's own path for the two arrays of a spectrum, the width its bytes prove included
    if along != Axis::Other {
        let kind = match along {
            Axis::X => ArrayKind::Mz,
            _ => ArrayKind::Intensity,
        };
        let one = Arr {
            kind,
            num,
            zlib,
            text,
            name: "",
        };
        let p = decode_peaks(std::iter::once(one), a.length, inf)?;
        return Ok(Some(match along {
            Axis::X => p.mz.len(),
            _ => p.it.len(),
        }));
    }
    decode_array(num, zlib, text, a.length, inf, Want::F64).map(|(v, _)| Some(v.len()))
}

/// True when these arrays cannot be used: one does not decode, or the two axes of the item do not have the same length. Two axes that agree
/// with each other and not with the declared length stay: that is how a writer's slip looks, and the values are whole. An error that is not
/// of the data (memory, cancel) is returned.
pub fn unreadable(arrays: &[ArrayText]) -> Result<bool> {
    let mut inf = Inflate::new();
    let (mut x, mut y) = (None, None);
    for a in arrays {
        let along = axis(&a.terms);
        let n = match values(a, along, &mut inf) {
            Ok(n) => n,
            Err(e) if crate::readers::damages_one(&e) => return Ok(true),
            // past a limit: nothing to say about it
            Err(e) if e.key == "error.fixedLimit" || e.key == "error.memoryBudget" => None,
            Err(e) => return Err(e),
        };
        match along {
            Axis::X => x = n,
            Axis::Y => y = n,
            Axis::Other => {}
        }
    }
    Ok(match (x, y) {
        (Some(x), Some(y)) => x != y,
        _ => false,
    })
}
