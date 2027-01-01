//! The arrays of the spectrum or chromatogram being walked, gathered from its tags and checked when it closes.
use mzlab_core::error::Result;
use mzlab_core::mzml::{unreadable, ArrayText};
use mzlab_core::spechead::tags::unescape;

use super::tags::{attr, is_empty};

#[derive(Default)]
pub struct Arrays {
    /// The `<referenceableParamGroup>`s of the header: id and accessions.
    groups: Vec<(String, Vec<String>)>,
    in_group: bool,
    /// `defaultArrayLength` of the item.
    declared: usize,
    arrays: Vec<ArrayText>,
    in_array: bool,
    pub in_binary: bool,
}

fn number(tag: &str, key: &str) -> Option<usize> {
    attr(tag, key).and_then(|v| v.trim().parse().ok())
}

impl Arrays {
    /// A spectrum or a chromatogram starts.
    pub fn start(&mut self, tag: &str) {
        self.declared = number(tag, "defaultArrayLength").unwrap_or(0);
        self.arrays.clear();
        (self.in_array, self.in_binary) = (false, false);
    }

    pub fn tag(&mut self, name: &str, tag: &str) {
        let of = |k| attr(tag, k).unwrap_or_default().to_string();
        match name {
            "referenceableParamGroup" => {
                self.groups.push((of("id"), Vec::new()));
                self.in_group = !is_empty(tag);
            }
            "/referenceableParamGroup" => self.in_group = false,
            "binaryDataArray" => {
                let length = number(tag, "arrayLength").unwrap_or(self.declared);
                self.arrays.push(ArrayText {
                    length,
                    ..ArrayText::default()
                });
                self.in_array = !is_empty(tag);
            }
            "/binaryDataArray" => self.in_array = false,
            "binary" => self.in_binary = !is_empty(tag),
            "/binary" => self.in_binary = false,
            "cvParam" if self.in_group => {
                if let Some(g) = self.groups.last_mut() {
                    g.1.push(of("accession"));
                }
            }
            "cvParam" if self.in_array => {
                if let Some(a) = self.arrays.last_mut() {
                    a.terms.push(of("accession"));
                }
            }
            "referenceableParamGroupRef" if self.in_array => {
                let id = of("ref");
                let more = self.groups.iter().find(|g| g.0 == id);
                if let (Some(g), Some(a)) = (more, self.arrays.last_mut()) {
                    a.terms.extend(g.1.iter().cloned());
                }
            }
            // a CDATA section holds text of the element
            n if self.in_binary && n.starts_with("![CDATA[") => {
                let inner = tag.strip_prefix("<![CDATA[");
                let inner = inner.and_then(|t| t.strip_suffix("]]>"));
                self.text(inner.unwrap_or_default().as_bytes());
            }
            _ => {}
        }
    }

    /// Text inside `<binary>`.
    pub fn text(&mut self, bytes: &[u8]) {
        if let Some(a) = self.arrays.last_mut() {
            a.text.push_str(&String::from_utf8_lossy(bytes));
        }
    }

    /// True when the arrays of the item cannot be used; what was gathered is dropped either way.
    pub fn unreadable(&mut self) -> Result<bool> {
        let mut arrays = std::mem::take(&mut self.arrays);
        for a in &mut arrays {
            // a line end can be written as `&#10;`
            if a.text.contains('&') {
                a.text = unescape(&a.text, false).into_owned();
            }
        }
        unreadable(&arrays)
    }
}
