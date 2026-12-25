//! `mzlab-cli table polpair`: the proof "same neutral mass in the other polarity" (`polpair/1`) of two high-resolution `.mzfeat` of the same files,
//! one per polarity. One engine, `mzlab_feat::polpair::cross_polarity`: the same bytes as the export `cross_polarity` of the `table` `.wasm` and the
//! app route `feat/polpair`. Not `table pair` (any two tables, adduct lists, `pair/1`): this one also asks for the same course along the series.

use crate::emit::{over_input, usage};

use crate::samples_import::say;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli table polpair: the rows of a positive and a negative feature table of the same files whose neutral masses agree, at about the same RT and with the same course along the series (polpair/1, the proof of the other polarity of the TP card).

usage: mzlab-cli table polpair POS.mzfeat NEG.mzfeat [--set NAME=VALUE...] [--json] [--out PATH]

  POS, NEG          the .mzfeat of the positive and of the negative run of the same files, in the same order (else exit 1, error.polpair.files)
  --set NAME=VALUE  ppm (of the neutral mass, default 5), rt_tol (min, default 0.15), trend (on|off, default on: keep a pair only when its course agrees),
                    min_r (Pearson r of the areas, default 0.8), min_common (files detected on both sides for r, default 4, at least 2)
  --json            accepted: the answer is always JSON
  --out PATH        write there instead of the standard output

Forms: [M+H]+ [M+Na]+ [M+NH4]+ against [M-H]- [M+FA-H]- [M+Cl]-. A row can have several pairs; ppm and d_rt are negative minus positive.
A pair is one proof more, never a verdict: nothing is merged or dropped from the tables. Tables at unit resolution give no pair.
Stderr: the rows, the pairs and the parameters used.
Exit codes: 0 ok (also with no pair); 1 the two tables are not of the same files; 2 usage (bad option or value, a file that is not a .mzfeat); 4 a table missing or unreadable; 6 --out cannot be written.";

const KEYS: [&str; 5] = ["ppm", "rt_tol", "trend", "min_r", "min_common"];

/// The value of one `--set`, as the JSON member the engine reads; `None` = refused.
fn member(k: &str, v: &str) -> Option<String> {
    if k == "trend" {
        return match v {
            "on" | "true" => Some("true".into()),
            "off" | "false" => Some("false".into()),
            _ => None,
        };
    }
    let x: f64 = v.parse().ok().filter(|x: &f64| x.is_finite())?;
    let ok = match k {
        "ppm" => x > 0.0,
        "rt_tol" => x >= 0.0,
        "min_r" => (-1.0..=1.0).contains(&x),
        _ => x >= 2.0 && x.fract() == 0.0,
    };
    ok.then(|| x.to_string())
}

/// Each parameter name with its value as JSON text.
type Values = Vec<(&'static str, String)>;

/// The parameters: the defaults of `PolParams`, replaced by each `--set`; all of them go to the engine (as its JSON text) and to stderr.
fn values(sets: &[&str]) -> Result<(Values, String), Outcome> {
    let mut vals: Vec<(&str, String)> = KEYS
        .iter()
        .zip(["5", "0.15", "true", "0.8", "4"])
        .map(|(k, v)| (*k, v.to_string()))
        .collect();
    for s in sets {
        let (k, v) = s.split_once('=').unwrap_or((s, ""));
        let Some(slot) = vals.iter_mut().find(|(n, _)| *n == k.trim()) else {
            return Err(usage(&format!(
                "--set {s}: the parameters are {}",
                KEYS.join(", ")
            )));
        };
        slot.1 = member(slot.0, v.trim()).ok_or_else(|| {
            usage(&format!(
                "--set {s}: not a value of {} (mzlab-cli table polpair --help)",
                slot.0
            ))
        })?;
    }
    let params = format!(
        "{{{}}}",
        vals.iter()
            .map(|(k, v)| format!("\"{k}\":{v}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    Ok((vals, params))
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    let p = match crate::extract::parse(args, &["--set", "--out"], &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    if p.pos.len() != 2 {
        return usage("table polpair needs two .mzfeat, the positive one first: mzlab-cli table polpair --help");
    }
    let (vals, params) = match values(&p.all("--set")) {
        Ok(v) => v,
        Err(o) => return o,
    };
    let out = p.out();
    if let Some(o) = over_input(&out, p.pos.iter().map(String::as_str)) {
        return o;
    }
    let read = |path: &str| {
        std::fs::read(path)
            .map_err(|e| Outcome::fail_error(&crate::error_text::file_error(path, &e)))
    };
    let (bp, bn) = match (read(&p.pos[0]), read(&p.pos[1])) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(o), _) | (_, Err(o)) => return o,
    };
    let doc = mzlab_feat::polpair::cross_polarity(
        &mut bp.clone(),
        bp.len() as u64,
        &mut bn.clone(),
        bn.len() as u64,
        &params,
    );
    let doc = match doc {
        Ok(d) => d,
        Err(e) => return Outcome::fail_error(&e),
    };
    let rows = |b: &[u8]| {
        mzlab_feat::store::read_meta_mz_rt(b)
            .map_or(String::new(), |(_, mz, _)| mz.len().to_string())
    };
    let mut done = crate::emit(format!("{doc}\n"), &out);
    let mut line = vec![
        ("pos", rows(&bp)),
        ("neg", rows(&bn)),
        ("pairs", doc.matches("\"row_pos\"").count().to_string()),
    ];
    line.extend(vals);
    done.stderr = say("err.cli.polpair.summary", &line) + "\n";
    done
}

#[cfg(test)]
#[path = "table_polpair_cmd_tests.rs"]
mod tests;
