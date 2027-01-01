//! The facts of the files and libraries `flow auto` and `flow batch` plan: what `file info` says of each one, a container with several samples (a `.wiff`) as one
//! input per sample, `NAME@ID`.

use std::path::{Path, PathBuf};

use mzlab_core::error::Error;
use mzlab_core::flow::auto::{Facts, Library, Skipped};

use crate::partial_read;
use crate::sample_select as select;
use crate::Outcome;

fn name_of(path: &Path) -> String {
    path.file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned())
}

/// The `file info` document of the samples `ids` of `path` (none: the first).
fn info(path: &Path, ids: &[u32]) -> Result<Vec<u8>, Outcome> {
    let mut args = vec![path.to_string_lossy().into_owned()];
    if !ids.is_empty() {
        let list: Vec<String> = ids.iter().map(u32::to_string).collect();
        args.extend(["--sample".to_string(), list.join(",")]);
    }
    let o = crate::idx_cache::joining(|| crate::file_info_cmd::run(args));
    if o.code == 0 {
        Ok(o.stdout)
    } else {
        Err(o)
    }
}

/// The facts of a file with one sample.
fn one(path: &Path) -> Result<Facts, Outcome> {
    let mzml = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mzml"));
    let kind = if mzml { "mzml" } else { "raw" };
    mzlab_core::flow::facts_of_info(&name_of(path), kind, None, &info(path, &[])?)
        .map_err(|e| Outcome::fail_error(&e))
}

/// The facts of the samples `ids` of the container `path`; the ones that acquired nothing (`empty`) are not read, a sample that cannot be read is left out alone.
fn each(path: &Path, ids: &[u32], empty: &[u32], count: u32) -> (Vec<Facts>, Vec<Skipped>) {
    let name = name_of(path);
    let read = |ids: &[u32]| -> Result<Vec<Facts>, Outcome> {
        mzlab_core::flow::facts_of_samples(&name, None, &info(path, ids)?)
            .map_err(|e| Outcome::fail_error(&e))
    };
    let full: Vec<u32> = ids.iter().filter(|i| !empty.contains(i)).copied().collect();
    let (mut facts, mut lost) = (Vec::new(), Vec::new());
    match read(&full) {
        Ok(all) if !full.is_empty() => facts = all,
        _ => {
            for id in &full {
                match read(&[*id]) {
                    Ok(f) => facts.extend(f),
                    Err(o) => lost.push(unreadable(format!("{name}@{id}"), &o)),
                }
            }
        }
    }
    facts.extend(ids.iter().filter(|i| empty.contains(i)).map(|id| Facts {
        name: format!("{name}@{id}"),
        kind: "raw".into(),
        acquisition: "empty".into(),
        samples: count,
        ..Facts::default()
    }));
    (facts, lost)
}

fn unreadable(file: String, o: &Outcome) -> Skipped {
    Skipped {
        file,
        reason: "unreadable",
        detail: o.stderr.lines().next().unwrap_or("").to_string(),
    }
}

/// The facts of `path`, one per sample (`wanted`: of a container, only these ids), and the samples that cannot be read.
fn facts_of(path: &Path, wanted: Option<&[u32]>) -> Result<(Vec<Facts>, Vec<Skipped>), Outcome> {
    let (mut facts, lost) = match select::several(path) {
        None => (vec![one(path)?], Vec::new()),
        Some(count) => {
            let (all, _, empty) = select::sized(path).map_err(|e| Outcome::fail_error(&e))?;
            let ids = match wanted {
                Some(w) => select::resolve(path, w).map_err(|e| select::fail(&e))?,
                None => all,
            };
            each(path, &ids, &empty, count as u32)
        }
    };
    // the hash the runner checks: a lone file hashes as its bytes, a dataset of several members (a `.d` folder, a `.wiff` with its scans) as the list of its members
    if let Ok((bytes, sha)) = crate::flow_set::digest_for(path, false) {
        for f in &mut facts {
            (f.bytes, f.sha256) = (Some(bytes), sha.clone());
        }
    }
    Ok((facts, lost))
}

/// What a command plans: the facts with the file each one is in, and what cannot be read.
pub(crate) type Read = (Vec<(PathBuf, Facts)>, Vec<Skipped>);

/// The facts of every file; one that cannot be read is left out and said (`unreadable`), and the others are still planned. When none can be read, the failure of the
/// first is the answer (a missing input is exit 4). A wrong `--sample` stops everything: it is a mistake of the command, not of a file.
pub(crate) fn read_all(files: &[PathBuf], wanted: Option<&[u32]>) -> Result<Read, Outcome> {
    if wanted.is_some() && !files.iter().any(|f| select::several(f).is_some()) {
        return Err(Outcome::fail_error(&Error::new("err.cli.usage").with(
            "message",
            "--sample is for a file of several samples (.wiff, ...)",
        )));
    }
    let (mut facts, mut out, mut first) = (Vec::new(), Vec::new(), None);
    // the index of each file is most of the wait: the files are read together, on threads that keep the cache, the time limit and the options of the command,
    // and the answers and what each read left out come back in the order of the files
    let workers = crate::flow_inputs::threads(files.len());
    // a later file of the same name is named with its folder in the warning of a read in part, as in the table (`tell_apart`)
    let names: Vec<String> = files.iter().map(|f| name_of(f)).collect();
    let apart = select::members::told_apart(files, names.clone());
    let read = crate::par::par_map_with(workers, files.len(), |k| {
        let _core = mzlab_core::spare::busy(1);
        let seen = partial_read::count();
        let column = (apart[k] != names[k]).then_some(apart[k].as_str());
        let made = partial_read::as_column(column, || facts_of(&files[k], wanted));
        (made, partial_read::take(seen))
    });
    for (f, (made, left_out)) in files.iter().zip(read) {
        partial_read::give(left_out);
        match made {
            Ok((x, lost)) => {
                facts.extend(x.into_iter().map(|x| (f.clone(), x)));
                out.extend(lost);
            }
            Err(o) if o.code == crate::exit::SELECTOR => return Err(o),
            Err(o) => {
                out.push(unreadable(name_of(f), &o));
                first.get_or_insert(o);
            }
        }
    }
    match first {
        Some(o) if facts.is_empty() => Err(o),
        _ => {
            tell_apart(&mut facts);
            Ok((facts, out))
        }
    }
}

