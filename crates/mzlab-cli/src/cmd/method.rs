//! The `method check` command: an acquisition method against a data file (its own table so `file.rs` stays short).

use super::Entry;

pub(crate) static TABLE: &[Entry] = &[Entry::new(
    "method check",
    "mzlab-cli method check METHOD FILE [--sample ID] [--out PATH]   a method (.dam, .meth or a .m folder) against a data file",
    crate::method_check_cmd::run,
)
.schema("method_check/1")
.exits(&[0, 1, 2, 4, 5, 6])];
