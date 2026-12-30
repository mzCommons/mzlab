//! The members of a series when `--sample LIST` is given (`features`, `quant targets`): a file with several samples gives one member per chosen sample, labelled
//! `COLUMN@ID` (`sample_label`: the sample name, the file only breaks a tie); any other file is one member as it is. One code for every command, so the same
//! names and the same stderr notes (`note.features.column*`). Without `--sample`, the first sample of such a file is read and a note names the way to the others.

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};

use crate::sample_label::{labels, Kind, Member};

/// One file of the series: the dataset, the label that picks its sample (`COLUMN@ID`; empty for a file taken as it is) and what the label was made of.
pub(crate) struct Picked {
    pub path: PathBuf,
    pub label: String,
    /// The column / table name of a chosen sample (empty for a file taken as it is).
    pub column: String,
    pub id: Option<u32>,
    pub sample: String,
    pub kind: Kind,
}

impl Picked {
    /// A file taken as it is.
    pub(crate) fn whole(path: PathBuf) -> Self {
        Picked {
            path,
            label: String::new(),
            column: String::new(),
            id: None,
            sample: String::new(),
            kind: Kind::Own,
        }
    }

    /// What a table calls it: the chosen sample, else the file.
    pub(crate) fn name(&self) -> String {
        match self.column.is_empty() {
            true => file_name(&self.path),
            false => self.column.clone(),
        }
    }
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned())
}

/// A file the listing is not asked about: an mzML, an mzXML or an index holds one sample.
fn plain(p: &Path) -> bool {
    let low = p.to_string_lossy().to_lowercase();
    [".mzml", ".mzml.gz", ".mzxml", ".mzidx"]
        .iter()
        .any(|e| low.ends_with(e))
}

/// The members of `files` for the samples `want`: every sample of a file with several that `want` names (ids as `sample list` gives them, `err.sample.unknown`
/// for one it has not), every other file as it is. `err.sample.single` when no file has several samples, so a typo is never silent.
pub(crate) fn expand(files: &[PathBuf], want: &[u32]) -> Result<Vec<Picked>> {
    let mut out: Vec<Picked> = Vec::new();
    let mut applied = false;
    for f in files {
        let present = if plain(f) {
            Vec::new()
        } else {
            crate::sample_select::named(f)?
        };
        if present.len() < 2 {
            out.push(Picked::whole(f.clone()));
            continue;
        }
        applied = true;
        let have: Vec<u32> = present.iter().map(|(i, _)| *i).collect();
        for id in mzlab_core::readers::selection::resolve(&have, want)? {
            out.push(Picked {
                path: f.clone(),
                label: String::new(),
                column: String::new(),
                id: Some(id),
                sample: present
                    .iter()
                    .find(|(i, _)| *i == id)
                    .map(|(_, n)| n.clone())
                    .unwrap_or_default(),
                kind: Kind::Own,
            });
        }
    }
    if !applied {
        return Err(Error::new("err.sample.single"));
    }
    // the labels are made over every chosen sample at once, so a tie across files is broken as the Flow and the site do
    let fnames: Vec<String> = out.iter().map(|m| file_name(&m.path)).collect();
    let chosen: Vec<usize> = (0..out.len()).filter(|k| out[*k].id.is_some()).collect();
    let members: Vec<Member> = chosen
        .iter()
        .map(|k| Member {
            file: &fnames[*k],
            id: out[*k].id.unwrap_or(0),
            sample: &out[*k].sample,
        })
        .collect();
    let columns = labels(&members);
    for (k, (column, kind)) in chosen.into_iter().zip(columns) {
        out[k].label = format!("{column}@{}", out[k].id.unwrap_or(0));
        out[k].column = column;
        out[k].kind = kind;
    }
    Ok(out)
}

/// The names of the members of a series, `named[k]` the name of member `k` so far: a name an earlier member has takes the folder of its file, `NAME (FOLDER).EXT`,
/// then a number, the rule of the page for a folder with twins (`uniqueNames` of `cartella-carica.js`). A name nobody else has stays as it is.
pub(crate) fn told_apart(files: &[PathBuf], named: Vec<String>) -> Vec<String> {
    let mut taken = std::collections::HashSet::new();
    let mut out = Vec::with_capacity(named.len());
    for (path, name) in files.iter().zip(named) {
        let (stem, ext) = match name.rfind('.') {
            Some(dot) if dot + 1 < name.len() => name.split_at(dot),
            _ => (name.as_str(), ""),
        };
        let whole = std::path::absolute(path).unwrap_or_else(|_| path.clone());
        let folder = whole.parent().and_then(Path::file_name);
        let folder = folder.map_or(String::new(), |f| f.to_string_lossy().into_owned());
        let mut free = name.clone();
        for i in 1.. {
            if taken.insert(free.to_lowercase()) {
                break;
            }
            free = match (folder.is_empty(), i) {
                (true, _) => format!("{stem} ({i}){ext}"),
                (false, 1) => format!("{stem} ({folder}){ext}"),
                (false, _) => format!("{stem} ({folder} {i}){ext}"),
            };
        }
        out.push(free);
    }
    out
}

/// One `note:` line per chosen sample: its label and how it was made (every automatic choice is on stderr).
pub(crate) fn notes(members: &[Picked]) -> String {
    let mut s = String::new();
    for m in members {
        let Some(id) = m.id else { continue };
        let key = match m.kind {
            Kind::Own => "note.features.column",
            Kind::Tie => "note.features.columnTie",
            Kind::Numbered => "note.features.columnNumbered",
        };
        s += &format!(
            "note: {}\n",
            crate::error_text::warning(&crate::convert::Notice {
                key,
                params: vec![
                    ("column", m.column.clone()),
                    ("id", id.to_string()),
                    ("sample", m.sample.clone()),
                    ("file", file_name(&m.path)),
                ],
            })
        );
    }
    s
}

/// `--sample` not given: a file with several samples is read as its first, and the note names the command that chooses (`key`: `note.features.firstSample`,
/// `note.quant.firstSample`). Empty when there is nothing to say.
pub(crate) fn first_sample_note(f: &Path, key: &'static str) -> String {
    let Some(count) = crate::sample_select::several(f) else {
        return String::new();
    };
    format!(
        "note: {}\n",
        crate::error_text::warning(&crate::convert::Notice {
            key,
            params: vec![
                ("file", f.display().to_string()),
                ("count", count.to_string()),
            ],
        })
    )
}

/// The stderr hint of a command that reads one sample of a file with several, when no sample was asked for: it names the command, how many samples the file has
/// and `--sample ID`, which every such command takes (`note.sample.firstChoose`). Empty when the file has one sample (or is an mzML, an index, or cannot be
/// listed): never an error.
pub(crate) fn first_hint(f: &Path, command: &str) -> String {
    hint_of(f, command, "note.sample.firstChoose")
}

/// The same for a command that has no `--sample`: the way to another sample is its own mzML (`note.sample.onlyFirst`).
pub(crate) fn only_first_hint(f: &Path, command: &str) -> String {
    hint_of(f, command, "note.sample.onlyFirst")
}

fn hint_of(f: &Path, command: &str, key: &'static str) -> String {
    let Some(count) = crate::sample_select::several(f) else {
        return String::new();
    };
    format!(
        "hint: {}\n",
        crate::error_text::warning(&crate::convert::Notice {
            key,
            params: vec![
                ("command", command.to_string()),
                ("file", crate::cmd::mcp::quote(&f.display().to_string())),
                ("count", count.to_string()),
            ],
        })
    )
}

#[cfg(test)]
#[path = "first_sample_tests.rs"]
mod tests;
