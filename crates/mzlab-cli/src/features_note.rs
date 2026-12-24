//! What `features` chose by itself for the first file, from the one engine note (`mzlab_ops::run::feat::lr_note`, the function behind the notices of
//! `estimates/1`): said on stderr and kept as `features-notes/1`, which `--notes` (or `--out`, beside the table) keeps. stdout (the CSV) is untouched.

use std::fs::File;
use std::path::{Path, PathBuf};

use mzlab_core::flow::value_text;
use mzlab_core::idxread::Index;
use mzlab_core::json::{Out, Value};
use mzlab_feat::params_height::high_levels;
use mzlab_feat::recipe::Recipe;
use mzlab_ops::run::feat::lr_note::{note_of, notices_text, Note};

use crate::convert::Notice;

/// The lines for stderr: on the unit axis the progress-style line of the recipe; for each notice (a ppm-axis file has one only when it is mostly
/// profile scans), its warning text.
pub(crate) fn lines(name: &str, n: &Note) -> Vec<String> {
    let mut out = Vec::new();
    if n.unit {
        out.push(format!(
            "recipe {name}: unit resolution (1 Da channels centred on n{:+.3}), floor {} counts, minimum height {} counts, {} of {} MS1 scans in profile mode",
            n.defect, n.floor, n.min_height, n.profile, n.scans
        ));
    }
    if n.scans == 0 {
        out.push(format!(
            "warning: {name}: no MS1 scan, so no feature can come from this file (an MRM file is measured with quant targets)"
        ));
    }
    for e in &n.notices {
        let notice = Notice {
            key: e.key,
            params: e.params.iter().map(|(k, v)| (*k, v.to_string())).collect(),
        };
        let kind = if e.key.starts_with("note.") {
            "note"
        } else {
            "warning"
        };
        out.push(format!(
            "{kind}: {name}: {}",
            crate::error_text::warning(&notice)
        ));
    }
    out
}

/// The stderr line for a series that holds blanks (roles read from the file names as `sample table` reads them): the table keeps a blank as one more column,
/// so the features seen in it stay until `table.filter` or `table compare` drops or flags them. None without a blank or with nothing but blanks.
pub(crate) fn blank_hint(names: &[String]) -> Option<String> {
    let blanks: Vec<&str> = names
        .iter()
        .map(|n| {
            Path::new(n)
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or(n)
        })
        .filter(|n| mzlab_core::samples::table_kind_of_name(n) == "blank")
        .collect();
    if blanks.is_empty() || blanks.len() == names.len() {
        return None;
    }
    Some(format!(
        "hint: {} of {} files look like blanks ({}); the table keeps their features. To drop what a blank also shows: Flow step table.filter blank_ratio (mzlab-cli commands --find subtract blank), or flag it with mzlab-cli table compare TABLE --ref SEL --blank SEL",
        blanks.len(),
        names.len(),
        blanks.join(", ")
    ))
}

/// How far above the level measured on a file the minimum height must sit before `features` says it.
const FAR: f64 = 10.0;

/// The stderr line for a high-resolution file read with the constant levels (those of an Orbitrap) when its own noise asks for far lower ones, as on a
/// time-of-flight file: most of its ions are then under the minimum height. The table is untouched: a Flow run measures the levels, `features` does not.
/// None when the levels were given or the file has no noise lump.
fn level_hint(recipe: &Recipe, name: &str, n: &Note, index: &mut Index<File>) -> Option<String> {
    let (d, given) = (&recipe.detect, Recipe::default().detect);
    if n.unit || d.min_height != given.min_height || d.floor != given.floor {
        return None;
    }
    let si = index.survey_of(d.polarity)?;
    let l = high_levels(index, si).ok()??;
    (l.min_height * FAR <= d.min_height).then(|| {
        format!(
            "hint: {name}: minimum height {} counts is {:.0} times the one its noise asks for ({}), so weak ions are left out. To keep them: --params with {{\"floor\":{},\"min_height\":{}}} (mzlab-cli estimate measures them), or mzlab-cli flow run",
            d.min_height,
            d.min_height / l.min_height,
            l.min_height,
            l.floor,
            l.min_height
        )
    })
}

/// The `features-notes/1` text: one entry per file of the series, in the order given: its name, the axis of the recipe (one for the series), its
/// unit-resolution numbers, the scans counted on that file and its `notices` (key and parameters, the members `estimates/1` carries), the same facts as
/// the stderr lines.
pub(crate) fn notes_text(notes: &[(String, Note)]) -> String {
    let num = |x: f64| value_text(&Value::Num(x));
    let mut o = Out::default();
    o.raw("{\"schema\":\"features-notes/1\",\"files\":[");
    for (k, (name, n)) in notes.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" });
        o.raw("{\"file\":").str(name);
        o.raw(if n.unit {
            ",\"axis\":\"Da\""
        } else {
            ",\"axis\":\"ppm\""
        });
        o.raw(&format!(",\"defect\":{}", num(n.defect)));
        o.raw(&format!(",\"floor\":{}", num(n.floor)));
        o.raw(&format!(",\"min_height\":{}", num(n.min_height)));
        o.raw(&format!(
            ",\"profile_scans\":{},\"ms1_scans\":{}",
            n.profile, n.scans
        ));
        o.raw(&format!(",\"notices\":{}}}", notices_text(&n.notices)));
    }
    o.raw("]}\n");
    o.0
}

/// The note of every file of the series: its lines on stderr, and `features-notes/1` written next to the first index (`IDX` with the extension
/// `notes.json`), where the command finds it for `--notes` and `--out`. A file whose index cannot be opened is left out: the run is not about to fail on a note.
pub(crate) fn report(recipe: &Recipe, idxs: &[PathBuf], files: &[PathBuf], labels: &[String]) {
    let mut notes = Vec::new();
    for (k, idx) in idxs.iter().enumerate() {
        let Ok(mut index) = crate::open(idx) else {
            continue;
        };
        let name = match labels.get(k).filter(|l| !l.is_empty()) {
            Some(l) => l.clone(),
            None => files[k].display().to_string(),
        };
        let note = note_of(recipe, &mut index);
        for l in lines(&name, &note) {
            crate::said::say(&l);
        }
        if let Some(h) = level_hint(recipe, &name, &note, &mut index) {
            crate::said::say(&h);
        }
        notes.push((name, note));
    }
    let names: Vec<String> = notes.iter().map(|(n, _)| n.clone()).collect();
    if let Some(h) = blank_hint(&names) {
        crate::said::say(&h);
    }
    let _ = std::fs::write(notes_path(&idxs[0]), notes_text(&notes));
}

/// Where `report` keeps the note for the index `idx`.
pub(crate) fn notes_path(idx: &Path) -> PathBuf {
    idx.with_extension("notes.json")
}

#[cfg(test)]
#[path = "features_note_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "features_note_levels_tests.rs"]
mod levels_tests;

#[cfg(test)]
#[path = "unread_file_tests.rs"]
mod unread_file_tests;
