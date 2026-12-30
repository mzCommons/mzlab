//! The queries of one row: `table.match` (`mzlab_ops` `rows_ions`) and the DIA spectra of `spectra.ms2` (`mzlab_feat` `flow_ms2::row_ions`) name the MS2 of the reference
//! ion `<row>` and those of the other ions of the compound `<row>@<m/z>:<role>`. DIA adds `:<m/z of the row>`: compounds that elute together are in one spectrum there, so
//! the name is good for the row only when the library spectrum has the ion of the row among its fragments. Their hits are ranked together under the id of the row, and a hit of another ion names that ion.

use super::set::Libs;
use super::{query_id, Cand};
use crate::frag_tol::FragTol;
use crate::spec::Spectrum;
use mzlab_core::json::Out;

/// A query of a row: its position in the file and, when it is not the reference ion, its m/z and role as the MGF writes them.
pub(crate) struct Ion {
    pub(crate) query: usize,
    other: Option<(f64, String)>,
    /// The m/z of the row that the library spectrum must have.
    row_mz: Option<f64>,
}

impl Ion {
    /// Whether the library spectrum of a candidate can name the row.
    pub(crate) fn admits(&self, lib: &Libs, c: &Cand, frag: FragTol) -> bool {
        let Some(mz) = self.row_mz else { return true };
        let near = |p: &f64| (p - mz).abs() <= frag.at(mz);
        (lib.lib(c.lib).peaks(c.index)).is_ok_and(|(peaks, _)| peaks.iter().any(near))
    }

    /// `,"ion":{"mz","role","library"}` of a hit that comes from another ion of the row; `library` is the ion of the record.
    pub(crate) fn write(&self, o: &mut Out, library: &str) {
        if let Some((mz, role)) = &self.other {
            o.raw(",\"ion\":{\"mz\":").num(*mz);
            o.raw(",\"role\":").str(role);
            o.raw(",\"library\":").str(library).raw("}");
        }
    }
}

/// The roles a tag can have.
const ROLES: [&str; 4] = ["M", "adduct", "dimer", "undetermined"];

/// The parts of a tag, `(row, m/z, role, m/z of the row)`; `None` for the id of a row alone and for a name of the user that only looks like one.
fn split(id: &str) -> Option<(&str, f64, &str, Option<f64>)> {
    let (row, rest) = id.split_once('@')?;
    let (mz, role) = rest.split_once(':')?;
    let (role, row_mz) = match role.split_once(':') {
        Some((role, mz)) => (role, Some(mz.parse().ok()?)),
        None => (role, None),
    };
    ROLES
        .contains(&role)
        .then_some((row, mz.parse().ok()?, role, row_mz))
}

/// The rows in the order of their first query, each with its queries. In `spectra.match` a row has one spectrum per file, each with its own candidates: the
/// other ions go with the last spectrum of their row.
pub(crate) fn rows(spectra: &[Spectrum]) -> Vec<(String, Vec<Ion>)> {
    let mut out: Vec<(String, Vec<Ion>)> = Vec::with_capacity(spectra.len());
    let mut at = std::collections::HashMap::new();
    for (query, s) in spectra.iter().enumerate() {
        let id = query_id(query, s);
        let Some((row, mz, role, row_mz)) = split(&id) else {
            at.insert(id.clone(), out.len());
            out.push((
                id,
                vec![Ion {
                    query,
                    other: None,
                    row_mz: None,
                }],
            ));
            continue;
        };
        let other = Some((mz, role.to_string()));
        let k = *at.entry(row.to_string()).or_insert_with(|| {
            out.push((row.to_string(), Vec::new()));
            out.len() - 1
        });
        out[k].1.push(Ion {
            query,
            other,
            row_mz,
        });
    }
    out
}
