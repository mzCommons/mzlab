//! `peak table --auto --with-table`: the engine's windows and the table measured from them in one answer, plus the CSV-to-JSON shape of the table.

use mzlab_core::error::Result;
use mzlab_core::json::Out;

/// `{"schema":"peak-table-auto/1", ...the --auto answer..., "table": {...}}`: the windows `--auto` found are measured at once, so an agent needs one call.
/// The columns default to `state`, which says per row whether the peak was found by the engine; `--columns` replaces them.
pub(super) fn with_table(files: &str, auto: &str, columns: &[String]) -> Result<String> {
    let cols = if columns.is_empty() {
        vec!["state".to_string()]
    } else {
        columns.to_vec()
    };
    // no peak is an answer: a table with no rows, not a windows file with no window (which is an error)
    let found = mzlab_core::json::parse(auto.as_bytes())?;
    let doc = if mzlab_core::manint::windows_list(&found).is_some() {
        mzlab_core::manint::windows_doc("--auto", auto, &cols, None)?
    } else {
        let list: Vec<String> = cols.iter().map(|c| crate::extract::jstr(c)).collect();
        format!("{{\"windows\":[],\"columns\":[{}]}}", list.join(","))
    };
    let csv = mzlab_core::manint::table_text(files, &doc, false)?;
    let table = csv_to_json(&csv);
    // the --auto keys follow, its own `peak-windows/1` name replaced by the name of the one-call answer
    let body = auto.strip_prefix('{').unwrap_or(auto);
    let body = body
        .strip_prefix("\"schema\":\"peak-windows/1\",")
        .unwrap_or(body);
    Ok(format!(
        "{{\"schema\":\"peak-table-auto/1\",{},\"table\":{}}}\n",
        body.trim_end().trim_end_matches('}'),
        table.trim_end()
    ))
}

/// The cells of one CSV line (a quoted cell may hold commas and doubled quotes).
fn cells_of(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    let mut ch = line.chars().peekable();
    while let Some(c) = ch.next() {
        match c {
            '"' if quoted && ch.peek() == Some(&'"') => {
                cur.push('"');
                ch.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// The table as `{"columns": [..], "rows": [{column: text}]}`: the keys are the header's names, in order; each cell keeps the text of the CSV.
pub(super) fn csv_to_json(csv: &str) -> String {
    let mut lines = csv.lines();
    let head = cells_of(lines.next().unwrap_or(""));
    let mut o = Out::default();
    o.raw("{\"columns\":[");
    for (i, h) in head.iter().enumerate() {
        if i > 0 {
            o.raw(",");
        }
        o.str(h);
    }
    o.raw("],\"rows\":[");
    for (r, line) in lines.enumerate() {
        if r > 0 {
            o.raw(",");
        }
        o.raw("{");
        for (i, c) in cells_of(line).iter().enumerate() {
            if i > 0 {
                o.raw(",");
            }
            o.str(head.get(i).map_or("", String::as_str))
                .raw(":")
                .str(c);
        }
        o.raw("}");
    }
    o.raw("]");
    let sum = mzlab_core::manint::auto_summary(csv);
    if sum != "null" {
        o.raw(",\"auto_summary\":").raw(&sum);
    }
    o.raw(",\"definitions\":")
        .raw(mzlab_core::manint::DEFINITIONS_JSON)
        .raw("}\n");
    o.0
}

/// With `--columns auto`: the summary of the manual against the automatic areas, one line on stderr (the same numbers as `auto_summary` of `--json`).
pub(super) fn auto_note(csv: &str, warn: &mut String) {
    let sum = mzlab_core::manint::auto_summary(csv);
    if sum != "null" {
        *warn += &format!("auto: {sum}\n");
    }
}
