//! Check a saved panel layout or render its panels to CSV.

use super::Entry;

pub(crate) static TABLE: &[Entry] = &[
    Entry::new(
        "layout check",
        "mzlab-cli layout check FILE [--data FILE...] [--out PATH]   check",
        crate::layout_cmd::run,
    )
    .exits(&[0, 1, 2, 3, 4, 6]),
    Entry::new(
        "layout render",
        "mzlab-cli layout render FILE.json FILE... --out PATH [--dry-run]   panels as CSV",
        crate::layout_render::run,
    )
    .schema("layout_render/1"),
];
