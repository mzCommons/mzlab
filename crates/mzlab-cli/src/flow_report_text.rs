//! `mzlab-cli flow report RUNDIR --facts` and `--check TEXT.md`: what a methods text of the run may state, and the numbers of a text the run does not have
//! (`methods-check/1`). The engine is `mzlab_feat::methods::check`, the same of the site and of the app.

use std::path::Path;

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};
use mzlab_feat::methods::check;

use super::flow_report_libraries::HELP;
use crate::{extract, Outcome};

fn read(path: &str) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| crate::error_text::file_error(path, &e))
}

/// The answer and, for a text with a number of its own, the failure.
fn answer(p: &extract::Parsed, dir: &str) -> Result<(String, Option<Error>)> {
    let run = crate::flow_report::report(Path::new(dir))?;
    let samples = p.get("--samples").map(read).transpose()?;
    let Some(text) = p.get("--check") else {
        return Ok((check::facts(run.as_bytes(), samples.as_deref())?, None));
    };
    let text = String::from_utf8_lossy(&read(text)?).into_owned();
    let doc = check::check(run.as_bytes(), samples.as_deref(), &text)?;
    let v = parse(doc.as_bytes())?;
    let first = v.get("unknown").and_then(|u| u.at(0)?.get("value")?.str());
    let count = v.get("unknown_total").and_then(Value::f64).unwrap_or(0.0);
    let refused = first.map(|f| {
        Error::new("err.methods.numbers")
            .with("count", count)
            .with("first", f)
    });
    Ok((doc + "\n", refused))
}

pub fn run(args: Vec<String>) -> Outcome {
    let valued = ["--check", "--samples", "--out"];
    let p = match extract::parse(args, &valued, &["--facts"]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let ([dir], true) = (&p.pos[..], p.flag("--facts") != p.get("--check").is_some()) else {
        return Outcome::fail("flow report takes one run folder and --facts or --check TEXT");
    };
    match answer(&p, dir) {
        Ok((text, refused)) => {
            let o = crate::emit(text, &p.out());
            match refused {
                Some(e) if o.code == 0 => Outcome {
                    code: crate::exit::INTEGRITY,
                    stdout: o.stdout,
                    ..Outcome::fail_error(&e)
                },
                _ => o,
            }
        }
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "flow_report_text_tests.rs"]
mod tests;
