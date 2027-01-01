//! A sweep: the same files run by Flow once for each combination of parameter values (`flow sweep`). The values the user wrote become trials, each one a list of
//! `--set` with a folder name that says them, and `work` counts how many steps the trials have in common. Nothing here reads a file or runs a step.

use std::collections::HashSet;

use super::{canonical, plan_order, value_text, Plan, Ref};
use crate::budget::sha256_hex;
use crate::json::{round, Value};
use crate::step::Step;

/// The word for "as the plan has it": the parameter is not set, so its default or its estimate from the files counts.
pub const AUTO: &str = "auto";
/// The trial that sets nothing.
pub const BASE: &str = "base";
/// The most values one range may write.
const RANGE_MAX: usize = 1000;
/// The longest name of a trial folder: past it the name is cut and ends with a digest.
const NAME_MAX: usize = 80;

/// A parameter (`det.min_height`) and the values to try, None for `auto`.
#[derive(Debug, Clone, PartialEq)]
pub struct Vary {
    pub param: String,
    pub values: Vec<Option<String>>,
}

/// One run of the sweep: its folder and the value of each parameter, in the order they were given.
#[derive(Debug, Clone, PartialEq)]
pub struct Trial {
    pub id: String,
    pub values: Vec<Option<String>>,
}

/// `A:B:STEP` written out, both ends included; None for a text that is not a range.
fn range(text: &str) -> Option<Result<Vec<String>, String>> {
    let parts: Vec<f64> = text
        .split(':')
        .map(|s| s.trim().parse().ok().filter(|v: &f64| v.is_finite()))
        .collect::<Option<_>>()?;
    let [a, b, step] = parts[..] else { return None };
    let steps = (b - a) / step;
    if step == 0.0 || steps < 0.0 {
        return Some(Err(format!("{text}: STEP does not lead from A to B")));
    }
    // a last value that rounding leaves a hair past B is B
    let n = (steps + 1e-9).floor();
    if n >= RANGE_MAX as f64 {
        return Some(Err(format!("{text}: more than {RANGE_MAX} values")));
    }
    // Suppress arithmetic noise without rounding a fine step or offset to zero.
    let decimals = |x: f64| x.to_string().split_once('.').map_or(0, |(_, d)| d.len());
    let places = 9.max(decimals(a)).max(decimals(step));
    let value = |k: usize| value_text(&Value::Num(round(a + step * k as f64, places)));
    Some(Ok((0..=n as usize).map(value).collect()))
}

/// `INSTANCE.NAME=V1,V2,V3`; `;` separates the values when one of them has a comma (a pair of numbers).
pub fn vary(text: &str) -> Result<Vary, String> {
    let bad =
        || format!("--vary {text}: expected INSTANCE.NAME=V1,V2,V3 or INSTANCE.NAME=A:B:STEP");
    let (param, list) = text.split_once('=').ok_or_else(bad)?;
    let whole = |s: &str| !s.is_empty();
    if !param
        .rsplit_once('.')
        .is_some_and(|(i, n)| whole(i) && whole(n))
    {
        return Err(bad());
    }
    let sep = if list.contains(';') { ';' } else { ',' };
    let mut values: Vec<Option<String>> = Vec::new();
    for word in list.split(sep).map(str::trim) {
        if word.is_empty() {
            return Err(bad());
        }
        let some = match range(word) {
            Some(r) => r.map_err(|m| format!("--vary {param}={m}"))?,
            None => vec![word.to_string()],
        };
        for v in some {
            let v = (v != AUTO).then_some(v);
            if !values.contains(&v) {
                values.push(v);
            }
        }
    }
    Ok(Vary {
        param: param.into(),
        values,
    })
}

/// The folder of the trial that sets `values`: the parameters it sets, `base` when it sets none. The name depends on nothing else, so a trial keeps its folder
/// when values are added later.
fn name(vary: &[Vary], values: &[Option<String>]) -> String {
    let set = vary
        .iter()
        .zip(values)
        .filter_map(|(p, v)| Some((p, v.as_ref()?)));
    let full: Vec<String> = set.map(|(p, v)| format!("{}={v}", p.param)).collect();
    if full.is_empty() {
        return BASE.into();
    }
    let full = full.join("_");
    let plain = |c: char| c.is_ascii_alphanumeric() || "._=+-,".contains(c);
    let clean: String = full
        .chars()
        .map(|c| if plain(c) { c } else { '-' })
        .collect();
    // two names that differ only by case are one folder on Windows and macOS; a point at the end is dropped by Windows
    let safe =
        clean == full && !full.ends_with('.') && !full.chars().any(|c| c.is_ascii_uppercase());
    if safe && full.len() <= NAME_MAX {
        return full;
    }
    let cut: String = clean.chars().take(NAME_MAX - 9).collect();
    format!("{cut}-{}", &sha256_hex(full.as_bytes())[..8])
}

