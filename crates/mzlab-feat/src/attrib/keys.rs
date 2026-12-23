//! Stable keys of the attribution table (`attrib-keys/1`): `file_uid` names a file by what it holds, `row_uid` names a row by the peaks that founded it.
//! The row `id` (position in the table) stays as it is; the keys are what a saved decision is tied to, so a sort, a filter, a rename, an area correction or a
//! gap fill never moves it to another row, and a new alignment with other members gives new keys.

use std::collections::BTreeMap;

use mzlab_core::budget::sha256_hex;

use crate::aligned::{Aligned, CELL_DETECTED, CELL_TARGETED};
use crate::samples::Sample;
use crate::sortc::SortC;

pub const SCHEMA: &str = "attrib-keys/1";
/// Hex characters kept from the SHA-256 of a key.
const KEEP: usize = 20;

fn short(text: &str) -> String {
    sha256_hex(text.as_bytes())[..KEEP].to_string()
}

/// The key of a file: the SHA-256 of its content and the sub-sample inside it (a name only when the table holds no hash). A renamed file keeps it; two
/// samples of one `.wiff` do not share it.
pub fn file_uid(s: &Sample) -> String {
    let id = if s.sha256.is_empty() {
        &s.file
    } else {
        &s.sha256
    };
    short(&format!("file_uid/1\0{id}\0{}", s.sample_id))
}

/// The keys of the rows, in row order, and how many rows had to be told apart by a suffix (`-2`, `-3`...) because their founding peaks are the same.
/// A row is founded by its detected and targeted cells (file and apex time); a filled cell never founds a row, so the gap fill leaves the key alone.
/// A row with no founding peak is named by its m/z and RT.
pub fn row_uids(t: &Aligned, file_uids: &[String]) -> (Vec<String>, usize) {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut collisions = 0;
    let mut out = Vec::with_capacity(t.len());
    for r in 0..t.len() {
        let mut peaks: Vec<(&str, u32)> = (0..t.n_files)
            .filter(|&f| matches!(t.state[t.cell(r, f)], CELL_DETECTED | CELL_TARGETED))
            .map(|f| (file_uids[f].as_str(), t.apex_rt[t.cell(r, f)].to_bits()))
            .collect();
        peaks.sortc_by(|a, b| a.cmp(b));
        let q3 = t.q3.get(r).copied().unwrap_or(0.0);
        let mut text = format!(
            "row_uid/1\0{:016x}\0{:016x}",
            t.mz[r].to_bits(),
            q3.to_bits()
        );
        if peaks.is_empty() {
            text.push_str(&format!("\0none\0{:016x}", t.rt[r].to_bits()));
        }
        for (u, b) in peaks {
            text.push_str(&format!("\0{u}:{b:08x}"));
        }
        let base = short(&text);
        let n = seen.entry(base.clone()).or_insert(0);
        *n += 1;
        out.push(if *n == 1 {
            base
        } else {
            collisions += 1;
            format!("{base}-{n}")
        });
    }
    (out, collisions)
}

/// The founding peaks of row `r` as text (`file_uid:apex`), sorted: what `row_uid` hashes, kept so that a later alignment can say which of its rows hold
/// the peaks of an old row (`history`). A filled cell is not one of them.
pub fn founding_peaks(t: &Aligned, r: usize, file_uids: &[String]) -> Vec<String> {
    let mut v: Vec<String> = (0..t.n_files)
        .filter(|&f| matches!(t.state[t.cell(r, f)], CELL_DETECTED | CELL_TARGETED))
        .map(|f| format!("{}:{:08x}", file_uids[f], t.apex_rt[t.cell(r, f)].to_bits()))
        .collect();
    v.sortc_by(|a, b| a.cmp(b));
    v
}
