//! The plan flow of the server: `plan_propose` (a plan written under `ROOT/plans/`, checked), `plan_review` (a dry run and a `review_id`, the SHA-256
//! of the plan and of every input), `plan_execute` (runs only a reviewed plan whose hash still matches), and `read_output` (what `--share` allows).

use std::path::{Path, PathBuf};

use mzlab_core::budget::{sha256_hex, sha256_hex_read};
use mzlab_core::error::Error;
use mzlab_core::json::{parse, Value};
use mzlab_core::jsonb::{text, write, Obj};

use super::log::LOG_FILE;
use super::paths::confine;
use super::share::{filter_rows, HEAD_ROWS, TABLES_CAP};
use super::tools::{
    bad, definition, object_schema, only_keys, run_argv, string_list, typed, Reply,
};
use super::Server;

/// Files `read_output` may return (derived results); raw spectra, mzML and vendor files are never among them.
const READABLE: &[&str] = &["csv", "tsv", "json", "jsonl", "txt", "md", "mztab"];

pub(crate) fn tools() -> Vec<Value> {
    let name = || typed("string", "plan name: letters, digits, . _ -");
    vec![
        definition(
            "plan_propose",
            "Save an mzflow/2 plan under ROOT/plans/NAME.json and check it (flowcheck/1). Nothing runs. Next: plan_review.",
            object_schema(
                vec![("name", name()), ("plan", typed("object", "the mzflow/2 plan"))],
                &["name", "plan"],
            ),
        ),
        definition(
            "plan_review",
            "Dry run of a saved plan on its inputs (flowdry/1) and a review_id, the SHA-256 of the plan and the inputs. Next: plan_execute.",
            object_schema(
                vec![
                    ("name", name()),
                    ("inputs", string_list("the data the plan reads: files or folders inside the root")),
                    ("sets", string_list("INSTANCE.NAME=VALUE parameters")),
                ],
                &["name"],
            ),
        ),
        definition(
            "plan_execute",
            "Run a reviewed plan (flowrun/1). Refused (err.mcp.review.stale) when the plan or an input changed since the review; nothing runs then.",
            object_schema(vec![("review_id", typed("string", "from plan_review"))], &["review_id"]),
        ),
        definition(
            "read_output",
            "Read a result file under the root (csv, tsv, json, jsonl, txt, md, mztab) at the sharing level the server was started with.",
            object_schema(
                vec![
                    ("path", typed("string", "a file inside the root")),
                    ("rows", typed("integer", "rows to return at the summary level (default 10, at most 200)")),
                ],
                &["path"],
            ),
        ),
    ]
}

fn field<'a>(args: &'a Value, key: &str) -> Result<&'a str, Error> {
    args.get(key)
        .and_then(|v| v.str())
        .ok_or_else(|| bad(&format!("{key} is a string")))
}

fn list(args: &Value, key: &str) -> Result<Vec<String>, Error> {
    let items = match args.get(key) {
        None | Some(Value::Null) => &[][..],
        Some(Value::Arr(a)) => a,
        Some(_) => return Err(bad(&format!("{key} is a list of strings"))),
    };
    items
        .iter()
        .map(|v| {
            v.str()
                .map(String::from)
                .ok_or_else(|| bad(&format!("{key} holds strings")))
        })
        .collect()
}

fn plan_name(args: &Value) -> Result<String, Error> {
    let n = field(args, "name")?;
    let ok = !n.is_empty()
        && n.len() <= 64
        && n.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if ok && !n.contains("..") {
        Ok(n.to_string())
    } else {
        Err(bad("name is letters, digits, . _ - (at most 64, no .. )"))
    }
}

fn missing(what: &Path) -> Error {
    crate::error_text::file_error(what.display(), "not found")
}

