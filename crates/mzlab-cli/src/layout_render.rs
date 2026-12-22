//! `mzlab-cli layout render LAYOUT DATA... --out DIR`: each panel of a saved layout (`layout/1`), for each data file, as a CSV made by the routes the page's panel exports call
//! (`trace chrom`, `trace xic`, `spectrum get`); a panel with no CSV route (the map) or with no range to cut is listed as skipped. Nothing is computed here: only the choice of route.

use mzlab_core::error::Error;
use mzlab_core::json::{self, Value};
use mzlab_core::jsonb::{int, text, write, Obj};
use std::path::{Path, PathBuf};

use crate::Outcome;

pub const HELP: &str = "mzlab-cli layout render: write the panels of a saved layout as CSV, for each data file.

usage: mzlab-cli layout render LAYOUT.json DATA... --out DIR [--dry-run] [--json]

  LAYOUT      a layout file (JSON, schema layout/1)
  DATA        one or more data files
  --out DIR   the folder to write: one folder per data file with one CSV per panel (NN-type.csv), and render.json
  --dry-run   write nothing: say which panel would give which file, and which would be skipped
  --json      accepted for scripts: the output is always JSON

layout_render/1 (on stdout and in DIR/render.json): {ok, name, out, dry_run, panels[{panel, type, file, path, skipped, reason}]}. path is relative to DIR.
A panel a file cannot show is skipped with the reason of `layout check --data` (no_trace, no_mrm, no_spectra, no_full_scan); a panel with no range (spec: no rt_range), no m/z (xic), a tolerance that is not a number, or no CSV route (map) is skipped as no_range, no_mz, bad_tol, no_csv_route. A skipped panel is never an error.
The CSV is the one of `trace chrom --whole`, `trace xic` and `spectrum get`, the same bytes as the export of that panel in the page.
progress on stderr. exit codes: 0 ok, 1 the layout has problems (nothing is written), 2 usage, 3 not a layout/1 document, 4 a file is unreadable, 6 --out not writable; a route that fails stops the run with its own code and message";

/// A number written as text ("0.4", "0,4"), kept as the user typed it for the command line.
fn number(s: &str) -> Option<&str> {
    let s = s.trim();
    s.replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())?;
    Some(s)
}

/// The tolerance flag of a panel's tolerance text: "0.4" and "0.4 Da" are Da, "10 ppm" is ppm.
fn tolerance(t: &str) -> Option<(&'static str, String)> {
    let t = t.trim();
    let low = t.to_ascii_lowercase();
    let (flag, n) = match low.strip_suffix("ppm") {
        Some(n) => ("--ppm", n.trim()),
        None => ("--da", low.strip_suffix("da").unwrap_or(&low).trim()),
    };
    number(n).map(|n| (flag, n.replace(',', ".")))
}

fn range(p: &Value, key: &str) -> Option<String> {
    let a = p.get(key)?.arr();
    Some(format!(
        "{},{}",
        number(a.first()?.str()?)?,
        number(a.get(1)?.str()?)?
    ))
}

/// The trace of a chromatogram panel: its own id, else the first channel that suits the panel type.
fn trace_id(p: &Value, channels: &[Value]) -> Option<String> {
    let own = p
        .get("trace")
        .and_then(Value::str)
        .filter(|t| !t.is_empty());
    own.map(str::to_string).or_else(|| {
        let want = |c: &&Value| match p.get("type").and_then(Value::str) {
            Some("mrm") => matches!(c.get("family").and_then(Value::str), Some("srm" | "sim")),
            _ => true,
        };
        channels
            .iter()
            .find(want)
            .and_then(|c| c.get("id").and_then(Value::str))
            .map(str::to_string)
    })
}

