//! `peak table --windows ... --out FILE.xlsx`: keep the column order and precision of the measured CSV.
use std::path::Path;

use crate::Outcome;
use mzlab_core::csv_out::csv_cells;
use mzlab_core::csv_safe::{records, strip_guard};
use mzlab_core::xlsx::{workbook, Cell, Sheet};

fn cell(column: &str, value: String) -> Cell {
    if value.is_empty() {
        return Cell::Empty;
    }
    // A numeric-looking sample name, label or channel is still an identifier.
    if !matches!(
        column,
        "sample" | "label" | "channel" | "file" | "panel" | "conc_unit" | "area_unit"
    ) && let Ok(n) = value.parse::<f64>()
        && n.is_finite()
    {
        return Cell::Num(n);
    }
    // XLSX inline strings cannot run formulas. Undo just the CSV writer's spreadsheet guard.
    Cell::Text(strip_guard(&value).to_string())
}

pub(super) fn save(path: &Path, csv: &str, receipt: bool) -> Outcome {
    let mut lines = records(csv);
    let Some((_, header)) = lines.next() else {
        return Outcome::fail("Missing integration table header");
    };
    let columns = csv_cells(header);
    let mut rows = vec![columns.iter().cloned().map(Cell::Word).collect()];
    for (_, line) in lines {
        if rows.len() == 1_048_576 {
            return Outcome::fail("Too many rows for one worksheet. Export CSV instead.");
        }
        let fields = csv_cells(line);
        if fields.len() != columns.len() {
            return Outcome::fail("Integration table row does not match the header");
        }
        rows.push(
            columns
                .iter()
                .zip(fields)
                .map(|(h, v)| cell(h, v))
                .collect(),
        );
    }
    let count = rows.len() - 1;
    let bytes = workbook(&[Sheet::new("Integrations", rows)]);
    if bytes.is_empty() {
        return Outcome::fail("Integration table exceeds the workbook size limit");
    }
    if let Err(e) = crate::emit::save(path, &bytes) {
        return Outcome::fail_error(&e);
    }
    let stdout = if receipt {
        format!(
            "{{\"format\":\"xlsx\",\"rows\":{count},\"bytes\":{}}}\n",
            bytes.len()
        )
        .into_bytes()
    } else {
        Vec::new()
    };
    Outcome::ok(stdout)
}

#[cfg(test)]
#[path = "manual_table_xlsx_tests.rs"]
mod tests;
