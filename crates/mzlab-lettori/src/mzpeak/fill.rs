//! Puts the arrays back in the XML: each placeholder (`MS:1002841` = `data:N`, `peaks:N`, `chrom:N`, `uv:N`) of the spectrum or chromatogram that the mzML reader asks for
//! becomes its `<binaryDataArray>` elements, read from the signal files (plain base64, the precision the file has).
use base64::Engine;
use mzlab_core::error::Result;

use super::head::esc;
use super::names;
use super::signal::{Series, Signal};
use super::{bad, MARK};
use crate::open::np_rewrite::Externals;

pub struct Fill {
    pub data: Option<Signal>,
    pub peaks: Option<Signal>,
    pub chrom: Option<Signal>,
    pub uv: Option<Signal>,
    pub models: Vec<Vec<f64>>,
    /// The members missing or damaged, and the cause.
    pub damaged: (usize, &'static str),
}

impl Externals for Fill {
    fn damaged(&self) -> (usize, &'static str) {
        self.damaged
    }

    fn fill(&mut self, xml: Vec<u8>) -> Result<Vec<u8>> {
        let Ok(s) = std::str::from_utf8(&xml) else {
            return Ok(xml);
        };
        if !s.contains(MARK) {
            return Ok(xml);
        }
        const TAG: &str = "</binaryDataArray>";
        let (mut out, mut at, mut length) = (String::with_capacity(s.len()), 0usize, None);
        while let Some(rel) = s[at..].find("<binaryDataArray ") {
            let a = at + rel;
            let Some(end) = s[a..].find(TAG).map(|e| a + e + TAG.len()) else {
                break;
            };
            out.push_str(&s[at..a]);
            out.push_str(&match placeholder(&s[a..end]) {
                Some((kind, k)) => {
                    let (text, n) = self.arrays(kind, k)?;
                    length = Some(n);
                    text
                }
                None => s[a..end].to_string(),
            });
            at = end;
        }
        out.push_str(&s[at..]);
        // the length that the metadata gives can differ from the arrays (a mobility frame is read as one spectrum): the arrays are the truth
        if let (Some(n), Some(a)) = (length, out.find("defaultArrayLength=\"")) {
            let (from, to) = (
                a + 20,
                out[a + 20..].find('"').map_or(a + 20, |e| a + 20 + e),
            );
            out.replace_range(from..to, &n.to_string());
        }
        Ok(out.into_bytes())
    }
}

/// `(kind, index)` of a placeholder block.
fn placeholder(block: &str) -> Option<(&str, u64)> {
    let a = block.find(MARK)?;
    let v = &block[a..];
    let v = &v[v.find("value=\"")? + 7..];
    let v = &v[..v.find('"')?];
    let (kind, k) = v.split_once(':')?;
    Some((kind, k.parse().ok()?))
}

impl Fill {
    fn arrays(&mut self, kind: &str, k: u64) -> Result<(String, usize)> {
        // the spacing models are those of the scans
        let model = match kind {
            "data" | "peaks" => self.models.get(k as usize).cloned().unwrap_or_default(),
            _ => Vec::new(),
        };
        let sig = match kind {
            "data" => self.data.as_mut(),
            "peaks" => self.peaks.as_mut(),
            "uv" => self.uv.as_mut(),
            _ => self.chrom.as_mut(),
        };
        let series = sig
            .ok_or_else(|| bad(format!("a {kind} array but no {kind} file")))?
            .read(k, &model)?;
        Ok((
            series.iter().map(block).collect(),
            series.first().map_or(0, |s| s.values.len()),
        ))
    }
}

fn block(s: &Series) -> String {
    let (term, bytes): (&str, Vec<u8>) = match s.data_type.as_str() {
        "MS:1000521" => (
            "MS:1000521",
            s.values
                .iter()
                .flat_map(|v| (*v as f32).to_le_bytes())
                .collect(),
        ),
        "MS:1000519" => (
            "MS:1000519",
            s.values
                .iter()
                .flat_map(|v| (*v as i32).to_le_bytes())
                .collect(),
        ),
        "MS:1000522" => (
            "MS:1000522",
            s.values
                .iter()
                .flat_map(|v| (*v as i64).to_le_bytes())
                .collect(),
        ),
        _ => (
            "MS:1000523",
            s.values.iter().flat_map(|v| v.to_le_bytes()).collect(),
        ),
    };
    let text = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let unit = s
        .unit
        .as_deref()
        .filter(|u| !u.is_empty())
        .map_or(String::new(), |u| {
            format!(
                " unitCvRef=\"{}\" unitAccession=\"{}\" unitName=\"{}\"",
                esc(names::cv_ref(u)),
                esc(u),
                esc(names::name(u))
            )
        });
    format!(
        "<binaryDataArray encodedLength=\"{}\"><cvParam cvRef=\"MS\" accession=\"{term}\" name=\"{}\" value=\"\"/><cvParam cvRef=\"MS\" accession=\"MS:1000576\" name=\"no compression\" value=\"\"/><cvParam cvRef=\"MS\" accession=\"{}\" name=\"{}\" value=\"\"{unit}/><binary>{text}</binary></binaryDataArray>",
        text.len(),
        names::name(term),
        esc(&s.array_type),
        esc(names::name(&s.array_type)),
    )
}