/// The files under `p` (itself when a file), sorted, with their SHA-256.
fn hashed(root: &Path, p: &Path, out: &mut Vec<(String, String)>) -> Result<(), Error> {
    // a symlink in an input folder may not lead out of the root
    if !p.canonicalize().is_ok_and(|r| r.starts_with(root)) {
        return Err(Error::new("err.mcp.path.outside").with("path", p.display()));
    }
    if p.is_dir() {
        let mut kids: Vec<PathBuf> = std::fs::read_dir(p)
            .map_err(|_| missing(p))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        kids.sort();
        if p == root {
            // the server writes these itself between a review and its run; the plan is hashed on its own
            kids.retain(|k| {
                ![LOG_FILE, "reviews", "plans"]
                    .iter()
                    .any(|n| *k == root.join(n))
            });
        }
        for k in kids {
            hashed(root, &k, out)?;
        }
        return Ok(());
    }
    let f = std::fs::File::open(p).map_err(|_| missing(p))?;
    let h = sha256_hex_read(f).map_err(|_| missing(p))?;
    out.push((p.to_string_lossy().into_owned(), h));
    Ok(())
}

/// The review id: SHA-256 of the plan bytes, the `--set` list and every input file by name and SHA-256.
fn fingerprint(
    root: &Path,
    plan: &Path,
    inputs: &[String],
    sets: &[String],
) -> Result<String, Error> {
    let bytes = std::fs::read(plan).map_err(|_| missing(plan))?;
    let mut m = format!("mzlab-mcp-review/1\nplan {}\n", sha256_hex(&bytes));
    for s in sets {
        m += &format!("set {s}\n");
    }
    let mut files = Vec::new();
    for i in inputs {
        hashed(root, Path::new(i), &mut files)?;
    }
    for (n, h) in files {
        m += &format!("in {n} {h}\n");
    }
    Ok(sha256_hex(m.as_bytes()))
}

fn strs(v: &[String]) -> Value {
    Value::Arr(v.iter().map(|s| text(s)).collect())
}

fn run_line(plan: &str, inputs: &[String], sets: &[String], out: &str, dry: bool) -> Vec<String> {
    let mut a: Vec<String> = ["flow", "run", plan].map(String::from).to_vec();
    for i in inputs {
        a.extend(["--in".to_string(), i.clone()]);
    }
    for s in sets {
        a.extend(["--set".to_string(), s.clone()]);
    }
    a.extend(["--out".to_string(), out.to_string(), "--json".to_string()]);
    if dry {
        a.push("--dry-run".into());
    }
    a
}

fn propose(server: &Server, args: &Value) -> Result<Reply, Error> {
    let name = plan_name(args)?;
    let plan = args
        .get("plan")
        .filter(|p| matches!(p, Value::Obj(_)))
        .ok_or_else(|| bad("plan is a JSON object"))?;
    let dir = server.root.join("plans");
    let file = dir.join(format!("{name}.json"));
    std::fs::create_dir_all(&dir)
        .and_then(|_| crate::emit::write_whole(&file, write(plan).as_bytes()))
        .map_err(|e| {
            Error::new("err.cli.out")
                .with("path", file.display())
                .with("detail", e)
        })?;
    let argv = ["flow", "check", &file.to_string_lossy(), "--json"].map(String::from);
    Ok(run_argv(server, &argv))
}

fn review(server: &Server, args: &Value) -> Result<Reply, Error> {
    let name = plan_name(args)?;
    let plan = server.root.join("plans").join(format!("{name}.json"));
    if !plan.is_file() {
        return Err(missing(&plan));
    }
    let mut inputs = Vec::new();
    for i in list(args, "inputs")? {
        let p = confine(&server.root, &i)?;
        if !p.exists() {
            return Err(missing(&p));
        }
        inputs.push(p.to_string_lossy().into_owned());
    }
    let sets = list(args, "sets")?;
    let out = server
        .root
        .join("runs")
        .join(&name)
        .to_string_lossy()
        .into_owned();
    let plan_s = plan.to_string_lossy().into_owned();
    let id = fingerprint(&server.root, &plan, &inputs, &sets)?;
    let mut reply = run_argv(server, &run_line(&plan_s, &inputs, &sets, &out, true));
    if reply.is_error {
        return Ok(reply);
    }
    let record = Obj::new()
        .put("plan", text(&plan_s))
        .put("inputs", strs(&inputs))
        .put("sets", strs(&sets))
        .put("out", text(&out))
        .done();
    let dir = server.root.join("reviews");
    let file = dir.join(format!("{id}.json"));
    std::fs::create_dir_all(&dir)
        .and_then(|_| crate::emit::write_whole(&file, write(&record).as_bytes()))
        .map_err(|e| {
            Error::new("err.cli.out")
                .with("path", file.display())
                .with("detail", e)
        })?;
    let dry = match parse(reply.text.as_bytes()) {
        Ok(_) => reply.text.clone(),
        Err(_) => write(&text(&reply.text)),
    };
    reply.text = format!("{{\"review_id\":\"{id}\",\"flowdry\":{dry}}}");
    reply.review_id = Some(id);
    Ok(reply)
}

