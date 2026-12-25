//! The text side of `extract`: the tokens and pairs of a route's `{"rt":[..],"y":[..]}`, the `trace/1` document and the 2-column CSV built from them, and
//! the JSON number and string writers. The number tokens are never parsed, so the bytes of the route are the bytes of the CLI.

use mzlab_core::json::Out;
pub(crate) use mzlab_core::json::{number as jnum, quoted as jstr};

/// The tokens of the array `"key":[...]` of a flat JSON text, exactly as written.
pub(crate) fn tokens<'a>(text: &'a str, key: &str) -> Option<Vec<&'a str>> {
    let at = text.find(&format!("\"{key}\":["))? + key.len() + 4;
    let end = at + text[at..].find(']')?;
    let body = &text[at..end];
    Some(if body.is_empty() {
        Vec::new()
    } else {
        body.split(',').collect()
    })
}

/// The `x`/`y` token pairs of `text` kept inside `window` (the whole when `None`), by the value of `x`.
pub(crate) fn pairs<'a>(
    x: &[&'a str],
    y: &[&'a str],
    window: Option<(f64, f64)>,
) -> Vec<(&'a str, &'a str)> {
    x.iter()
        .zip(y)
        .filter(|(a, _)| {
            window.is_none_or(|(lo, hi)| a.parse::<f64>().is_ok_and(|v| v >= lo && v <= hi))
        })
        .map(|(a, b)| (*a, *b))
        .collect()
}

/// `{"schema":..,<head>,"points":[[x,y],...],<tail>}`: the head and the tail are JSON members already written (no leading comma).
pub(crate) fn points_doc(schema: &str, head: &str, pts: &[(&str, &str)], tail: &str) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":").str(schema).raw(",").raw(head);
    o.raw(",\"n_points\":").int(pts.len() as i64);
    o.raw(",\"points\":[");
    for (i, (a, b)) in pts.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("[")
            .raw(a)
            .raw(",")
            .raw(b)
            .raw("]");
    }
    o.raw("]");
    if !tail.is_empty() {
        o.raw(",").raw(tail);
    }
    o.raw("}");
    o.0
}

/// The 2-column CSV of `pts` under the header `hx,hy`.
pub(crate) fn points_csv(hx: &str, hy: &str, pts: &[(&str, &str)]) -> String {
    let mut s = format!("{hx},{hy}\n");
    for (a, b) in pts {
        s += &format!("{a},{b}\n");
    }
    s
}
