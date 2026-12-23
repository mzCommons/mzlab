//! `mzlab-cli flow record RUNDIR --roles ROLES.json [--decisions FILE] [--out FILE]` and `flow verify FILE [--json]`: the `mzrun/2` record of a finished run, and
//! the check of its fingerprints (`mzlab_core::mzrun`, `docs/agenti/mzrun.md`). Exit 0 ok, 3 refused (no commit, a role that cannot be matched, a record
//! that does not match itself), 2 usage. Roles without a SHA-256 take it from the run's own inputs, named on stderr.

use std::path::Path;

use mzlab_core::json::{parse, Out, Value};
use mzlab_core::mzrun::{
    build, decisions, is_scan, results_digest, verify, Parts, ScanName, Verdict,
};
use mzlab_core::samples;

#[path = "flow_bp4nta.rs"]
pub(crate) mod bp4nta;

use crate::convert::Notice;
use crate::Outcome;

/// The full commit this binary was built from (`build.rs`: `MZLAB_COMMIT`, else git); None when the build knew neither.
pub(crate) fn build_commit() -> Option<&'static str> {
    Some(env!("MZLAB_CLI_COMMIT")).filter(|c| !c.is_empty())
}

/// A failure of a command: a usage mistake (exit 2) or a refusal the data caused (exit 3).
enum Fail {
    Output(mzlab_core::error::Error),
    Usage(String),
    Refused(String, String),
}

impl From<String> for Fail {
    fn from(m: String) -> Self {
        Fail::Usage(m)
    }
}

impl From<&str> for Fail {
    fn from(m: &str) -> Self {
        Fail::Usage(m.into())
    }
}

fn refused(e: mzlab_core::error::Error) -> Fail {
    let hint = if e.key == "err.mzrun.roleMissing" {
        "pass --roles with one entry (file, sha256 or the file name of the run input) for each scan input; the entries it has are in the error".to_string()
    } else {
        String::new()
    };
    Fail::Refused(e.to_string(), hint)
}

fn outcome(r: Result<Vec<u8>, Fail>, log: String) -> Outcome {
    let mut o = match r {
        Ok(out) => Outcome::ok(out),
        Err(Fail::Output(e)) => Outcome::fail_error(&e),
        Err(Fail::Usage(m)) => Outcome::fail(&m),
        Err(Fail::Refused(m, hint)) => Outcome {
            code: 3,
            ..Outcome::fail(&m)
        }
        .with_hint(&hint),
    };
    o.stderr = log + &o.stderr;
    o
}

fn read(p: &str) -> Result<Vec<u8>, String> {
    std::fs::read(Path::new(p)).map_err(|e| format!("{p}: {e}"))
}

/// The value of the option after `--name`, once.
fn opts(args: Vec<String>, names: &[&str]) -> Result<(Vec<String>, Vec<Option<String>>), String> {
    let (mut pos, mut got) = (Vec::new(), vec![None; names.len()]);
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match names.iter().position(|n| *n == a) {
            Some(i) => got[i] = Some(it.next().ok_or(format!("{a} needs a value"))?),
            None if a.starts_with("--") => return Err(format!("unknown option {a}")),
            None => pos.push(a),
        }
    }
    Ok((pos, got))
}

/// The names and the SHA-256 of the files the plan runs on (`scan` true: only those that take a role).
fn plan_inputs<'a>(plan: &'a Value, prov: &'a Value, scan: bool) -> Vec<(ScanName<'a>, &'a str)> {
    plan.get("inputs")
        .map_or(&[][..], Value::arr)
        .iter()
        .filter(|f| !scan || is_scan(f))
        .filter_map(|f| {
            let name = ScanName::of(f.get("name")?.str()?, prov);
            Some((name, f.get("sha256")?.str()?))
        })
        .collect()
}

