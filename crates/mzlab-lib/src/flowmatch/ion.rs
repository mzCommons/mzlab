//! The queries of one row: `table.match` writes the MS2 of the reference ion as `<row>` and those of the other ions of the compound as `<row>@<m/z>:<role>`
//! (`mzlab_ops` `rows_ions`). Their hits are ranked together under the id of the row, and a hit of another ion names that ion.

use super::query_id;
use crate::spec::Spectrum;
use mzlab_core::json::Out;

/// A query of a row: its position in the file and, when it is not the reference ion, its m/z and role as the MGF writes them.
pub(crate) struct Ion {
    pub(crate) query: usize,
    other: Option<(f64, String)>,
}

impl Ion {
    /// `,"ion":{"mz","role","library"}` of a hit that comes from another ion of the row; `library` is the ion of the record.
    pub(crate) fn write(&self, o: &mut Out, library: &str) {
        if let Some((mz, role)) = &self.other {
            o.raw(",\"ion\":{\"mz\":").num(*mz);
            o.raw(",\"role\":").str(role);
            o.raw(",\"library\":").str(library).raw("}");
        }
    }
}

/// The parts of a tag; `None` for the id of a row alone.
fn split(id: &str) -> Option<(&str, f64, &str)> {
    let (row, rest) = id.split_once('@')?;
    let (mz, role) = rest.split_once(':')?;
    Some((row, mz.parse().ok()?, role))
}

/// The rows in the order of their first query, each with its queries. In every step but `table.match` a query is alone: its id is the user's.
pub(crate) fn rows(step: &str, spectra: &[Spectrum]) -> Vec<(String, Vec<Ion>)> {
    let mut out: Vec<(String, Vec<Ion>)> = Vec::with_capacity(spectra.len());
    let mut at = std::collections::HashMap::new();
    for (query, s) in spectra.iter().enumerate() {
        let id = query_id(query, s);
        let tag = split(&id).filter(|_| step == "table.match");
        let Some((row, mz, role)) = tag else {
            if step == "table.match" {
                at.insert(id.clone(), out.len());
            }
            out.push((id, vec![Ion { query, other: None }]));
            continue;
        };
        let other = Some((mz, role.to_string()));
        let k = *at.entry(row.to_string()).or_insert_with(|| {
            out.push((row.to_string(), Vec::new()));
            out.len() - 1
        });
        out[k].1.push(Ion { query, other });
    }
    out
}
