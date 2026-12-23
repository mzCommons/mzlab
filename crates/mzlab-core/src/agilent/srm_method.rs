//! What the acquisition method of a QqQ run says of its transitions and the MRM visits do not: the compound, and the energy of a visit whose products
//! have energies of their own. The rows come from the `Scan Segments` tables of the method report, or from an older `AcqMethod.xml` in plain XML.

use super::lcdoc::whole;
use super::lcmethod::{blocks, tag, LcMethod};
use super::srm::{thousandths, Q3_JITTER};

/// How far (min) a trace may start or end from the time window its row of the method gives it.
const WINDOW_REACH: f64 = 0.2;

/// A transition of the method: Q1 and Q3 in thousandths, polarity (0: the row does not say), collision energy, compound and the time window (min) of a
/// scheduled method.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    q1: i64,
    q3: i64,
    polarity: i8,
    ce: Option<f64>,
    compound: String,
    window: Option<(f64, f64)>,
}

fn sign(polarity: Option<&str>) -> i8 {
    match polarity {
        Some("Positive") => 1,
        Some("Negative") => -1,
        _ => 0,
    }
}

/// The window of `width` minutes around `center`.
fn window(center: Option<f64>, width: Option<f64>) -> Option<(f64, f64)> {
    let (c, w) = center.zip(width.filter(|w| *w > 0.0))?;
    Some((c - w / 2.0, c + w / 2.0))
}

/// The name on one line: it goes in the id of a chromatogram.
fn one_line(name: Option<&str>) -> String {
    let words: Vec<&str> = name.unwrap_or("").split_whitespace().collect();
    words.join(" ")
}

/// The rows of the tables of the method report.
pub(super) fn rows_of(m: &LcMethod) -> Vec<Row> {
    let tables = m.tables.iter().filter(|t| t.name == "Scan Segments");
    tables
        .flat_map(|t| {
            (0..t.rows.len()).filter_map(move |k| {
                let cell = |name: &str| t.cell(k, name).and_then(whole);
                Some(Row {
                    q1: thousandths(cell("Prec Ion")?),
                    q3: thousandths(cell("Prod Ion")?),
                    polarity: sign(t.cell(k, "Polarity")),
                    ce: cell("CE (V)").map(f64::abs),
                    compound: one_line(t.cell(k, "Cpd Name")),
                    window: window(cell("Ret Time (min)"), cell("Ret Window")),
                })
            })
        })
        .collect()
}

/// The rows of a method in plain XML: a `scanSegment` holds the polarity and the window of its `scanElement`s.
pub(super) fn plain_rows(text: &str) -> Vec<Row> {
    let mut out = Vec::new();
    for s in blocks(text, "scanSegment") {
        let of = |b: &str, name: &str| tag(b, name).as_deref().and_then(whole);
        if !tag(s, "scanType").is_some_and(|t| t.contains("MRM")) {
            continue;
        }
        let polarity = sign(tag(s, "ionPolarity").as_deref());
        let window = window(of(s, "scheduledTime"), of(s, "timeWindow"));
        for e in blocks(s, "scanElement") {
            let Some((q1, q3)) = of(e, "ms1LowMz").zip(of(e, "ms2LowMz")) else {
                continue;
            };
            out.push(Row {
                q1: thousandths(q1),
                q3: thousandths(q3),
                polarity,
                ce: of(e, "collisionEnergy").map(f64::abs),
                compound: one_line(tag(e, "compoundName").as_deref()),
                window,
            });
        }
    }
    out
}

/// The rows of a transition; a run or a row that does not say its polarity meets both.
fn rows_near(rows: &[Row], q1: i64, q3: i64, polarity: i8) -> impl Iterator<Item = &Row> {
    let near = |a: i64, b: i64| a.abs_diff(b) <= Q3_JITTER as u64;
    rows.iter()
        .filter(move |r| near(r.q1, q1) && near(r.q3, q3))
        .filter(move |r| r.polarity == 0 || polarity == 0 || r.polarity == polarity)
}

/// The energy of a transition in the method, when all its rows agree.
pub(super) fn energy_in(rows: &[Row], q1: f64, q3: f64, polarity: i8) -> Option<f64> {
    let mut found =
        rows_near(rows, thousandths(q1), thousandths(q3), polarity).filter_map(|r| r.ce);
    let first = found.next()?;
    found.all(|ce| ce == first).then_some(first)
}

/// The one name of `rows`; None when they have none or more than one.
fn only(rows: &[&Row]) -> Option<String> {
    let first = &rows.first()?.compound;
    let one = !first.is_empty() && rows.iter().all(|r| r.compound == *first);
    one.then(|| first.clone())
}

/// The compound of the trace of a transition measured from `from` to `to` (min). Two compounds may share the masses: the energy tells them apart, then
/// the time window of the method. A trace that fits two of them gets no name.
pub(super) fn compound_in(
    rows: &[Row],
    (q1, q3, polarity): (i64, i64, i8),
    ce: Option<f64>,
    (from, to): (f64, f64),
) -> Option<String> {
    let mut found: Vec<&Row> = rows_near(rows, q1, q3, polarity).collect();
    let keep = |found: &mut Vec<&Row>, fits: &dyn Fn(&Row) -> bool| {
        if found.iter().any(|r| fits(r)) {
            found.retain(|r| fits(r));
        }
    };
    if only(&found).is_none() {
        keep(&mut found, &|r| ce.is_some() && r.ce == ce);
        keep(&mut found, &|r| {
            r.window.is_some_and(|(a, b)| {
                (from - a.max(0.0)).abs() <= WINDOW_REACH && to <= b + WINDOW_REACH
            })
        });
    }
    only(&found)
}

#[cfg(test)]
#[path = "srm_method_tests.rs"]
mod tests;