/// The trials: every combination of the values (the last parameter changes first), or with `one_at_a_time` the plan as it is and then each value of each
/// parameter alone.
pub fn trials(vary: &[Vary], one_at_a_time: bool, max: usize) -> Result<Vec<Trial>, String> {
    if let Some(k) = (1..vary.len()).find(|&k| vary[..k].iter().any(|v| v.param == vary[k].param)) {
        return Err(format!("--vary {}: given twice", vary[k].param));
    }
    let count = if one_at_a_time {
        let set = vary.iter().flat_map(|v| &v.values);
        1 + set.filter(|v| v.is_some()).count()
    } else {
        vary.iter()
            .fold(1usize, |n, v| n.saturating_mul(v.values.len()))
    };
    if count > max {
        return Err(format!(
            "{count} trials, more than --max-trials {max}: give fewer values, --one-at-a-time, or a higher --max-trials"
        ));
    }
    let mut all: Vec<Vec<Option<String>>> = vec![vec![]];
    if one_at_a_time {
        all = vec![vec![None; vary.len()]];
        for (k, p) in vary.iter().enumerate() {
            for v in p.values.iter().filter(|v| v.is_some()) {
                let mut row = vec![None; vary.len()];
                row[k].clone_from(v);
                all.push(row);
            }
        }
    } else {
        for p in vary {
            let grown = all.iter().flat_map(|row| {
                p.values.iter().map(|v| {
                    let mut row = row.clone();
                    row.push(v.clone());
                    row
                })
            });
            all = grown.collect();
        }
    }
    Ok(all
        .into_iter()
        .map(|values| Trial {
            id: name(vary, &values),
            values,
        })
        .collect())
}

impl Trial {
    /// The `--set` lines of the trial.
    pub fn sets(&self, vary: &[Vary]) -> Vec<String> {
        let set = vary.iter().zip(&self.values);
        set.filter_map(|(p, v)| Some(format!("{}={}", p.param, v.as_ref()?)))
            .collect()
    }
}

/// How many steps the `plans` (each with its group) have and how many of them are different: a step of the same group with the parameters and the inputs of
/// another one, back to the files, is the same.
pub fn work<'a>(
    plans: impl IntoIterator<Item = (&'a str, &'a Plan)>,
    reg: &[Step],
) -> (usize, usize) {
    let (mut total, mut seen) = (0, HashSet::new());
    for (group, plan) in plans {
        let mut keys: Vec<(&str, String)> = Vec::new();
        for i in plan_order(plan).unwrap_or_default() {
            let s = &plan.steps[i];
            let step = reg
                .iter()
                .find(|x| x.id == s.step && x.version == s.version);
            let own = step.and_then(|x| canonical(s, x).ok());
            let own = own.map_or_else(String::new, |r| {
                let algorithm = r.algorithm.as_ref().map(|(id, v)| format!("{id}@{v}"));
                format!("{} {}", algorithm.unwrap_or_default(), r.run_sha256())
            });
            let mut text = format!("{group} {} {} {own}", s.step_ref(), s.id);
            for (port, refs) in &s.ins {
                for r in refs {
                    text += &match r {
                        Ref::File(name) => format!("\n{port} file {name}"),
                        Ref::Out {
                            instance,
                            port: from,
                        } => {
                            let key = keys.iter().find(|(id, _)| id == instance);
                            format!("\n{port} {from} {}", key.map_or("", |(_, k)| k))
                        }
                    };
                }
            }
            let key = sha256_hex(text.as_bytes());
            total += 1;
            seen.insert(key.clone());
            keys.push((&s.id, key));
        }
    }
    (total, seen.len())
}

#[cfg(test)]
#[path = "sweep_tests.rs"]
mod tests;
