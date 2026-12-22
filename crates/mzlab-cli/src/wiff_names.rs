//! The names the samples of a `.wiff` have in the site's file list (the mzML of each sample): `peak table` and `sample table` write these, so that the
//! areas of a batch and its sample table pair, in the CLI as in the page.

use std::path::{Path, PathBuf};

use crate::sample_label::{labels, Member};

fn is_wiff(p: &Path) -> bool {
    p.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("wiff"))
}

/// The column labels (`mzlab_core::readers::label`) of the samples of every `.wiff` with several, per file; none for any other file or for one the
/// listing refuses (the reader says why). Made over all the files at once: two samples of one name are told apart by their file and number.
pub(crate) fn wiff_labels(files: &[PathBuf]) -> Vec<Vec<String>> {
    let listed: Vec<(String, Vec<(u32, String)>)> = files
        .iter()
        .map(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned());
            let list = if is_wiff(p) {
                crate::sample_select::named(p).unwrap_or_default()
            } else {
                Vec::new()
            };
            let several = list.len() > 1;
            (
                name.unwrap_or_default(),
                if several { list } else { Vec::new() },
            )
        })
        .collect();
    let members: Vec<Member> = listed
        .iter()
        .flat_map(|(file, l)| {
            l.iter().map(move |(id, sample)| Member {
                file,
                id: *id,
                sample,
            })
        })
        .collect();
    let mut all = labels(&members).into_iter().map(|(l, _)| l);
    listed
        .iter()
        .map(|(_, l)| all.by_ref().take(l.len()).collect())
        .collect()
}

/// The names of the files as the page lists them: one per sample for a `.wiff` with several (`true`), the file name for any other.
pub(crate) fn listed(files: &[PathBuf]) -> Vec<(PathBuf, String, bool)> {
    let mut out: Vec<(PathBuf, String, bool)> = Vec::new();
    let mut taken: Vec<String> = Vec::new();
    for (p, labels) in files.iter().zip(wiff_labels(files)) {
        let name = p
            .file_name()
            .map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into());
        let stem = name.rsplit_once('.').map_or(name.as_str(), |s| s.0);
        if labels.is_empty() {
            taken.push(name.clone());
            out.push((p.clone(), name, false));
            continue;
        }
        for l in &labels {
            let n = wiff_name(stem, "", Some(l), &taken);
            taken.push(n.clone());
            out.push((p.clone(), n, true));
        }
    }
    out
}

/// Whether `given` is the reader's name of a lone sample without a DATA name: «<file> #<number>» (`wiff::nomi`), the extension as the file has it.
fn lone_placeholder(stem: &str, given: &str) -> bool {
    given
        .strip_prefix(stem)
        .and_then(|r| {
            r.get(..5)
                .filter(|e| e.eq_ignore_ascii_case(".wiff"))
                .and(r.get(5..))
        })
        .and_then(|r| r.strip_prefix(" #"))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The name of the mzML the site makes for a sample (named `given` by the reader) of the `.wiff` `stem`: `conversione.js::wiffName` with `freeMzml`.
/// `label` is the column label of a sample of a file with several (`wiff_labels`): it takes the place of the name, `#` as `_`.
pub(crate) fn wiff_name(stem: &str, given: &str, label: Option<&str>, taken: &[String]) -> String {
    let label = label.map(|l| {
        let bare = l.rsplit_once('.').map_or(l, |(h, _)| h);
        bare.replace('#', "_")
    });
    let given = label.as_deref().unwrap_or(given);
    let named = !lone_placeholder(stem, given);
    let clean: String = if named {
        given
            .trim()
            .chars()
            .map(|c| if "/\\:*?\"<>|".contains(c) { '_' } else { c })
            .take(120)
            .collect()
    } else {
        String::new()
    };
    let base = if clean.is_empty() {
        stem.to_string()
    } else {
        clean
    };
    let free = |n: &str| !taken.iter().any(|t| t.eq_ignore_ascii_case(n));
    if free(&format!("{base}.mzML")) {
        return format!("{base}.mzML");
    }
    (1..)
        .map(|i| {
            if i == 1 {
                format!("{base}.wiff.mzML")
            } else {
                format!("{base}_{i}.wiff.mzML")
            }
        })
        .find(|n| free(n))
        .unwrap_or_default()
}
