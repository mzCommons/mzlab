# Normalising by several internal standards (`mzlab-feat`)

Area: HR feature pipeline in Rust (`crates/mzlab-feat`). One standard serves the whole run in `norm.rs` (`Method::Istd`); the two methods below add several.

- `nearest.rs`, `Method::IstdNearest(refs)`: each row takes the factor of the standard nearest to it in RT (the first listed on a tie). Each standard scales the files as `Istd` does (target = median of its areas over the files that decide), so the scale stays near the raw areas. `View.nearest` holds the per-row factors; `View.factors` is the per-file median over the standards (a summary for the report).
- Evidence: the counts carry `istd.standards`, one object per standard with its row `id`, `rt`, the `rows` it serves and the `missing` files without its peak. Those files are in `unscaled`; their cells are NaN, never scaled by 1. A repeated or unknown standard is an error.
- Blank rules on normalised areas and the blank subtraction need one factor per file: with this method they are `error.normPerRow` (use raw areas or one standard).
- `norm_propose.rs`, `Method::IstdPropose(min_rate)`: nothing is scaled; the counts carry `istd` with the parameters used and up to 20 `candidates` (`id`, `mz`, `rt`, `rate` over the files that decide, `qc_cv` over the QC files, null with fewer than two). Best first: rate down, QC CV up, row up. The user picks the rows.
- `Method::IstdWindows`: the same standards, each named for an RT window `[from, to)` in min; a row takes the standard of its window (first listed on an overlap), a row in none takes the nearest and is counted in `istd.outside`. `istd.standards[].window` shows each window; the nearest rule's bytes do not change. Flow: `normalize` = `istd_windows`, `istd_windows` = `1:0-5, 3:5-12` (id:from-to); an entry that does not read is an error.
- Flow `table.filter`: `normalize` = `istd_nearest` with `istd_ids` (row ids, comma separated), or `istd_propose` with `istd_min_rate` (default 0.9). The spec is `{"method":"istd_nearest","istd":[{"id":1},{"id":3}]}` or `{"method":"istd_propose","min_rate":0.9}`.
- Site, app and CLI share the one view function (`view_json`), so the bytes are the same; no new CLI command, because `commands --json` is at its size guard.
- Tests: `crates/mzlab-feat/tests/norm_nearest.rs`; the plan against the page in `crates/mzlab-cli/src/flow_table_tests.rs`.
