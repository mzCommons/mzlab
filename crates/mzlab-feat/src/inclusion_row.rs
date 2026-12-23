//! The row and the header of the inclusion list of mzFinder (m/z, charge, RT window, note), with the numbers printed as `str(float)` of Python.
//! Written by the list of the Dig (`legacy::out`), by the step `export.inclusion` (`export_inclusion`) and by the follow-up report (`flow_reports::follow_list`).

use mzlab_core::csv_safe::text_cell;
use mzlab_core::json::round;

/// Header of the inclusion list.
pub const INCLUSION_HEADER: &str = "m/z,charge,RT_start_min,RT_end_min,note";

/// One row of the inclusion list: m/z, charge 1, RT window in minutes, formula and priority as the note.
pub fn inclusion_row(mz: f64, rt_start: f64, rt_end: f64, formula: &str, priority: f64) -> String {
    let note = format!("{formula} priority {}", num(round(priority, 1)));
    list_row(mz, 1, rt_start, rt_end, &note)
}

/// One row of the list with the charge and the note given by the caller; a quote of the note is doubled.
pub fn list_row(mz: f64, charge: u32, rt_start: f64, rt_end: f64, note: &str) -> String {
    format!(
        "{},{charge},{},{},\"{}\"",
        num(round(mz, 4)),
        num(round(rt_start, 2)),
        num(round(rt_end, 2)),
        text_cell(note).replace('"', "\"\"")
    )
}

/// `str(float)` of Python for the numbers of the list (`5.0`, `254.0597`).
pub fn num(v: f64) -> String {
    let s = format!("{v}");
    if s.contains(['.', 'e', 'N', 'i']) {
        s
    } else {
        s + ".0"
    }
}
