//! The transition tables of the TSQ Quantum and Vantage methods, printed in columns of fixed width. An «EZ Method» has one table (`Parent Product CE Start Stop
//! S-Lens Pol Trigger Reference Name`, a long name goes on in the next line); a «Regular Method» has one per scan event (`Parent Center Width Time CE Q1 PW
//! Q3 PW Tube Lens`), whose polarity is in the line of the event and whose times are those of its segment.

use super::{number, read_head, Col, Row, Table};

/// The columns of a table, in order, and where the name starts (characters from the start of the line).
pub(super) struct Columns {
    cols: Vec<Col>,
    name_at: Option<usize>,
}

/// The columns when `line` is the header of such a table.
pub(super) fn columns(line: &str) -> Option<Columns> {
    let words: Vec<&str> = line.split_whitespace().collect();
    if words.first() != Some(&"Parent") || !words.contains(&"CE") {
        return None;
    }
    let mut cols = Vec::new();
    let mut it = words.iter().peekable();
    while let Some(w) = it.next() {
        // two words, one column: `Q1 PW`, `Q3 PW`, `Tube Lens`
        if matches!(it.peek(), Some(&&"PW" | &&"Lens")) {
            it.next();
        }
        cols.push(match *w {
            "Parent" => Col::Q1,
            "Product" | "Center" => Col::Q3,
            "CE" => Col::Ce,
            "Start" => Col::Start,
            "Stop" => Col::End,
            "S-Lens" | "Tube" => Col::Rf,
            "Pol" => Col::Polarity,
            "Time" => Col::Dwell,
            "Name" => Col::Name,
            _ => Col::Other,
        });
    }
    let name_at =
        (cols.last() == Some(&Col::Name)).then(|| line.trim_end().chars().count() - "Name".len());
    cols.contains(&Col::Q3).then_some(Columns { cols, name_at })
}

/// The text of `line` from character `at` on, its last spaces included (a name cut at a space goes on in the next line).
fn from_char(line: &str, at: usize) -> &str {
    line.char_indices()
        .nth(at)
        .and_then(|(i, _)| line.get(i..))
        .unwrap_or("")
}

/// A row, `None` when the line is not one.
fn row(c: &Columns, line: &str) -> Option<Row> {
    let mut r = Row::default();
    let (mut q1, mut q3) = (None, None);
    let mut cells = line.split_whitespace();
    for col in &c.cols {
        if *col == Col::Name {
            break;
        }
        let cell = cells.next()?;
        match col {
            Col::Q1 => q1 = number(cell),
            Col::Q3 => q3 = number(cell),
            Col::Ce => r.ce_ev = number(cell),
            Col::Start => r.start_min = number(cell),
            Col::End => r.end_min = number(cell),
            Col::Rf => r.rf_lens_v = number(cell),
            Col::Dwell => r.dwell_ms = number(cell).map(|s| (s * 1e6).round() / 1e3),
            Col::Polarity => r.polarity = sign(cell),
            Col::Name | Col::Other => {}
        }
    }
    (r.q1, r.q3) = (q1?, q3?);
    if let Some(at) = c.name_at {
        r.name = from_char(line, at).to_string();
    }
    Some(r)
}

fn sign(cell: &str) -> Option<&'static str> {
    match cell {
        "+" => Some("positive"),
        "-" => Some("negative"),
        _ => None,
    }
}

/// `Segment 3:` gives 3.
fn segment_of(line: &str) -> Option<usize> {
    let n = line.trim().strip_prefix("Segment ")?.strip_suffix(':')?;
    n.trim().parse().ok()
}

/// The polarity of the line of a scan event, ` 2: - c SRM Micro Scans 1,`.
fn event_polarity(line: &str) -> Option<&'static str> {
    let (n, rest) = line.trim().split_once(':')?;
    n.parse::<u32>().ok()?;
    sign(rest.split_whitespace().next()?)
}

/// Every table of the text, one after the other.
pub(super) fn parse(lines: &[&str]) -> Option<Table> {
    let mut table = Table::default();
    let mut open: Option<Columns> = None;
    let mut durations: Vec<f64> = Vec::new();
    let (mut segment, mut polarity) = (None, None);
    let mut found = false;
    for (k, line) in lines.iter().enumerate() {
        if let Some(c) = columns(line) {
            if !found {
                read_head(lines.get(..k)?, &mut table);
                found = true;
            }
            open = Some(c);
            continue;
        }
        if let Some(c) = &open {
            if let Some(mut r) = row(c, line) {
                r.polarity = r.polarity.or(polarity);
                if let Some(n) = segment.filter(|n| *n > 0 && *n <= durations.len()) {
                    let end =
                        |n: usize| (durations.iter().take(n).sum::<f64>() * 1e4).round() / 1e4;
                    r.start_min = r.start_min.or(Some(end(n - 1)));
                    r.end_min = r.end_min.or(Some(end(n)));
                }
                table.rows.push(r);
                continue;
            }
            // the rest of a long name: nothing before the column of the names
            let rest = c
                .name_at
                .filter(|at| !line.trim().is_empty() && line.chars().take(*at).all(|c| c == ' '));
            if let (Some(at), Some(last)) = (rest, table.rows.last_mut()) {
                last.name.push_str(from_char(line, at));
                continue;
            }
            table.cut = k + 1 == lines.len() && !line.trim().is_empty();
            open = None;
        }
        if let Some(rest) = line.trim().strip_prefix("Duration (min)") {
            durations.extend(rest.split_whitespace().filter_map(number));
        } else if let Some(n) = segment_of(line) {
            (segment, polarity) = (Some(n), None);
        } else if let Some(p) = event_polarity(line) {
            polarity = Some(p);
            if table.kind.is_none() && line.split_whitespace().any(|w| w == "SRM") {
                table.kind = Some("SRM".into());
            }
        }
    }
    for r in &mut table.rows {
        r.name = r.name.trim().to_string();
    }
    (!table.rows.is_empty()).then_some(table)
}
