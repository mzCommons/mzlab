//! The trace of the `peak` commands: a table of two columns (RT in min, intensity) with an optional header. The columns are separated by a semicolon, a
//! tab, a comma or spaces. With any separator but the comma a number may have a decimal comma, as a spreadsheet writes it in many countries.

/// A number that is not `nan` and not infinite.
pub(crate) fn finite(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|x| x.is_finite())
}

/// A number whose decimal sign may be a comma. `nan` and `inf` pass: the caller refuses them by name.
fn decimal(s: &str) -> Option<f64> {
    let s = s.trim();
    let digit = |c: char| c.is_ascii_digit();
    match s.split_once(',') {
        Some((a, b)) if a.ends_with(digit) && b.starts_with(digit) && !s.contains('.') => {
            format!("{a}.{b}").parse().ok()
        }
        Some(_) => None,
        None => s.parse().ok(),
    }
}

fn first_two(mut f: impl Iterator<Item = Option<f64>>) -> Option<(f64, f64)> {
    Some((f.next()??, f.next()??))
}

/// The time and the intensity of a line; `None` when its first two columns are not numbers.
fn row(line: &str) -> Option<(f64, f64)> {
    let line = line.trim_matches([' ', '\u{feff}']);
    for sep in [';', '\t'] {
        if line.contains(sep) {
            return first_two(line.split(sep).map(decimal));
        }
    }
    let words = || line.split_whitespace();
    // `0,5 40` has decimal commas; `0.5, 40` has comma separators
    let spaced = words().count() > 1 && words().all(|w| decimal(w).is_some());
    if spaced || !line.contains(',') {
        return first_two(words().map(decimal));
    }
    first_two(line.split(',').map(|s| s.trim().parse().ok()))
}

/// The times and the intensities of `src` (`-` = the standard input), in the order of time.
pub(crate) fn trace(src: &str) -> Result<(Vec<f64>, Vec<f64>), String> {
    let text = crate::emit::text_in(src)?;
    let (mut x, mut y) = (Vec::new(), Vec::new());
    let mut left_out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let Some((a, b)) = row(line) else {
            // a header or a comment is no row of the trace
            if !x.is_empty() && !line.trim().is_empty() && !line.starts_with('#') {
                left_out.push(i + 1);
            }
            continue;
        };
        // "nan" and "inf" parse as numbers: a damaged trace, as for the readers, never a NaN printed into the JSON
        if !a.is_finite() || !b.is_finite() {
            return Err(format!("{src}: line {} is not finite ({a}, {b})", i + 1));
        }
        x.push(a);
        y.push(b);
    }
    if x.is_empty() {
        return Err(format!("{src}: no numeric rows"));
    }
    if let Some(first) = left_out.first() {
        crate::said::say(&format!(
            "note: {src}: {} lines without two numbers are left out, the first is line {first}",
            left_out.len()
        ));
    }
    // the integrals and the search of a boundary need times in order: a table exported in another order is sorted, and the user is told
    if x.windows(2).any(|w| w[1] < w[0]) {
        let mut k: Vec<usize> = (0..x.len()).collect();
        k.sort_by(|&a, &b| x[a].total_cmp(&x[b]));
        (x, y) = k.iter().map(|&i| (x[i], y[i])).unzip();
        crate::said::say(&format!(
            "note: {src}: the times are not in order, rows sorted by time"
        ));
    }
    Ok((x, y))
}

#[cfg(test)]
#[path = "trace_table_tests.rs"]
mod tests;
