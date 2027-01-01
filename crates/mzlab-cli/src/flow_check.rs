//! `mzlab-cli flow check`: is a plan valid? It reads the plan and checks it as `flow run` does, without looking for the input files;
//! the answers (`flowcheck/1`, the error forms) are those of `flow_json.rs`.

use mzlab_core::error::Error;
use mzlab_core::flow::{parse, Plan};
use mzlab_core::step::Step;

use super::{check_json, fail, invalid, Style};
use crate::flow::steps;
use crate::flow_run::{apply_set, prepare};
use crate::Outcome;

const CHECK_HELP: &str = "mzlab-cli flow check: is a plan valid? Checks it as `flow run` does, without looking for the input files.

usage: mzlab-cli flow check PLAN.json|- [--set INSTANCE.NAME=VALUE...] [--json]

  --set INSTANCE.NAME=V    as in `flow run`; the setting is checked with the rest of the plan
  --json                   one JSON document on stdout. A plan that was read is answered with flowcheck/1: {\"valid\", \"problems\": [{instance, port,
                           error_key, path, params}]} (exit 0 or 3). When the check stops before that it is error/1: {\"error_key\", \"code\",
                           \"params\", \"message\", \"hint\"} (exit 4: the plan cannot be read; 3: it is not JSON or not a plan; 2: a wrong --set or option)
  --help                   this text

exit codes: 0 valid, 2 usage, 3 the plan is not valid (also a step that has no native executor: err.flow.step.native), 4 the plan cannot be read";

/// The plan file and the `--set` texts of `flow check`; the outcome to return when the arguments are not usable (or `--help`).
fn check_args(args: Vec<String>) -> Result<(String, Vec<String>), Outcome> {
    let usage = |msg: &str| {
        let err = Error::new("err.cli.usage").with("message", msg);
        fail(&err, msg, "mzlab-cli flow check --help")
    };
    let (mut plan_path, mut sets) = (None, Vec::new());
    let mut it = args.into_iter();
    while let Some(x) = it.next() {
        match x.as_str() {
            "--help" | "-h" => {
                let help = format!("{CHECK_HELP}\n").into_bytes();
                return Err(Outcome::ok(help));
            }
            "--json" => {}
            "--set" => match it.next() {
                Some(s) => sets.push(s),
                None => return Err(usage("--set needs INSTANCE.NAME=VALUE")),
            },
            s if s.starts_with("--") => return Err(usage(&format!("unknown option {s}"))),
            _ if plan_path.is_none() => plan_path = Some(x),
            _ => return Err(usage(&format!("one plan only ({x})"))),
        }
    }
    plan_path
        .map(|p| (p, sets))
        .ok_or_else(|| usage("no plan file"))
}

/// The plan of `path` read and with the `--set` texts applied, or the outcome that says why not.
fn check_plan(path: &str, sets: &[String], reg: &[Step]) -> Result<Plan, Outcome> {
    let text = crate::argv::read_input(path).map_err(|e| {
        let path = if path == "-" {
            "- (standard input)"
        } else {
            path
        };
        let err = Error::new("err.cli.file").with("path", path);
        fail(&err, &format!("{path}: {e}"), "check the path of the plan")
    })?;
    let hint = "a plan is {\"format\":\"mzflow/2\",\"inputs\":[..],\"steps\":[..]}; `mzlab-cli flow steps --id STEP --template` writes one to start from";
    let mut plan = parse(&text).map_err(|e| fail(&e, &crate::error_text::human_error(&e), hint))?;
    let (setting, plain): (Vec<&String>, Vec<&String>) = sets
        .iter()
        .partition(|s| s.contains(".algorithm=") || s.contains(".preset="));
    for s in setting.into_iter().chain(plain) {
        apply_set(&mut plan, reg, s).map_err(|e| {
            let err = Error::new("err.cli.set").with("set", s).with("message", &e);
            fail(&err, &e, "mzlab-cli flow check --help")
        })?;
    }
    Ok(plan)
}

/// `mzlab-cli flow check ARGS...` (the arguments after `flow check`).
pub(crate) fn check(args: Vec<String>) -> Outcome {
    let st = Style {
        json: args.iter().any(|a| a == "--json"),
        ..Style::default()
    };
    let (path, sets) = match check_args(args) {
        Ok(r) => r,
        Err(o) => return o,
    };
    let reg = steps();
    let plan = match check_plan(&path, &sets, &reg) {
        Ok(p) => p,
        Err(o) => return o,
    };
    match prepare(plan, &reg) {
        Ok(Ok(_)) => {
            let stdout = if st.json {
                check_json(&[]).into_bytes()
            } else {
                Vec::new()
            };
            Outcome {
                code: 0,
                stdout,
                stderr: "ok: the plan is valid\n".into(),
                error: None,
            }
        }
        Ok(Err(problems)) => {
            let mut o = invalid(&problems);
            if st.json {
                o.stdout = check_json(&problems).into_bytes();
            }
            o
        }
        Err(e) => fail(
            &e,
            &e.to_string(),
            "fix the plan in the Flow page or with --set",
        ),
    }
}
