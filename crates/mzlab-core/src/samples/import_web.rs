//! The table the site saved up to mzLab 1.4: eight fixed columns, then the shown columns of the loading table under their English labels. Each label
//! goes where the page writes it today (`samples-io.js`), so an old table opens with no duplicate columns and "Replicate" does not clash with `replicate`.
//! Today's export starts with the same eight columns but declares its free ones, and a declared column is never read here.

use crate::samples::csv::{field_of, header_key};
use crate::samples::csv_fields::Cells;
use crate::samples::Table;

/// The first columns of that table, as it wrote them.
const FIXED: [&str; 8] = [
    "filename",
    "sample_type",
    "time",
    "time_unit",
    "concentration",
    "concentration_unit",
    "replicate",
    "time_confirmed",
];

/// Where a column after the fixed ones goes.
pub(super) enum To {
    /// A field of `samples/1`.
    Field(&'static str),
    /// The free column of a preset of the loading table, with its unit.
    Free(&'static str, Option<&'static str>),
    /// A column of the user named like a fixed one or a preset: a free column, never the field.
    Own(String),
}

fn is_web_table(head: &Cells) -> bool {
    head.len() >= FIXED.len() && FIXED.iter().zip(head).all(|(f, (h, _))| h.trim() == *f)
}

/// A label of the loading table, as the site wrote it.
fn preset(header: &str) -> Option<To> {
    Some(match header.trim() {
        "Comment" => To::Field("note"),
        "Acquisition date/time" => To::Field("acquired"),
        "Dilution factor" => To::Free("dilution", None),
        "Injection volume (µL)" => To::Free("injection_volume", Some("µL")),
        "Replicate" => To::Free("replicate_label", None),
        "Vial / position" => To::Free("vial", None),
        "Operator" => To::Free("operator", None),
        "Instrument" => To::Free("instrument", None),
        "Polarity" => To::Free("polarity_label", None),
        _ => return None,
    })
}

/// For each column, where it goes when `head` is such a table and declares nothing (`plain`); None for one the usual rules read.
/// A header naming a column `table` has before this file keeps meaning that column. A column of the user's own names no field in
/// `fields`, whatever its header.
pub(super) fn targets(
    head: &Cells,
    table: &Table,
    plain: bool,
    fields: &mut [Option<&'static str>],
) -> Vec<Option<To>> {
    let old = plain && is_web_table(head);
    (0..head.len())
        .map(|i| {
            let to = (old && table.column(head[i].0.trim()).is_none())
                .then(|| target(head, i))
                .flatten();
            if matches!(to, Some(To::Own(_))) {
                fields[i] = None;
            }
            to
        })
        .collect()
}

/// Where column `i` of such a table goes.
fn target(head: &Cells, i: usize) -> Option<To> {
    if i < FIXED.len() {
        return None;
    }
    let header = head[i].0.trim();
    if let Some(to) = preset(header) {
        return Some(to);
    }
    // a column of the user named like a fixed one, like another name of its field, or like what a label in this table writes,
    // keeps its own values
    let key = header_key(header);
    let written = head[FIXED.len()..].iter().any(
        |(h, _)| matches!(preset(h), Some(To::Field(name) | To::Free(name, _)) if name == key),
    );
    // `role`, `type`, `time_min` and `dose` write the same field as a fixed column
    let again = matches!(field_of(header), Some("kind" | "time_min" | "dose"));
    (FIXED[1..].contains(&key.as_str()) || again || written)
        .then(|| To::Own(format!("{header} column")))
}
