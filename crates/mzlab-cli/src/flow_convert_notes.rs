//! What `convert.mzml` puts in the note of the file of the run record (`prov.json`, `report.json`, `flowrun/1`): the flagged centroids, the spectrum-type
//! decision and a partial read. Also the partial read of `spectra.centroid` and of a reused step.

use std::path::Path;

use mzlab_core::flow::Run;
use mzlab_core::json::Value;
use mzlab_core::readers::Losses;

use crate::flow::Made;

/// The centroids of our own peak picking flagged merged and saturated in the note of the file (`--report` of `convert`); a merged one raises
/// `warn.centroid.merged`, a notice and not an answer.
pub(crate) fn note_flagged(made: &mut Made, (merged, saturated): (usize, usize)) {
    let counts = [
        ("merged".to_string(), Value::Num(merged as f64)),
        ("saturated".to_string(), Value::Num(saturated as f64)),
    ];
    match &mut made.file {
        Some(Value::Obj(o)) => o.extend(counts),
        _ => made.file = Some(Value::Obj(counts.to_vec())),
    }
    if merged > 0 {
        made.warnings.push("warn.centroid.merged".into());
    }
}

/// The spectrum-type decision in the note of the file, so `prov.json` and `--report` carry it, and the detector delay applied when one was asked for.
pub(crate) fn note_spectrum(
    made: &mut Made,
    crate::convert::delay::Decided(text, delay): crate::convert::delay::Decided,
) {
    let item = ("spectrum_type".to_string(), Value::Str(text));
    match &mut made.file {
        Some(Value::Obj(o)) => o.push(item),
        _ => made.file = Some(Value::Obj(vec![item])),
    }
    note_dad_delay(made, delay);
}

/// The detector delay applied (`dad_delay::Applied::json`) in the note of the file, only when it was asked for: `prov.json` and `--report` carry it.
fn note_dad_delay(made: &mut Made, json: Option<String>) {
    let Some(v) = json.and_then(|t| mzlab_core::json::parse(t.as_bytes()).ok()) else {
        return;
    };
    let item = ("dad_delay".to_string(), v);
    match &mut made.file {
        Some(Value::Obj(o)) => o.push(item),
        _ => made.file = Some(Value::Obj(vec![item])),
    }
}

/// A partial read in the record of the run (prov.json, report.json, flowrun/1): its cause among the warnings, its counts as the note of the file.
pub(crate) fn note_losses(made: &mut Made, lost: &Losses) {
    if lost.partial() {
        made.warnings.push(lost.cause.into());
        made.file = Some(lost.note());
    }
}

/// The loss `spectra.centroid` records: that of the reader that made its mzML copy (`read`), else that of the mzML it centroided (`cut`). The
/// centroids of a cut mzML are a whole file, so no later step has anything to say: its line is said here.
pub(crate) fn said_cut(read: Option<Losses>, cut: Losses, name: &str) -> Option<Losses> {
    if let Some(t) = cut.partial().then(|| cut.report(Path::new(name))).flatten() {
        crate::said::say(&t);
    }
    read.or(Some(cut))
}

/// A reused step reads nothing, so it says nothing: each file its record has as read in part is said again, once, in the words of the read.
pub(crate) fn say_reused(run: &Run) {
    let mut said: Vec<&str> = Vec::new();
    for (name, note) in run
        .activities
        .iter()
        .filter(|a| a.cached)
        .flat_map(|a| &a.files)
    {
        // `spectra.centroid` keeps the counts beside what it says of the centroids
        let note = note.get("lost").unwrap_or(note);
        let n = |k: &str| note.get(k).and_then(Value::f64).unwrap_or(0.0);
        let Some(cause) = note.get("cause").and_then(Value::str) else {
            continue;
        };
        // the text of the record beside a cache entry, which reads back as the same loss
        let record = format!(
            "{}\n{}\n{cause}\n{} {} {} {}\n",
            n("declared"),
            n("read"),
            n("traces"),
            n("headers"),
            n("detectors"),
            n("members")
        );
        if let Some(p) = crate::partial_read::from_text(&record).and_then(|k| k.partial)
            && !said.contains(&name.as_str())
        {
            said.push(name);
            crate::partial_read::restore(p, name, true);
        }
    }
}
