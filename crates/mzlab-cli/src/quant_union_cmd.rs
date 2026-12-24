//! `mzlab-cli quant union`: the feature tables of several series (the CSV of `mzlab-cli features`, one per series) joined into ONE target list for
//! `quant targets` (`mzlab_core::series_union::route`, the same bytes as the app route `lr_union` and the site's `.wasm`). The target list is the
//! standard output (or `union/1` with `--json`); merges, conflicts, drops and every automatic choice are in the document and, one line each, on stderr.

use std::path::PathBuf;

use mzlab_core::error::Error;
use mzlab_core::json::{parse, Out, Value};

use crate::samples_import::say;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli quant union: the feature tables of several series joined into one target list for `quant targets`.

usage: mzlab-cli quant union TABLE.csv... [--da D] [--rt-tol MIN] [--rt-warp off|piecewise] [--rt-gap MIN] [--min-series N] [--pad MIN]
                             [--polarity +|-] [--origin on|off] [--states LIST] [--blanks TABLE.mzfeat --samples FILE] [--set NAME=VALUE...]
                             [--json] [--out PATH]

  TABLE.csv        one feature table per series (the CSV of `mzlab-cli features`): columns id, mz, rt and, if there, rt_range:min and rt_range:max
                   (`rt_min`, `rt_max`), polarity; the sample columns are not read. The first table is the reference of the RT frame; run it once per polarity
  --da D           m/z agreement of two rows of one target, Da, 0.001 to 5 (default 0.5)
  --rt-tol MIN     RT agreement after the map, min, 0.001 to 5 (default 0.1)
  --rt-warp M      off (default) or piecewise: a map of every other series onto the first from the rows both hold (anchors: mutual nearest rows
                   within --da and --rt-gap); fewer than 3 anchors: no map, logged
  --rt-gap MIN     widest RT gap of an anchor pair, min (default 0.5)
  --min-series N   a target seen in fewer series is listed as dropped and not written (default 1: every row is kept)
  --pad MIN        minutes added on both sides of every window (default 0)
  --polarity P     the polarity of rows that have none of their own: + or - (default or `any`: every scan)
  --origin on|off  on adds an `origin` column (the series that hold the target, joined by `+`) to the list and `origin` and `origins` to --json (default off:
                   the bytes of a run without it do not change)
  --states LIST    for an aligned table (datafile:<F>:feature_state columns): each file is a series of the rows in these states, default detected,filled
                   (words detected, filled, targeted, estimated); logged in `choices`
  --blanks TABLE   a feature table (.mzfeat) holding blank files, with --samples (its samples/1): the list gains the columns contaminant (yes, no,
                   unknown), blank_fold, blank_value and rule of the inclusion list (`flow steps export.inclusion`); no row is removed
  --set NAME=VALUE any of the parameters above by its name (da, rt_tol, rt_warp, rt_gap, min_series, pad, polarity, origin, states), and blank_fold
                   (default 3: contaminant=yes under that best sample / mean blank area) and blank_tol (ppm, negative = Da, default 0 = 10 ppm or 0.5 Da)
  --json           union/1 on stdout: params, counts, series (with the RT map), targets with the rows each came from, conflicts, dropped, choices, csv
                   (with --blanks also flagged_csv, the list with the contaminant columns)
  --out PATH       write the output there instead of the standard output

Output: CSV id,mz,rt_min,rt_max,polarity,role (ids U0001..., sorted by polarity, m/z, RT), the table `quant targets --targets` reads. Rows of one series are never merged; two
targets that stay within --da and --rt-tol are a conflict: both kept and listed. The window of a target covers the window of each of its rows in its own series (a row without
one: RT +- --rt-tol), then --pad. Stderr: one line per conflict, drop and automatic choice. Nothing is refused for a finding.
Exit codes: 0 ok; 2 usage (bad option or parameter value); 3 a table that cannot be used (the row and the field are named); 4 a file missing or unreadable; 6 --out cannot be written;
--blanks: 3 a table or samples file that cannot be used.";