/// Fills each role without a SHA-256 from the input of the run its name fits best (`ScanName::rank`: the name, its last path part, the name of a sample, the
/// container); each choice goes to `log`. A name that fits several different files is refused. One that fits none is refused, with the names the run has, only
/// when a scan input is then without a role: the roles of a whole series serve each of the runs `flow batch` made of it.
fn fill_roles(
    roles: &mut [samples::Sample],
    plan: &Value,
    prov: &Value,
    log: &mut String,
) -> Result<(), Fail> {
    let inputs = plan_inputs(plan, prov, false);
    let refuse = |key: &'static str, file: &str| {
        let names: Vec<&str> = inputs.iter().map(|(n, _)| n.alias).collect();
        let e = mzlab_core::error::Error::new(key)
            .with("file", file)
            .with("inputs", names.join(", "));
        Err(refused(e))
    };
    let mut lost = None;
    for r in roles.iter_mut().filter(|r| r.sha256.is_empty()) {
        let ranks = || inputs.iter().map(|(n, h)| (n.rank(&r.file), *h));
        let best = ranks().map(|(k, _)| k).max().unwrap_or(0);
        if best == 0 {
            lost.get_or_insert_with(|| r.file.clone());
            continue;
        }
        let mut hit: Vec<&str> = ranks().filter(|(k, _)| *k == best).map(|x| x.1).collect();
        hit.sort_unstable();
        hit.dedup();
        let [sha] = hit[..] else {
            return refuse("err.mzrun.roleSeveral", &r.file);
        };
        let note = Notice {
            key: "warn.mzrun.roleSha",
            params: vec![("file", r.file.clone()), ("sha256", sha.to_string())],
        };
        log.push_str(&crate::error_text::warning(&note));
        log.push('\n');
        r.sha256 = sha.to_string();
    }
    let has_role = |(name, sha): &(ScanName, &str)| {
        let mut same = roles.iter().filter(|r| r.sha256 == *sha);
        same.any(|r| !name.is_sample() || name.rank(&r.file) > 0)
    };
    match lost {
        Some(file) if !plan_inputs(plan, prov, true).iter().all(has_role) => {
            refuse("err.mzrun.roleNone", &file)
        }
        _ => Ok(()),
    }
}

/// `flow record`: reads `RUNDIR/plan.json` and `prov.json` and the roles; the text of the record to stdout or `--out`.
pub fn record(args: Vec<String>) -> Outcome {
    let mut log = String::new();
    let go = |log: &mut String| -> Result<Vec<u8>, Fail> {
        let (pos, got) = opts(args, &["--roles", "--out", "--decisions"])?;
        let [dir] = &pos[..] else {
            return Err("one run folder only".into());
        };
        let roles = got[0].as_deref().ok_or("--roles is needed")?;
        let e = |e: mzlab_core::error::Error| Fail::Usage(e.to_string());
        let prov = parse(&read(&format!("{dir}/prov.json"))?).map_err(e)?;
        let plan = parse(&read(&format!("{dir}/plan.json"))?).map_err(e)?;
        let mut roles = samples::from_json(&read(roles)?).map_err(e)?;
        fill_roles(&mut roles, &plan, &prov, log)?;
        let mut list = Vec::new();
        if let Some(p) = &got[2] {
            let text = String::from_utf8(read(p)?).map_err(|_| format!("{p}: not UTF-8"))?;
            let (d, skipped) = decisions(&text).map_err(refused)?;
            log.push_str(&format!(
                "decisions: {} taken from {p}, {skipped} other log lines left out\n",
                d.len()
            ));
            list = d;
        }
        let text = build(&Parts {
            plan: &plan,
            prov: &prov,
            roles: &roles,
            resources: Vec::new(),
            decisions: list,
            limits: Vec::new(),
        })
        .map_err(refused)?;
        match &got[1] {
            None => Ok(text.into_bytes()),
            Some(p) => crate::emit::save(std::path::Path::new(p), text.as_bytes())
                .map(|_| Vec::new())
                .map_err(Fail::Output),
        }
    };
    let r = go(&mut log);
    outcome(r, log)
}

/// The `digest` a saved `flowrun/1` states and the one its outputs give (`results_digest` over `instance.port` -> SHA-256, as `flow record` has them).
fn run_digest(v: &Value) -> (Option<&str>, String) {
    let mut made = Vec::new();
    for s in v.get("steps").map_or(&[][..], Value::arr) {
        let inst = s.get("instance").and_then(Value::str).unwrap_or("");
        for o in s.get("outputs").map_or(&[][..], Value::arr) {
            let field = |k| o.get(k).and_then(Value::str).unwrap_or("");
            made.push((
                format!("{inst}.{}", field("port")),
                field("sha256").to_string(),
            ));
        }
    }
    (v.get("digest").and_then(Value::str), results_digest(&made))
}

