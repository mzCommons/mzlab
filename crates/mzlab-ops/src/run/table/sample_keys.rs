//! Match against the complete input list before moving any row. Preserve custom
//! metadata by moving the parsed rows, never rebuilding them from known fields.
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, write_value, Out, Value};
use mzlab_core::runname::{base, stem};

fn field<'a>(row: &'a Value, key: &str) -> &'a str {
    row.get(key).and_then(Value::str).unwrap_or("")
}

// Legacy producers use zero-filled placeholders, including a short "00".
fn digest(value: &str) -> &str {
    if value.bytes().all(|b| b == b'0') {
        ""
    } else {
        value
    }
}

fn target(rows: &[Value], input: &Value) -> Result<usize> {
    let name = base(field(input, "name"));
    let bad = || Error::new("error.badSamples").with("file", name);
    let hashes = [field(input, "original"), field(input, "sha256")].map(digest);
    let mut hits = rows.iter().enumerate().filter(|(_, r)| {
        hashes
            .iter()
            .any(|h| !h.is_empty() && h.eq_ignore_ascii_case(field(r, "sha256")))
    });
    if let Some((index, _)) = hits.next() {
        return if hits.next().is_some() {
            Err(bad())
        } else {
            Ok(index)
        };
    }
    // A legacy name must be unique even before excluding already used rows.
    if !name.is_empty() {
        for exact in [true, false] {
            let mut named = rows.iter().enumerate().filter(|(_, r)| {
                let file = base(field(r, "file"));
                if exact {
                    file == name
                } else {
                    stem(file) == stem(name)
                }
            });
            if let Some((index, row)) = named.next() {
                if named.next().is_some()
                    || (!digest(field(row, "sha256")).is_empty()
                        && hashes.iter().any(|h| !h.is_empty()))
                {
                    return Err(bad());
                }
                return Ok(index);
            }
        }
    }
    Err(bad())
}

pub(crate) fn ordered(text: &str, meta: &Value) -> Result<String> {
    let inputs = meta.get("inputs").map(Value::arr).unwrap_or_default();
    if inputs.is_empty() {
        return Ok(text.to_owned());
    }
    let mut doc = parse(text.as_bytes())?;
    let bad = || Error::new("error.badSamples");
    if meta.get("files").and_then(Value::f64) != Some(inputs.len() as f64) {
        return Err(bad());
    }
    let Value::Obj(fields) = &mut doc else {
        return Err(bad());
    };
    let Some((_, Value::Arr(rows))) = fields.iter_mut().find(|(k, _)| k == "samples") else {
        return Err(bad());
    };
    if rows.len() != inputs.len() {
        return Err(bad());
    }
    // A malformed key is not an absent key. Never downgrade it to a name.
    for item in rows.iter().chain(inputs) {
        if item
            .get("sha256")
            .is_some_and(|v| !v.is_null() && v.str().is_none())
        {
            return Err(bad());
        }
    }
    let mut taken = vec![false; rows.len()];
    let mut order = Vec::with_capacity(rows.len());
    for input in inputs {
        let i = match target(rows, input) {
            Ok(i) => i,
            Err(error) => {
                // Identical source bytes can legitimately recur in a generated sheet.
                // Only the exact proposal carries no user metadata to misassign.
                let origin = mzlab_feat::store::origin_from_meta(meta);
                if text == mzlab_feat::samples::propose_json(&origin.inputs) {
                    return Ok(text.to_owned());
                }
                return Err(error);
            }
        };
        if std::mem::replace(&mut taken[i], true) {
            return Err(bad().with("file", field(input, "name")));
        }
        order.push(i);
    }
    if order.iter().copied().eq(0..rows.len()) {
        return Ok(text.to_owned());
    }
    let mut old = std::mem::take(rows);
    *rows = order
        .into_iter()
        .map(|i| std::mem::replace(&mut old[i], Value::Null))
        .collect();
    let mut out = Out::default();
    write_value(&mut out, &doc);
    Ok(out.0)
}

#[cfg(test)]
#[path = "sample_keys_tests.rs"]
mod tests;