/// The flags that are parameters: flag, parameter name.
const PARAMS: [(&str, &str); 9] = [
    ("--da", "da"),
    ("--rt-tol", "rt_tol"),
    ("--rt-warp", "rt_warp"),
    ("--rt-gap", "rt_gap"),
    ("--min-series", "min_series"),
    ("--pad", "pad"),
    ("--polarity", "polarity"),
    ("--origin", "origin"),
    ("--states", "states"),
];

fn usage(msg: &str) -> Outcome {
    Outcome::fail_error(&Error::new("err.cli.usage").with("message", msg))
}

fn read(path: &str) -> Result<String, Outcome> {
    crate::samples_import::table_text::read_text(path)
        .map_err(|e| Outcome::fail_error(&crate::error_text::unread(path, &e)))
}

fn read_bytes(path: &str) -> Result<Vec<u8>, Outcome> {
    std::fs::read(path).map_err(|e| Outcome::fail_error(&crate::error_text::unread(path, &e)))
}

fn request(paths: &[String], params: &[(String, String)]) -> Result<String, Outcome> {
    let mut o = Out::default();
    o.raw("{\"tables\":[");
    for (i, p) in paths.iter().enumerate() {
        let name = std::path::Path::new(p)
            .file_name()
            .map_or(p.clone(), |n| n.to_string_lossy().into_owned());
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"name\":")
            .str(&name)
            .raw(",\"text\":")
            .str(&read(p)?)
            .raw("}");
    }
    o.raw("],\"params\":{");
    for (i, (k, v)) in params.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(k).raw(":").str(v);
    }
    o.raw("}}");
    Ok(o.0)
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap_or("")
}

fn number(v: &Value, k: &str) -> String {
    v.get(k)
        .and_then(Value::f64)
        .map_or(String::new(), |n| n.to_string())
}

/// The stderr lines of a document: the summary, the conflicts, the drops, the automatic choices (texts: `err.cli.union.*` of `lang/en`).
fn lines(doc: &Value) -> String {
    let each = |k: &str| doc.get(k).map_or(&[][..], Value::arr);
    let counts = doc.get("counts").cloned().unwrap_or(Value::Null);
    let mut out = say(
        "err.cli.union.summary",
        &[
            ("rows", number(&counts, "rows_in")),
            ("series", each("series").len().to_string()),
            ("targets", number(&counts, "targets")),
            ("merged", number(&counts, "merged")),
        ],
    ) + "\n";
    for c in each("conflicts") {
        let vals = [
            ("a", text(c, "a").into()),
            ("b", text(c, "b").into()),
            ("dmz", number(c, "delta_mz")),
            ("drt", number(c, "delta_rt")),
        ];
        out += &(say("err.cli.union.conflict", &vals) + "\n");
    }
    for d in each("dropped") {
        let vals = [
            ("mz", number(d, "mz")),
            ("rt", number(d, "rt")),
            ("series", number(d, "series")),
        ];
        out += &(say("err.cli.union.dropped", &vals) + "\n");
    }
    for c in each("choices") {
        let rest: Vec<String> = c
            .entries()
            .iter()
            .filter(|(k, _)| k != "what" && k != "series")
            .map(|(k, v)| format!("{k}={}", v.str().map_or_else(|| number(c, k), String::from)))
            .collect();
        let vals = [
            ("what", text(c, "what").into()),
            ("series", text(c, "series").into()),
            ("detail", rest.join(" ")),
        ];
        out += &(say("err.cli.union.auto", &vals) + "\n");
    }
    out
}

/// The blank table, its samples, the fold and the tolerance of `--blanks` / `--samples` / `--set blank_fold|blank_tol`.
struct Blanks {
    table: Vec<u8>,
    samples: Vec<u8>,
    fold: f64,
    tol: f64,
}

