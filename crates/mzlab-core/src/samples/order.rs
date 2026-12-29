//! Puts the files of a samples document (`samples/1`) in the order of the files of a table, matched by file name: the readers of the
//! roles pair the samples with the files by position, so every step that holds a table calls `order_like` first (`docs/agenti/samples.md`).

use super::json::bad;
use super::Sample;
use crate::error::Result;
use crate::json::{parse, write_value, Out, Value};
pub(super) use crate::runname::{base, stem};

/// Which sample (by index of `files`) each table name takes (`usize::MAX` = none) and which samples were taken: the exact names first, so that `S1` never
/// takes the place of `S1.5`, then the names without the extensions of `runname::EXT`.
pub(super) fn pair(files: &[String], names: &[String]) -> (Vec<usize>, Vec<bool>) {
    let mut used = vec![false; files.len()];
    let mut pick = vec![usize::MAX; names.len()];
    for exact in [true, false] {
        for (i, n) in names.iter().enumerate() {
            if pick[i] != usize::MAX {
                continue;
            }
            let n = base(n);
            let hit = (0..files.len()).find(|&k| {
                !used[k]
                    && if exact {
                        files[k] == n
                    } else {
                        stem(&files[k]) == stem(n)
                    }
            });
            if let Some(k) = hit {
                used[k] = true;
                pick[i] = k;
            }
        }
    }
    (pick, used)
}

/// `text` with its files in the order of `names` (the files of the table, with or without folders and the extensions of `runname::EXT`); the other fields are kept.
/// The same text when the order is already that one, or when `names` is empty or has an empty name (a table that does not record its files).
/// A name with no sample, or a sample naming no file of the table, is `error.badSamples` with the name in `file`.
pub fn order_like(text: &str, names: &[String]) -> Result<String> {
    if names.is_empty() || names.iter().any(|n| base(n).is_empty()) {
        return Ok(text.to_string());
    }
    let mut doc = parse(text.as_bytes())?;
    let Value::Obj(fields) = &mut doc else {
        return Err(bad());
    };
    let Some((_, Value::Arr(rows))) = fields.iter_mut().find(|(k, _)| k == "samples") else {
        return Err(bad());
    };
    let file = |v: &Value| base(v.get("file").and_then(|x| x.str()).unwrap_or("")).to_string();
    let files: Vec<String> = rows.iter().map(file).collect();
    let (pick, used) = pair(&files, names);
    if let Some(i) = pick.iter().position(|&k| k == usize::MAX) {
        return Err(bad().with("file", base(&names[i])));
    }
    if let Some(k) = used.iter().position(|u| !u) {
        return Err(bad().with("file", &files[k]));
    }
    if pick.iter().enumerate().all(|(i, &k)| i == k) {
        return Ok(text.to_string());
    }
    let mut old = std::mem::take(rows);
    *rows = pick
        .iter()
        .map(|&k| std::mem::replace(&mut old[k], Value::Null))
        .collect();
    let mut o = Out::default();
    write_value(&mut o, &doc);
    Ok(o.0)
}

impl Sample {
    /// Whether every file has a place of its own in the run: 0 is a place nobody knows.
    pub fn in_run_order(list: &[Sample]) -> bool {
        let mut places: Vec<u32> = list.iter().map(|s| s.order).collect();
        crate::sortc::slice_ord(&mut places);
        places.first().is_some_and(|p| *p > 0) && places.windows(2).all(|w| w[0] != w[1])
    }
}