/// A plan knows a file by its name alone: a later file with the name of an earlier one takes the folder it is in, `S1 (day2).mzML`, as in the list of the page.
fn tell_apart(facts: &mut [(PathBuf, Facts)]) {
    // the samples `NAME@ID` of one container share its name: one name per file, not per sample
    let mut files: Vec<PathBuf> = facts.iter().map(|(p, _)| p.clone()).collect();
    files.dedup();
    let named = files.iter().map(|p| name_of(p)).collect();
    let names = select::members::told_apart(&files, named);
    for (path, f) in facts {
        let old = name_of(path);
        let new = files.iter().position(|p| p == path).map(|i| &names[i]);
        if let Some((new, id)) = new.zip(f.name.strip_prefix(&old)) {
            f.name = format!("{new}{id}");
        }
    }
}

/// The word of `--polarity`.
pub(crate) fn polarity_word(word: &str) -> Result<i8, String> {
    match word {
        "pos" => Ok(1),
        "neg" => Ok(-1),
        _ => Err(format!("--polarity {word}: pos or neg")),
    }
}

/// Gives the answer of `--polarity` to the files that declare none.
pub(crate) fn answer(facts: &mut [(PathBuf, Facts)], polarity: Option<i8>) {
    let Some(p) = polarity else { return };
    for (_, f) in facts {
        f.answer_polarity(p);
    }
}

/// The `NAME=ROLE` of `--file-role`. A name can hold `=`, a role cannot.
pub(crate) fn role_word(word: &str) -> Result<(String, String), String> {
    let (name, role) = word
        .rsplit_once('=')
        .filter(|(n, _)| !n.is_empty())
        .ok_or_else(|| format!("--file-role {word}: FILE=ROLE"))?;
    let role = mzlab_core::samples::known_role(role).map_err(|_| {
        let known = mzlab_core::samples::TYPES.join(", ");
        format!("--file-role {word}: the role is one of {known}")
    })?;
    Ok((name.to_string(), role.to_string()))
}

/// The `NAME=MINUTES` of `--file-time`; `none` takes away the time of the name.
pub(crate) fn time_word(word: &str) -> Result<(String, Option<f64>), String> {
    let bad = || format!("--file-time {word}: FILE=MINUTES, or FILE=none");
    let (name, time) = word
        .rsplit_once('=')
        .filter(|(n, _)| !n.is_empty())
        .ok_or_else(bad)?;
    if time == "none" {
        return Ok((name.to_string(), None));
    }
    let minutes = time
        .parse()
        .ok()
        .filter(|t: &f64| t.is_finite() && *t >= 0.0);
    Ok((name.to_string(), Some(minutes.ok_or_else(bad)?)))
}

/// Gives the times of `--file-time` to their files, as `give_roles` does with the roles.
pub(crate) fn give_times(
    facts: &mut [(PathBuf, Facts)],
    times: &[(String, Option<f64>)],
) -> Result<(), Outcome> {
    for (name, time) in times {
        let mut found = false;
        for (path, f) in facts.iter_mut() {
            if f.name == *name || name_of(path) == *name {
                f.time_min = Some(*time);
                found = true;
            }
        }
        if !found {
            let m = format!("--file-time {name}: no such file among the inputs");
            return Err(Outcome::fail_error(
                &Error::new("err.cli.usage").with("message", m),
            ));
        }
    }
    Ok(())
}

/// Gives the roles of `--file-role` to their files: `NAME`, or `NAME@ID` for one sample of a container (`NAME` alone is all of them). The last one of a file wins;
/// a name that is not among the files is a mistake of the command.
pub(crate) fn give_roles(
    facts: &mut [(PathBuf, Facts)],
    roles: &[(String, String)],
) -> Result<(), Outcome> {
    for (name, role) in roles {
        let mut found = false;
        for (path, f) in facts.iter_mut() {
            if f.name == *name || name_of(path) == *name {
                f.role.clone_from(role);
                found = true;
            }
        }
        if !found {
            let m = format!("--file-role {name}={role}: no such file among the inputs");
            return Err(Outcome::fail_error(
                &Error::new("err.cli.usage").with("message", m),
            ));
        }
    }
    Ok(())
}

pub(crate) fn library_of(path: &Path) -> Result<Library, Outcome> {
    let sha = std::fs::File::open(path)
        .and_then(mzlab_core::budget::sha256_hex_read)
        .map_err(|e| Outcome::fail(&format!("{}: {e}", path.display())))?;
    Ok(Library {
        name: name_of(path),
        sha256: sha,
        bytes: std::fs::metadata(path).ok().map(|m| m.len()),
    })
}

#[cfg(test)]
#[path = "flow_facts_tests.rs"]
mod tests;