impl Blanks {
    /// The list with the contaminant columns; a blank table or samples file that cannot be used is exit 3, like a feature table that cannot be used.
    fn flag(&self, csv: &str) -> Result<String, Outcome> {
        mzlab_feat::contaminant::flag_list(csv, &self.table, &self.samples, self.fold, self.tol)
            .map_err(|e| {
                let mut o = Outcome::fail_error(&e);
                o.code = 3;
                o
            })
    }
}

/// The contaminant check asked for, if any; `blank_fold` and `blank_tol` are the contaminant columns', not the join's, so they leave `params`.
fn blank_check(
    p: &crate::extract::Parsed,
    params: &mut Vec<(String, String)>,
) -> Result<Option<Blanks>, Outcome> {
    let num = |k: &str, d: f64| {
        params
            .iter()
            .rev()
            .find(|(n, _)| n == k)
            .map_or(Ok(d), |(_, v)| v.trim().parse::<f64>().map_err(|_| ()))
    };
    let (fold, tol) = match (
        num("blank_fold", mzlab_feat::contaminant::DEFAULT_FOLD),
        num("blank_tol", 0.0),
    ) {
        (Ok(f), Ok(t)) if f >= 1.0 => (f, t),
        _ => {
            return Err(usage(
                "blank_fold takes a number of at least 1 and blank_tol a number",
            ))
        }
    };
    params.retain(|(k, _)| !mzlab_feat::union::BLANK_PARAMS.contains(&k.as_str()));
    match (p.get("--blanks"), p.get("--samples")) {
        (None, None) => Ok(None),
        (Some(t), Some(s)) => Ok(Some(Blanks {
            table: read_bytes(t)?,
            samples: read_bytes(s)?,
            fold,
            tol,
        })),
        _ => Err(usage("--blanks and --samples go together")),
    }
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let mut valued: Vec<&str> = PARAMS.iter().map(|p| p.0).collect();
    valued.extend(["--set", "--out", "--blanks", "--samples"]);
    let p = match crate::extract::parse(args, &valued, &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    if p.pos.is_empty() {
        return usage("quant union needs at least one table: mzlab-cli quant union --help");
    }
    let mut params: Vec<(String, String)> = PARAMS
        .iter()
        .filter_map(|(f, k)| p.get(f).map(|v| (k.to_string(), v.to_string())))
        .collect();
    for s in p.all("--set") {
        let Some((k, v)) = s.split_once('=') else {
            return usage(&format!("--set takes NAME=VALUE, not {s}"));
        };
        params.push((k.trim().to_string(), v.to_string()));
    }
    let out: Option<PathBuf> = p.out();
    if let Some(o) = out.as_ref().map(|o| o.to_string_lossy().into_owned())
        && p.pos
            .iter()
            .any(|i| crate::samples_import::same_file(i, &o))
    {
        return usage(&format!(
            "--out {o} is also an input: an input is never overwritten"
        ));
    }
    let blanks = match blank_check(&p, &mut params) {
        Ok(b) => b,
        Err(o) => return o,
    };
    let doc = match request(&p.pos, &params)
        .and_then(|b| mzlab_core::series_union::route(&b).map_err(|e| Outcome::fail_error(&e)))
    {
        Ok(d) => d,
        Err(o) => return o,
    };
    let Ok(v) = parse(doc.as_bytes()) else {
        return usage("the union answered with a document that is not JSON");
    };
    let flagged = match blanks.map(|b| b.flag(text(&v, "csv"))) {
        None => None,
        Some(Ok(c)) => Some(c),
        Some(Err(o)) => return o,
    };
    let body = if json {
        let head = doc.trim_end().strip_suffix('}').unwrap_or(&doc);
        let extra = flagged.map_or(String::new(), |c| {
            let mut o = Out::default();
            o.raw(",\"flagged_csv\":").str(&c);
            o.0
        });
        format!("{head}{extra},{}}}\n", crate::citation::member())
    } else {
        flagged.unwrap_or_else(|| text(&v, "csv").to_string())
    };
    let mut done = crate::emit(body, &out);
    if done.code == 0 {
        done.stderr = lines(&v);
    }
    done
}
