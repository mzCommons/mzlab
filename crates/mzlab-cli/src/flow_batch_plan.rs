//! `flow batch --plan GROUP=FILE`: a group runs a plan of the user in place of the automatic one (`mzlab_core::flow::batch`, `use_plan`). The other inputs of that
//! plan (its sample list, molecule, libraries) are read beside it, where `flow auto --out` writes them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use mzlab_core::error::Error;
use mzlab_core::flow::batch::Batch;
use mzlab_core::flow::{parse, Plan};

use crate::Outcome;

/// A group id and the plan file it runs.
pub(super) type Pick = (String, PathBuf);

/// `GROUP=FILE`.
pub(super) fn pick(text: &str) -> Result<Pick, String> {
    match text.split_once('=') {
        Some((g, f)) if !g.is_empty() && !f.is_empty() => Ok((g.into(), f.into())),
        _ => Err(format!(
            "--plan {text}: expected GROUP=FILE, as g1=plans/g1/mzflow.json"
        )),
    }
}

fn is_list(ty: Option<&str>) -> bool {
    ty == Some("samples")
}

fn beside(plan: &Path, name: &str) -> Option<PathBuf> {
    let dir = plan.parent().filter(|d| !d.as_os_str().is_empty());
    crate::fence::below(dir.unwrap_or(Path::new(".")), name).filter(|p| p.is_file())
}

fn unread(path: &Path, e: &std::io::Error) -> Outcome {
    let err = Error::new("err.cli.file")
        .with("path", path.display())
        .with("message", e.to_string());
    Outcome::fail_error(&err)
}

/// One line for each group that did not finish and each file that cannot be read; `run` is the trial of `flow sweep`.
pub(super) fn unfinished(batch: &Batch, run: &str) -> String {
    let mut t = String::new();
    for (k, g) in batch.auto.groups.iter().enumerate() {
        let (state, key) = batch.state(k);
        if !matches!(state, "complete" | "planned") {
            t += format!("error: {run}{}: {state} {key}", g.id).trim_end();
            // a failure of the files alone: the first one says why
            if let Some(l) = batch.first_lost(k).filter(|_| key.is_empty()) {
                t += &format!(" ({} at {}: {})", l.file, l.step, l.error_key);
            }
            t += "\n";
        }
    }
    for s in &batch.auto.skipped {
        if s.reason == "unreadable" {
            t += &format!("error: {run}{}: unreadable\n", s.file);
        }
    }
    t
}

/// Gives each group of `picks` its plan; the error is the answer of the command.
pub(super) fn apply(batch: &mut Batch, picks: &[Pick]) -> Result<(), Outcome> {
    for (id, file) in picks {
        let Some(k) = batch.auto.groups.iter().position(|g| g.id == *id) else {
            let ids: Vec<&str> = batch.auto.groups.iter().map(|g| g.id.as_str()).collect();
            let message = format!(
                "--plan {id}: no such group; the groups of these files are {}",
                ids.join(", ")
            );
            return Err(Outcome::fail_error(
                &Error::new("err.cli.usage").with("message", message),
            ));
        };
        let text = std::fs::read(file).map_err(|e| unread(file, &e))?;
        let plan = parse(&text).map_err(|e| Outcome::fail_error(&e))?;
        let list = plan.inputs.iter().find(|f| is_list(f.ty.as_deref()));
        let samples = match list.and_then(|f| beside(file, &f.name)) {
            Some(p) => Some(std::fs::read_to_string(&p).map_err(|e| unread(&p, &e))?),
            None => None,
        };
        let used = batch.use_plan(k, plan, samples);
        used.map_err(|e| Outcome::fail_error(&e))?;
    }
    Ok(())
}

/// Where the inputs of the plan of the user are: the sample list is the one of `dir`, the others are the files of the command or beside the plan.
pub(super) fn find(
    plan: &Plan,
    file: &Path,
    dir: &Path,
    found: &mut HashMap<String, PathBuf>,
) -> Result<(), String> {
    for f in &plan.inputs {
        let near = beside(file, &f.name);
        if is_list(f.ty.as_deref()) {
            found.insert(f.name.clone(), dir.join("samples.json"));
        } else if let Some(p) =
            near.filter(|_| f.name == "parent.json" || !found.contains_key(&f.name))
        {
            found.insert(f.name.clone(), p);
        } else if !found.contains_key(&f.name) {
            return Err("err.flow.input.missing".into());
        }
    }
    Ok(())
}
