//! The text of a metadata table before it is split: the `#` lines are comments, except the one that declares the free columns (`sample export` writes
//! it, so types, units and category values come back as they were and nothing is guessed from a header).

use crate::error::Result;
use crate::json::parse;
use crate::samples::csv::bad;
use crate::samples::json3::read_column;
use crate::samples::Column;

/// What starts the line that declares the free columns.
pub(crate) const COLUMNS_LINE: &str = "# mzlab-columns: ";

/// The declared columns of the line, also when a spreadsheet has saved it back as one quoted cell.
fn declared(line: &str) -> Result<Vec<Column>> {
    let plain;
    let line = match line.strip_prefix('"') {
        Some(rest) => {
            plain = rest.replace("\"\"", "\"");
            &plain
        }
        None => line,
    };
    let json = line
        .find('[')
        .zip(line.rfind(']'))
        .filter(|(a, b)| a < b)
        .map(|(a, b)| &line[a..=b])
        .ok_or_else(|| bad(1, "file"))?;
    let v = parse(json.as_bytes()).map_err(|_| bad(1, "file"))?;
    v.arr().iter().map(read_column).collect()
}

/// The table without its comment lines (a `#` inside a quoted field stays) and the columns they declare.
pub(super) fn split(text: &str) -> Result<(String, Vec<Column>)> {
    let mut rest = String::with_capacity(text.len());
    let (mut columns, mut quoted) = (Vec::new(), false);
    for line in text.trim_start_matches('\u{feff}').split_inclusive('\n') {
        let bare = line.trim_end_matches(['\n', '\r']);
        let comment = !quoted && (bare.starts_with('#') || bare.starts_with("\"# "));
        if !comment {
            quoted ^= line.matches('"').count() % 2 == 1;
            rest.push_str(line);
        } else if bare.trim_start_matches('"').starts_with(COLUMNS_LINE) {
            columns = declared(bare)?;
        }
    }
    Ok((rest, columns))
}
