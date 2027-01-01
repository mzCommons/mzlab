//! One check of the flags of a command line before the command reads it, driven by its usage line and its own `--help`: a flag that takes one
//! value may not be given twice (the last one used to win in silence). After it, a refused `--name=value` is answered with the form that works.

use crate::catalog::{usage_of, Flag};
use crate::cmd::Entry;
use crate::Outcome;

/// `Err` with the usage failure (exit 2) of the first flag written twice.
pub(crate) fn check(e: &Entry, args: &[String]) -> Result<(), Outcome> {
    // the command's own help is read only for a line where a word comes twice
    let mut words = args.iter().enumerate();
    if !words.any(|(i, a)| a.starts_with("--") && args[..i].contains(a)) {
        return Ok(());
    }
    let flags = all_flags(e);
    let valued = |name: &str| flags.iter().find(|f| f.name == name && f.kind != "bool");
    let mut seen: Vec<&str> = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let Some(f) = valued(a) else { continue };
        // the word after it is its value, whatever it looks like
        it.next();
        if f.repeat || f.kind == "set" {
            continue;
        }
        if seen.contains(&a.as_str()) {
            return Err(twice(e, a));
        }
        seen.push(a);
    }
    Ok(())
}

/// `o` with the hint of a `--name=value` the command refused, when `--name` is one of its flags.
pub(crate) fn equals_hint(e: &Entry, args: &[String], o: Outcome) -> Outcome {
    if o.code != crate::exit::USAGE || o.stderr.contains("\nhint: ") {
        return o;
    }
    let refused = args.iter().find_map(|a| {
        let (name, value) = a.split_once('=')?;
        let known = all_flags(e).iter().any(|f| f.name == name);
        (known && o.stderr.contains(a.as_str())).then_some((name, value))
    });
    match refused {
        Some((name, value)) => o.with_hint(&format!("write a space, not =: {name} {value}")),
        None => o,
    }
}

/// The flags of the table line and those that only the command's own `--help` names (`--polarity` of `flow auto`).
fn all_flags(e: &Entry) -> Vec<Flag> {
    crate::catalog::full::flags(e, &usage_of(e))
}

fn twice(e: &Entry, flag: &str) -> Outcome {
    let o = Outcome::fail(&format!("{flag} is given twice: it takes one value"));
    // the commands whose usage line shows a list in that one value
    let list = [
        format!("{flag} LIST"),
        format!("{flag} M[,M..]"),
        format!("{flag} N|LIST"),
    ];
    if list.iter().any(|l| e.help.contains(l.as_str())) {
        return o.with_hint(&format!("write the values in one list: {flag} A,B"));
    }
    o
}

#[cfg(test)]
#[path = "out_guard_flags_tests.rs"]
mod tests;
