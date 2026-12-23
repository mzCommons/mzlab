//! What a conversion counts and names at its end.

use crate::convert_report::Item;

/// The files written, one per line: the standard output of a conversion.
pub(crate) fn output_names(items: &[Item]) -> String {
    items
        .iter()
        .filter_map(|i| match i {
            Item::Done { output, .. } => Some(format!("{output}\n")),
            Item::Failed { .. } | Item::Left { .. } | Item::Planned { .. } => None,
        })
        .collect()
}

/// Skipped, converted, failed, and whether an input was still changing.
pub(crate) fn conversion_counts(items: &[Item]) -> (usize, usize, usize, bool) {
    let (mut skipped, mut converted, mut failed) = (0, 0, 0);
    let mut changed = false;
    for item in items {
        match item {
            Item::Done { skipped: true, .. } => skipped += 1,
            Item::Done { .. } | Item::Planned { .. } => converted += 1,
            Item::Left { .. } => {}
            Item::Failed { cause, .. } => {
                failed += 1;
                changed |= cause.split_whitespace().next() == Some("err.file.gone");
            }
        }
    }
    (skipped, converted, failed, changed)
}