fn execute(server: &Server, args: &Value) -> Result<Reply, Error> {
    let id = field(args, "review_id")?;
    let unknown = || Error::new("err.mcp.review.unknown").with("review_id", id);
    if id.len() != 64 || !id.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(unknown());
    }
    let file = server.root.join("reviews").join(format!("{id}.json"));
    let rec = std::fs::read(&file)
        .ok()
        .and_then(|b| parse(&b).ok())
        .ok_or_else(unknown)?;
    let get = |k: &str| rec.get(k).and_then(|v| v.str()).unwrap_or("").to_string();
    let many = |k: &str| -> Vec<String> {
        rec.get(k)
            .map(|a| a.arr())
            .unwrap_or(&[])
            .iter()
            .filter_map(|v| v.str().map(String::from))
            .collect()
    };
    let (plan, out, inputs, sets) = (get("plan"), get("out"), many("inputs"), many("sets"));
    // the record is the server's own, but a path in it is checked again before anything runs
    for p in std::iter::once(&plan)
        .chain(&inputs)
        .chain(std::iter::once(&out))
    {
        confine(&server.root, p)?;
    }
    let now = fingerprint(&server.root, Path::new(&plan), &inputs, &sets)?;
    if now != id {
        return Err(Error::new("err.mcp.review.stale").with("review_id", id));
    }
    Ok(run_argv(
        server,
        &run_line(&plan, &inputs, &sets, &out, false),
    ))
}

fn read_output(server: &Server, args: &Value) -> Result<Reply, Error> {
    let path = confine(&server.root, field(args, "path")?)?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !READABLE.contains(&ext.as_str()) {
        return Err(Error::new("err.mcp.read.kind").with("path", path.display()));
    }
    let meta = std::fs::metadata(&path).map_err(|_| missing(&path))?;
    if !meta.is_file() {
        return Err(missing(&path));
    }
    let rows = args
        .get("rows")
        .and_then(|r| r.f64())
        .map_or(HEAD_ROWS, |r| (r as usize).clamp(1, 200));
    let body = if meta.len() as usize > TABLES_CAP {
        // too large to hold: only its size and hash are given, and the head
        let mut head = vec![0u8; 64 * 1024];
        let n = std::io::Read::read(
            &mut std::fs::File::open(&path).map_err(|_| missing(&path))?,
            &mut head,
        )
        .map_err(|_| missing(&path))?;
        head.truncate(n);
        head
    } else {
        std::fs::read(&path).map_err(|_| missing(&path))?
    };
    Ok(Reply::ok(filter_rows(server.share, &body, rows)))
}

/// `tools/call` of the four tools of this file; `None` for any other name.
pub(crate) fn call(server: &mut Server, name: &str, args: &Value) -> Option<Reply> {
    let keys: &[&str] = match name {
        "plan_propose" => &["name", "plan"],
        "plan_review" => &["name", "inputs", "sets"],
        "plan_execute" => &["review_id"],
        "read_output" => &["path", "rows"],
        _ => return None,
    };
    let r = only_keys(args, keys, "").and_then(|()| match name {
        "plan_propose" => propose(server, args),
        "plan_review" => review(server, args),
        "plan_execute" => execute(server, args),
        _ => read_output(server, args),
    });
    Some(r.unwrap_or_else(|e| Reply::refused(&e, "see mzlab-cli mcp --list-tools")))
}
