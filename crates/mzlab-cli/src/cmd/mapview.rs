//! The `trace cascade` command: the RT x m/z map as one chromatogram per strong m/z (its own table so `file.rs` stays short).

use super::Entry;

pub(crate) static TABLE: &[Entry] = &[Entry::new(
    "trace cascade",
    "mzlab-cli trace cascade FILE [--sample ID] [--set NAME=VALUE...] [--figure PATH] [--out PATH]   strong m/z traces",
    crate::plain::cascade_cmd::run,
)];
