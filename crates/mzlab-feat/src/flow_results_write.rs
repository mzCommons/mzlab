//! The rows of `flow_results` as JSON, CSV and a workbook.

use std::fmt::Write;

use super::{Results, Row, NOTES};
use crate::aligned::no_peak;
use crate::attrib::state_word;
use crate::export_write::write_quoted;
use mzlab_core::csv_safe::text_cell;
use mzlab_core::json::{round, Out};
use mzlab_core::xlsx::{workbook, Cell, Sheet};

const HEAD: [&str; 32] = [
    "id",
    "mz",
    "q3",
    "rt",
    "rt_range:min",
    "rt_range:max",
    "charge",
    "name",
    "role",
    "formula",
    "formula_status",
    "delta_mz_parent",
    "reaction",
    "score",
    "level",
    "ms2",
    "detected",
    "files",
    "max_area",
    "course",
    "half_life_min",
    "conditions",
    "location_tier",
    "location_atoms",
    "reaction_rules",
    "reaction_atoms",
    "detail_level",
    "detail_reason",
    "where_stays",
    "where_changes",
    "where_lost",
    "where_reason",
];

fn number(v: Option<f64>, d: usize) -> Cell {
    v.filter(|x| x.is_finite())
        .map_or(Cell::Empty, |x| Cell::Num(round(x, d) + 0.0))
}

fn words(s: &str) -> Cell {
    if s.is_empty() {
        Cell::Empty
    } else {
        Cell::Text(s.to_string())
    }
}

impl Results {
    /// The ids of the rows kept, in order.
    pub fn ids(&self) -> Vec<u32> {
        self.rows.iter().map(|r| r.id).collect()
    }

    /// `{"schema":"flow-results/1","total":N,"ids":[..]}`.
    pub fn to_json(&self) -> String {
        let mut o = Out::default();
        o.raw("{\"schema\":\"flow-results/1\",\"total\":")
            .int(self.total as i64)
            .raw(",\"ids\":[");
        for (i, id) in self.ids().iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).int(i64::from(*id));
        }
        o.raw("]}");
        o.0
    }

    fn head(&self) -> Vec<Cell> {
        let mut head: Vec<String> = HEAD
            .iter()
            .chain(NOTES.iter())
            .map(|s| s.to_string())
            .collect();
        for f in &self.names {
            for c in ["area", "height", "feature_state"] {
                head.push(format!("datafile:{f}:{c}"));
            }
        }
        head.into_iter().map(Cell::Text).collect()
    }

    fn line(&self, r: &Row) -> Vec<Cell> {
        let t = &self.table;
        let m = t.meta.ms2_file.get(r.row).map(|_| t.meta.get(r.row));
        let edge = |v: Option<f32>| number(v.map(f64::from), 4);
        let mut line = vec![
            Cell::Num(f64::from(r.id)),
            number(Some(r.mz), 5),
            number(r.q3, 5),
            number(Some(r.rt), 4),
            edge(m.as_ref().map(|m| m.rt_lo)),
            edge(m.as_ref().map(|m| m.rt_hi)),
            m.as_ref()
                .map_or(Cell::Empty, |m| Cell::Num(f64::from(m.charge))),
            words(&r.name),
            words(&r.role),
            words(&r.formula),
            words(if r.formula.is_empty() {
                ""
            } else if r.tentative {
                "tentative"
            } else {
                "proposed"
            }),
            number(r.delta, 5),
            words(&r.change),
            number(r.score, 3),
            words(&r.level),
            words(if r.ms2 { "yes" } else { "no" }),
            Cell::Num(r.detected as f64),
            Cell::Num(t.n_files as f64),
            number(r.max_area, 1),
            words(&r.course),
            number(r.half_life, 3),
            words(self.conditions.get(&r.id).map_or("", String::as_str)),
        ];
        line.extend(r.location.iter().map(|s| words(s)));
        line.extend(r.detail.iter().map(|s| words(s)));
        line.extend(r.notes.iter().map(|s| words(s)));
        for f in 0..t.n_files {
            let c = t.cell(r.row, f);
            let on = !no_peak(t.state[c]);
            line.push(number(t.measured(r.row, f), 1));
            line.push(number(on.then(|| f64::from(t.height[c])), 1));
            line.push(Cell::Word(state_word(t.state[c]).to_uppercase()));
        }
        line
    }

    fn cells(&self) -> Vec<Vec<Cell>> {
        let mut out = vec![self.head()];
        let transitions = self.rows.iter().any(|r| r.q3.is_some());
        if transitions {
            out[0].insert(3, words("polarity"));
        }
        for r in &self.rows {
            let mut line = self.line(r);
            if transitions {
                line.insert(
                    3,
                    words(match r.polarity {
                        1 => "positive",
                        -1 => "negative",
                        _ => "",
                    }),
                );
            }
            out.push(line);
        }
        out
    }

    /// The table as CSV (RFC 4180, comma).
    pub fn to_csv(&self) -> String {
        let mut out = String::new();
        for line in self.cells() {
            for (i, c) in line.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                match c {
                    Cell::Empty => {}
                    Cell::Num(v) => {
                        let _ = write!(out, "{v}");
                    }
                    Cell::Word(s) | Cell::Text(s) => write_quoted(&mut out, &text_cell(s), ','),
                }
            }
            out.push('\n');
        }
        out
    }

    /// The same table as a workbook with one sheet.
    pub fn to_xlsx(&self) -> Vec<u8> {
        workbook(&[Sheet::new("Compounds", self.cells())])
    }
}