/// The arguments of the route a panel uses, `Err(reason)` when it has none.
fn route(
    p: &Value,
    file: &Path,
    channels: &[Value],
) -> std::result::Result<Vec<String>, &'static str> {
    let f = file.display().to_string();
    let rt = range(p, "rt_range");
    let mut a: Vec<String> = Vec::new();
    let mut add = |x: &[&str]| a.extend(x.iter().map(|s| s.to_string()));
    match p.get("type").and_then(Value::str).unwrap_or("") {
        "chrom" | "mrm" => {
            let id = trace_id(p, channels);
            add(&[
                "trace",
                "chrom",
                &f,
                "--id",
                &id.ok_or("no_trace")?,
                "--whole",
                "--format",
                "csv",
            ]);
            if let Some(r) = &rt {
                add(&["--rt", r]);
            }
        }
        "xic" => {
            let mz: Vec<&str> = p
                .get("mz")
                .and_then(Value::str)
                .unwrap_or("")
                .split([' ', ',', ';'])
                .filter_map(|t| number(t))
                .collect();
            if mz.is_empty() {
                return Err("no_mz");
            }
            let (flag, n) =
                tolerance(p.get("tol").and_then(Value::str).unwrap_or("")).ok_or("bad_tol")?;
            add(&[
                "trace",
                "xic",
                &f,
                "--mz",
                &mz.join(","),
                flag,
                &n,
                "--format",
                "csv",
            ]);
            if let Some(r) = &rt {
                add(&["--rt", r]);
            }
        }
        "spec" => {
            add(&[
                "spectrum",
                "get",
                &f,
                "--rt",
                &rt.ok_or("no_range")?,
                "--format",
                "csv",
            ]);
            if let Some(l) = p.get("level").and_then(Value::f64) {
                add(&["--ms-level", &format!("{l}")]);
            }
        }
        _ => return Err("no_csv_route"),
    }
    Ok(a)
}

fn row(i: usize, kind: &str, file: &str, path: &str, why: &str) -> Value {
    Obj::new()
        .put("panel", int(i as i64))
        .put("type", text(kind))
        .put("file", text(file))
        .put("path", text(path))
        .put("skipped", Value::Bool(!why.is_empty()))
        .put("reason", text(why))
        .done()
}

/// A folder name for a data file that no earlier file took.
fn folder(file: &Path, taken: &mut Vec<String>) -> String {
    let stem = file
        .file_stem()
        .map_or_else(|| "file".into(), |s| s.to_string_lossy().into_owned());
    let mut n = stem.clone();
    let mut k = 1;
    while taken.contains(&n) {
        k += 1;
        n = format!("{stem}-{k}");
    }
    taken.push(n.clone());
    n
}

struct Job {
    layout: PathBuf,
    data: Vec<PathBuf>,
    out: Option<PathBuf>,
    dry: bool,
}

fn parse(args: Vec<String>) -> std::result::Result<Option<Job>, String> {
    let (mut pos, mut out, mut dry) = (Vec::new(), None, false);
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Ok(None),
            "--json" => {}
            "--dry-run" => dry = true,
            "--out" => out = Some(PathBuf::from(it.next().ok_or("--out needs a folder")?)),
            o if o.starts_with('-') => return Err(format!("unknown option {o}")),
            _ => pos.push(PathBuf::from(a)),
        }
    }
    if pos.len() < 2 {
        return Err("layout render needs a layout file and at least one data file".into());
    }
    if out.is_none() && !dry {
        return Err("layout render needs --out DIR (or --dry-run)".into());
    }
    let layout = pos.remove(0);
    Ok(Some(Job {
        layout,
        data: pos,
        out,
        dry,
    }))
}

/// Why a render stopped: an engine error, or the failed outcome of one of the routes (its code and its text are kept).
enum Stop {
    Engine(Error),
    Route(Outcome),
}

impl From<Error> for Stop {
    fn from(e: Error) -> Self {
        Stop::Engine(e)
    }
}

