//! The text side of `extract`: the tokens and pairs of a route's `{"rt":[..],"y":[..]}`, the `trace/1` document and the 2-column CSV built from them, and
//! the JSON number and string writers. The number tokens are never parsed, so the bytes of the route are the bytes of the CLI.

use mzlab_core::json::Out;
pub(crate) use mzlab_core::json::{number as jnum, quoted as jstr};

/// The raw body inside `"key":[...]` of a flat JSON text, with no heap allocation.
pub(crate) fn array_body<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let bytes = text.as_bytes();
    let kb = key.as_bytes();
    let mut from = 0;
    while from < bytes.len() {
        let rel = text[from..].find('"')?;
        let q = from + rel;
        let kstart = q + 1;
        let kend = kstart + kb.len();
        if kend + 3 <= bytes.len()
            && &bytes[kstart..kend] == kb
            && &bytes[kend..kend + 3] == b"\":["
        {
            let at = kend + 3;
            let end = at + text[at..].find(']')?;
            return Some(&text[at..end]);
        }
        from = kstart;
    }
    None
}

/// The tokens of the array `"key":[...]` of a flat JSON text, exactly as written.
pub(crate) fn tokens<'a>(text: &'a str, key: &str) -> Option<Vec<&'a str>> {
    let body = array_body(text, key)?;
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
    let data_bytes: usize = pts.iter().map(|(a, b)| a.len() + b.len() + 4).sum();
    let mut o = Out(String::with_capacity(
        schema.len() + head.len() + tail.len() + data_bytes + 64,
    ));
    o.raw("{\"schema\":").str(schema).raw(",").raw(head);
    o.raw(",\"n_points\":").int(pts.len() as i64);
    o.raw(",\"points\":[");
    for (i, (a, b)) in pts.iter().enumerate() {
        if i > 0 {
            o.0.push(',');
        }
        o.0.push('[');
        o.0.push_str(a);
        o.0.push(',');
        o.0.push_str(b);
        o.0.push(']');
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
    let data_bytes: usize = pts.iter().map(|(a, b)| a.len() + b.len() + 2).sum();
    let mut s = String::with_capacity(hx.len() + hy.len() + 2 + data_bytes);
    s.push_str(hx);
    s.push(',');
    s.push_str(hy);
    s.push('\n');
    for (a, b) in pts {
        s.push_str(a);
        s.push(',');
        s.push_str(b);
        s.push('\n');
    }
    s
}
