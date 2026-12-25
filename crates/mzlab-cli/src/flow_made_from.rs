//! A plan saved from the page calls a maker's file by the mzML it stands for: the sample `t0` of `run.wiff` is the input `t0.mzML`. When no such mzML is
//! given, `flow run` looks for the dataset that has the sample and makes the file as `file convert` does. The site names the input by the identity of the
//! dataset (`file info`), the app by the bytes of that mzML: both are checked.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use mzlab_core::flow::Plan;
use mzlab_core::json::Value;
use mzlab_core::readers::label::clean;
use mzlab_core::{Error, Result};

use crate::{flow_set, sample_select};

/// A sample of a maker's dataset.
#[derive(Clone, PartialEq)]
pub(crate) struct Origin {
    pub path: PathBuf,
    pub sample: u32,
}

/// The name of an input without `.mzML`; `None` for an input that is no mzML.
fn stem_of(name: &str) -> Option<&str> {
    let (stem, ext) = name.rsplit_once('.')?;
    (ext.eq_ignore_ascii_case("mzml") && !stem.is_empty()).then_some(stem)
}

/// Does the page call the sample `(id, name)`, the `k`-th of the `n` of `path`, `stem`? Two samples of one name have the file and the
/// id behind it (`readers::label`).
fn is_called(stem: &str, path: &Path, (id, name): &(u32, String), k: usize, n: usize) -> bool {
    let own = path.file_stem().unwrap_or_default().to_string_lossy();
    let lone = n == 1 && stem == own;
    let label = clean(name);
    lone || stem == label
        || stem == format!("{label} ({own} _{id})")
        || (n > 1 && stem == format!("{own}_s{}", k + 1))
}

/// The SHA-256 that names sample `sample` of the dataset at `path` (`file info`, the index, a plan of the page), from the fingerprints already taken or
/// else one read of every member.
pub(crate) fn identity(path: &Path, sample: u32) -> Result<String> {
    let prints = match flow_set::known_prints(path)? {
        Some(p) => p,
        None => mzlab_core::upload::impronte(&mut flow_set::file_set(path)?)?,
    };
    Ok(mzlab_core::upload::set_sha256(&prints, sample))
}

/// A dataset with the id and name of its samples.
pub(crate) type Dataset = (PathBuf, Vec<(u32, String)>);

/// The maker's datasets in `places` (files, datasets, or folders that hold them); the `.wiff.scan` of a pair and an mzML are none.
pub(crate) fn datasets(places: &[PathBuf]) -> Vec<Dataset> {
    let mut all: Vec<PathBuf> = Vec::new();
    for place in places {
        if place.is_file() || flow_set::is_set_folder(place) {
            all.push(place.clone());
        } else {
            let list = std::fs::read_dir(place).into_iter().flatten().flatten();
            // a link in the folder can lead out of the one an MCP client may read
            all.extend(list.map(|e| e.path()).filter(|p| crate::fence::allowed(p)));
        }
    }
    all.retain(|p| {
        let low = p.to_string_lossy().to_lowercase();
        !low.ends_with(".mzml")
            && !low.ends_with(".scan")
            && (p.is_file() || flow_set::is_set_folder(p))
            && flow_set::file_set(p).is_ok_and(|mut f| mzlab_lettori::riconosci(&mut f).is_some())
    });
    all.sort();
    all.dedup();
    let named = |p: PathBuf| {
        let list = sample_select::named(&p).unwrap_or_default();
        (p, list)
    };
    all.into_iter().map(named).collect()
}

/// The samples of `near` that the input `name` can stand for: those with that name, and of them the ones whose identity is `sha256` when there are any.
pub(crate) fn origins(near: &[Dataset], name: &str, sha256: &str) -> Vec<Origin> {
    let Some(stem) = stem_of(name) else {
        return Vec::new();
    };
    let mut called = Vec::new();
    for (path, list) in near {
        for (k, s) in list.iter().enumerate() {
            if is_called(stem, path, s, k, list.len()) {
                called.push(Origin {
                    path: path.clone(),
                    sample: s.0,
                });
            }
        }
    }
    let same = |o: &&Origin| identity(&o.path, o.sample).is_ok_and(|s| s == sha256);
    let known: Vec<Origin> = called.iter().filter(same).cloned().collect();
    if known.is_empty() {
        called
    } else {
        known
    }
}

/// The mzML `name` of `from` in the folder `dir`, written by `file convert`.
fn make(from: &Origin, name: &str, dir: &Path) -> Result<PathBuf> {
    let path = from.path.display().to_string();
    let mut args = vec!["file".into(), "convert".into(), path.clone()];
    if sample_select::several(&from.path).is_some() {
        args.extend(["--sample".into(), from.sample.to_string()]);
    }
    // `file convert` keeps a copy beside what it writes: the folder of the run takes the mzML alone
    let bench = Scratch(dir.join(".making"));
    args.extend(["--out".into(), bench.0.display().to_string()]);
    args.extend(["--fresh".into(), "--json".into()]);
    let done = crate::execute(&args);
    let text = mzlab_core::json::parse(&done.stdout).ok();
    let items = text.as_ref().and_then(|v| v.get("items"));
    let made = items
        .and_then(|v| v.arr().first())
        .and_then(|v| v.get("output"))
        .and_then(Value::str);
    match made {
        Some(at) if done.code == 0 => {
            let to = dir.join(name);
            std::fs::rename(at, &to).map_err(crate::flow::io)?;
            Ok(to)
        }
        _ => {
            let why = done.stderr.lines().find(|l| l.starts_with("error"));
            Err(Error::new("err.file.unreadable")
                .with("name", &path)
                .with("detail", why.unwrap_or("")))
        }
    }
}

/// A folder for passing files, removed with its value.
pub(crate) struct Scratch(pub PathBuf);

impl Scratch {
    pub(crate) fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let k = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("mzlab_made_{}_{k}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Makes the mzML of every input of `plan` that `from` finds in a maker's dataset, in `dir`, and gives their places. An input named by the identity of
/// its dataset is checked here and keeps no hash: the record of the run has the one of the mzML, as the app writes it.
pub(crate) fn settle(
    plan: &mut Plan,
    from: &[(String, Origin)],
    dir: &Path,
) -> Result<Vec<(String, PathBuf)>> {
    let mut out = Vec::new();
    for (name, origin) in from {
        let at = make(origin, name, dir)?;
        let same = identity(&origin.path, origin.sample)?;
        for f in plan.inputs.iter_mut().filter(|f| f.name == *name) {
            if f.sha256 == same {
                f.sha256.clear();
            }
        }
        crate::said::say(&format!(
            "note: {name} is sample {} of {}, written as mzML in {}",
            origin.sample,
            origin.path.display(),
            dir.display()
        ));
        out.push((name.clone(), at));
    }
    Ok(out)
}

#[cfg(test)]
#[path = "flow_made_from_tests.rs"]
mod tests;
