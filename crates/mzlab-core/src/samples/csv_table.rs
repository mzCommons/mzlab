//! The sample table written as CSV: the fixed columns, the free ones sorted by name and, when recorded, the provenance.

use super::{marks, Cell, Sample, Table, FIXED};

pub(in crate::samples) fn quote(s: &str, sep: char, force: bool) -> String {
    let t = s.trim();
    if force || s.contains([sep, '"', '\n', '\r']) || t.len() != s.len() {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub(in crate::samples) fn fixed(c: &Sample, f: &str) -> String {
    if let Some(word) = marks::of(&c.missing, f) {
        return word.to_string();
    }
    let n = |x: Option<f64>| x.map(|v| format!("{v}")).unwrap_or_default();
    match f {
        "file" => c.file.clone(),
        "sha256" => c.sha256.clone(),
        "sub_sample" => c.sub.clone(),
        "sample_id" => c.sample_id.clone(),
        "polarity" => c.polarity.map(|p| p.to_string()).unwrap_or_default(),
        "matrix" => c.matrix.clone(),
        "batch" => c.batch.clone(),
        "acquired" => c.acquired.clone().unwrap_or_default(),
        "group" => c.group.clone(),
        "kind" => c.kind.clone(),
        "blank_kind" => c.blank_kind.clone().unwrap_or_default(),
        "time" => n(c.time),
        "time_unit" => c.time_unit.clone(),
        "time_confirmed" => c.time_confirmed.to_string(),
        "series" => c.series.clone(),
        "reinjection" => c.reinjection.to_string(),
        "replicate" => c.replicate.to_string(),
        "concentration" => n(c.conc),
        "concentration_unit" => c.unit.clone().unwrap_or_default(),
        "injection_order" if c.order == 0 => String::new(),
        "injection_order" => c.order.to_string(),
        "istd" => c.istd.to_string(),
        "note" => c.note.clone(),
        _ => c.compound.clone(),
    }
}

/// The cell of a free column: the value, else the word that states it missing, else nothing.
pub(in crate::samples) fn free_cell(c: &Sample, name: &str, sep: char) -> String {
    match c.extra_of(name) {
        Some(Cell::Number(x)) => format!("{x}"),
        Some(Cell::Text(s)) => quote(&crate::csv_safe::text_cell(s), sep, s.is_empty()),
        None => marks::of(&c.missing, name).map_or_else(String::new, |w| quote(w, sep, false)),
    }
}

pub(in crate::samples) fn provenance_cell(c: &Sample, sep: char) -> String {
    match c.provenance.is_empty() {
        true => String::new(),
        false => quote(&marks::object(&c.provenance), sep, false),
    }
}

/// The table as CSV, the files in the order given, the free columns sorted by name after the fixed ones; `\n` ends every line.
pub fn write(t: &Table, sep: char) -> String {
    let mut names: Vec<&str> = t.columns.iter().map(|c| c.name.as_str()).collect();
    names.extend(
        t.samples
            .iter()
            .flat_map(|c| c.extra.iter().map(|(k, _)| k.as_str())),
    );
    crate::sortc::slice_ord(&mut names);
    names.dedup();
    let sep_s = sep.to_string();
    let traced = t.samples.iter().any(|c| !c.provenance.is_empty());
    let head: Vec<String> = FIXED
        .iter()
        .chain(names.iter())
        .chain(traced.then_some(&"provenance"))
        .map(|h| quote(h, sep, false))
        .collect();
    let mut out = head.join(&sep_s);
    for c in &t.samples {
        let mut cells: Vec<String> = FIXED
            .iter()
            .map(|f| {
                let v = fixed(c, f);
                let text = matches!(
                    *f,
                    "file"
                        | "sub_sample"
                        | "sample_id"
                        | "matrix"
                        | "batch"
                        | "group"
                        | "series"
                        | "concentration_unit"
                        | "note"
                        | "compound"
                );
                quote(
                    &if text {
                        crate::csv_safe::text_cell(&v).into_owned()
                    } else {
                        v
                    },
                    sep,
                    false,
                )
            })
            .collect();
        for n in &names {
            cells.push(free_cell(c, n, sep));
        }
        if traced {
            cells.push(provenance_cell(c, sep));
        }
        out.push('\n');
        out.push_str(&cells.join(&sep_s));
    }
    out.push('\n');
    out
}