/// One file: an `mzrun/2` record (its fingerprints), a saved `flow run --json` (`flowrun/1`: its `digest`, `self_sha256` = SHA-256 of the file) or a `report.json` (`run-report/2`: its stated `digest`).
/// The digest of the outputs comes back with the verdict, recomputed.
fn one(file: &str) -> Result<(Verdict, String), String> {
    let bytes = read(file)?;
    let doc = parse(&bytes).ok();
    if let Some(v) = doc
        .as_ref()
        .filter(|v| v.get("schema").and_then(Value::str) == Some("flowrun/1"))
    {
        let (said, got) = run_digest(v);
        let problems = if said == Some(got.as_str()) {
            Vec::new()
        } else {
            vec!["digest".to_string()]
        };
        let self_sha256 = mzlab_core::budget::sha256_hex(&bytes);
        return Ok((
            Verdict {
                self_sha256,
                problems,
            },
            got,
        ));
    }
    if let Some(v) = doc
        .as_ref()
        .filter(|v| v.get("schema").and_then(Value::str) == Some("run-report/2"))
    {
        // a `report.json` keeps the digest of the run, not the outputs behind it: it is compared as stated
        let said = v.get("digest").and_then(Value::str).unwrap_or("");
        let ok = said.len() == 64 && said.bytes().all(|b| b.is_ascii_hexdigit());
        return Ok((
            Verdict {
                self_sha256: mzlab_core::budget::sha256_hex(&bytes),
                problems: if ok {
                    Vec::new()
                } else {
                    vec!["digest".to_string()]
                },
            },
            said.to_string(),
        ));
    }
    let verdict = verify(&bytes).map_err(|e| e.to_string())?;
    let ents: Vec<(String, String)> = doc
        .as_ref()
        .and_then(|v| v.get("results")?.get("entities"))
        .map_or(&[][..], Value::entries)
        .iter()
        .map(|(k, h)| (k.clone(), h.str().unwrap_or("").to_string()))
        .collect();
    Ok((verdict, results_digest(&ents)))
}

/// `flow verify FILE [OTHER] [--json]`: nothing when all matches; else one line per mismatch on stderr, exit 3. With OTHER (another record or
/// `flowrun/1`) its problems come as `other:NAME` and different output digests as `outputs_differ`. `--json` writes the `verify/1` document on stdout
/// instead (`{"schema":"verify/1","ok":..,"self_sha256":..,"digest":..,"problems":[..]}`), same exit codes.
pub fn check(args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let args: Vec<String> = args.into_iter().filter(|a| a != "--json").collect();
    let go = || -> Result<_, String> {
        let (pos, _) = opts(args, &[])?;
        let (file, other) = match &pos[..] {
            [f] => (f, None),
            [f, g] => (f, Some(g)),
            _ => return Err("one record, or two to compare".into()),
        };
        let (mut v, digest) = one(file)?;
        if let Some(g) = other {
            let (w, theirs) = one(g)?;
            v.problems
                .extend(w.problems.iter().map(|p| format!("other:{p}")));
            if theirs != digest {
                v.problems.push("outputs_differ".into());
            }
        }
        Ok((v, digest))
    };
    let (v, digest) = match go() {
        Err(m) => return Outcome::fail(&m),
        Ok(v) => v,
    };
    let code = if v.problems.is_empty() { 0 } else { 3 };
    if json {
        let mut o = Out::default();
        o.raw("{\"schema\":\"verify/1\",\"ok\":")
            .raw(if code == 0 { "true" } else { "false" });
        o.raw(",\"self_sha256\":")
            .str(&v.self_sha256)
            .raw(",\"digest\":")
            .str(&digest)
            .raw(",\"problems\":[");
        for (k, p) in v.problems.iter().enumerate() {
            if k > 0 {
                o.raw(",");
            }
            o.str(p);
        }
        o.raw("]}\n");
        return Outcome {
            code,
            stdout: o.0.into_bytes(),
            stderr: v.problems.iter().map(|p| format!("{p}\n")).collect(),
            error: None,
        };
    }
    Outcome {
        code,
        stdout: Vec::new(),
        stderr: v.problems.iter().map(|p| format!("{p}\n")).collect(),
        error: None,
    }
}

#[cfg(test)]
#[path = "flow_digest_tests.rs"]
mod digest_tests;
