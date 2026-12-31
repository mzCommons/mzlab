//! Feature order follows the input table. The sample summary retains empty
//! samples and separates unassigned counts from measured class totals.
use super::{Assignment, Report};
use mzlab_core::csv_out::csv_text;
use mzlab_core::xlsx::{text, word, workbook, Cell, Sheet};

fn number(value: Option<f64>) -> Cell {
    value.map_or(Cell::Empty, Cell::Num)
}

fn csv(sheet: Sheet) -> String {
    let mut out = String::new();
    for row in sheet.rows {
        for (i, cell) in row.into_iter().enumerate() {
            if i != 0 {
                out.push(',');
            }
            match cell {
                Cell::Empty => {}
                Cell::Num(n) => out.push_str(&n.to_string()),
                Cell::Text(s) | Cell::Word(s) => out.push_str(&csv_text(&s, ',')),
            }
        }
        out.push('\n');
    }
    out
}

impl Report {
    fn feature_sheet(&self) -> Sheet {
        let head = [
            "id",
            "status",
            "formula",
            "class",
            "O/C",
            "H/C",
            "DBE",
            "carbon_oxidation",
        ];
        let mut rows = vec![Vec::from(head.map(word))];
        for (id, assignment) in &self.rows {
            let mut row = vec![text(id)];
            match assignment {
                Assignment::Missing => row.push(word("missing")),
                Assignment::Ambiguous => row.push(word("ambiguous")),
                Assignment::Assigned(d) | Assignment::Outside(d) => row.extend([
                    word(if matches!(assignment, Assignment::Assigned(_)) {
                        "assigned"
                    } else {
                        "outside_limits"
                    }),
                    text(&d.formula),
                    text(&d.class),
                    number(d.oc),
                    number(d.hc),
                    Cell::Num(d.dbe),
                    number(d.carbon_oxidation),
                ]),
            }
            row.resize(head.len(), Cell::Empty);
            rows.push(row);
        }
        Sheet::new("Features", rows)
    }

    fn sample_sheet(&self) -> Sheet {
        let head = [
            "sample", "status", "class", "count", "area", "mean_O/C", "mean_H/C",
        ];
        let mut rows = vec![Vec::from(head.map(word))];
        for sample in &self.samples {
            for (class, totals) in &sample.classes {
                rows.push(vec![
                    text(&sample.name),
                    word("assigned"),
                    text(class),
                    Cell::Num(totals.count as f64),
                    Cell::Num(totals.area),
                    number(totals.mean_oc),
                    number(totals.mean_hc),
                ]);
            }
            let apart = [
                ("ambiguous", sample.ambiguous),
                ("missing", sample.missing),
                ("outside_limits", sample.outside),
            ];
            for (status, count) in apart {
                let mut row = vec![
                    text(&sample.name),
                    word(status),
                    Cell::Empty,
                    Cell::Num(count as f64),
                ];
                row.resize(head.len(), Cell::Empty);
                rows.push(row);
            }
        }
        Sheet::new("Samples", rows)
    }

    /// One row per feature, including ambiguous and missing assignments.
    pub fn features_csv(&self) -> String {
        csv(self.feature_sheet())
    }

    /// Class totals and area-weighted ratios for every input sample.
    pub fn samples_csv(&self) -> String {
        csv(self.sample_sheet())
    }

    /// Both CSV tables in one workbook, with numeric cells and literal text.
    pub fn xlsx(&self) -> Vec<u8> {
        workbook(&[self.feature_sheet(), self.sample_sheet()])
    }
}
