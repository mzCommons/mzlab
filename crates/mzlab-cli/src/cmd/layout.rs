//! The `layout check` command: a saved panel layout (`layout/1`) checked on its own.

use super::Entry;

pub(crate) static TABLE: &[Entry] = &[
    Entry::new(
        "layout check",
        "mzlab-cli layout check FILE [--data FILE...] [--out PATH]   check a layout",
        crate::layout_cmd::run,
    )
    .exits(&[0, 1, 2, 3, 4, 6]),
    Entry::new(
        "layout render",
        "mzlab-cli layout render FILE.json FILE... --out PATH [--dry-run]   layout panels as CSV",
        crate::layout_render::run,
    ),
];