fn render(j: &Job) -> std::result::Result<(String, bool), Stop> {
    let bytes = std::fs::read(&j.layout)
        .map_err(|_| Error::new("err.cli.file").with("path", j.layout.display()))?;
    let layout = json::parse(&bytes)
        .map_err(|_| Error::new("err.layout.notLayout").with("detail", "not JSON"))?;
    // the layout is judged before any data file is read: a bad layout is exit 1 or 3 whatever the files are
    let ok = mzlab_core::viewlayout::check_files(&bytes, &[])?.1;
    let mut files = Vec::new();
    for d in j.data.iter().filter(|_| ok) {
        let ch = crate::channels_cmd::first_sample_json(d)
            .map_err(|_| Error::new("err.cli.file").with("path", d.display()))?;
        files.push((
            d.file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
            ch,
        ));
    }
    let doc = mzlab_core::viewlayout::check_files(&bytes, &files)?.0;
    let name = layout
        .get("name")
        .and_then(Value::str)
        .unwrap_or("")
        .to_string();
    let mut rows = Vec::new();
    if ok {
        let check = json::parse(doc.as_bytes())?;
        let (mut taken, panels) = (Vec::new(), layout.get("panels").map_or(&[][..], Value::arr));
        for (f, path) in j.data.iter().enumerate() {
            let dir = folder(path, &mut taken);
            let ch = json::parse(files[f].1.as_bytes()).ok();
            let list = ch
                .as_ref()
                .and_then(|c| c.get("channels"))
                .map_or(&[][..], Value::arr);
            let verdict = check.get("files").map_or(&[][..], Value::arr)[f]
                .get("panels")
                .map_or(&[][..], Value::arr);
            for (i, p) in panels.iter().enumerate() {
                let kind = p.get("type").and_then(Value::str).unwrap_or("");
                let skip = verdict[i].get("reason").and_then(Value::str).unwrap_or("");
                let rel = format!("{dir}/{:02}-{kind}.csv", i + 1);
                let made = if skip.is_empty() {
                    route(p, path, list)
                } else {
                    Err(skip_static(skip))
                };
                match made {
                    Err(why) => rows.push(row(i, kind, &files[f].0, "", why)),
                    Ok(args) => {
                        eprintln!("panel {} of {}: {rel}", i + 1, files[f].0);
                        if let (false, Some(out)) = (j.dry, &j.out) {
                            write_csv(&args, &out.join(&rel))?;
                        }
                        rows.push(row(i, kind, &files[f].0, &rel, ""));
                    }
                }
            }
        }
    }
    let out = j
        .out
        .as_ref()
        .map_or(String::new(), |o| o.display().to_string());
    let doc = Obj::new()
        .put("schema", text("layout_render/1"))
        .put("ok", Value::Bool(ok))
        .put("name", text(&name))
        .put("out", text(&out))
        .put("dry_run", Value::Bool(j.dry))
        .put("panels", Value::Arr(rows))
        .done();
    Ok((write(&doc), ok))
}

/// The stable reasons of `layout check --data` as static text.
fn skip_static(s: &str) -> &'static str {
    match s {
        "no_mrm" => "no_mrm",
        "no_spectra" => "no_spectra",
        "no_full_scan" => "no_full_scan",
        _ => "no_trace",
    }
}

fn write_csv(args: &[String], to: &Path) -> std::result::Result<(), Stop> {
    let o = crate::execute(args);
    if o.code != 0 {
        return Err(Stop::Route(o));
    }
    let out = |e: std::io::Error| {
        Error::new("err.cli.out")
            .with("path", to.display())
            .with("detail", e)
    };
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d).map_err(out)?;
    }
    crate::emit::save(to, &o.stdout)?;
    Ok(())
}

pub fn run(args: Vec<String>) -> Outcome {
    let j = match parse(args) {
        Ok(Some(j)) => j,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    match render(&j) {
        Ok((t, ok)) => {
            let t = t + "\n";
            if let (false, Some(out)) = (j.dry, &j.out)
                && let Err(e) = std::fs::create_dir_all(out)
                    .and_then(|_| crate::emit::write_whole(&out.join("render.json"), t.as_bytes()))
            {
                return Outcome::fail_error(
                    &Error::new("err.cli.out")
                        .with("path", out.join("render.json").display())
                        .with("detail", e),
                );
            }
            let mut o = Outcome::ok(t.into_bytes());
            if !ok {
                o.code = crate::exit::DATA;
                o.stderr = "the layout has problems: see `layout check`\n".into();
            }
            o
        }
        Err(Stop::Engine(e)) => Outcome::fail_error(&e),
        Err(Stop::Route(o)) => o,
    }
}

#[cfg(test)]
#[path = "layout_render_tests.rs"]
mod tests;
