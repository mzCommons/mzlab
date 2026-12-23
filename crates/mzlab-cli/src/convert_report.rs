//! What `mzlab-cli file convert` says of each file it converted: spectra and `conversion/1` read back from the head of the mzML (so a file taken from the cache is
//! described the same way) and the `--report` JSON, one object per input.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::Outcome;
use mzlab_core::json::Out;

/// What every item of `convert/1` says of its sample, in a real run and in a dry run alike.
#[derive(Clone)]
pub(crate) struct Info {
    /// The plan label of the sample (`NAME`, or `NAME@ID`).
    pub(crate) label: String,
    pub(crate) sample_id: Option<u32>,
    /// the id of the reader that takes the dataset (`sciex-wiff`, `thermo-raw`, ...), `None` when no reader recognises it
    pub(crate) reader: Option<&'static str>,
    pub(crate) input_bytes: u64,
    pub(crate) empty: bool,
}

/// The keys every item has, after its own first ones.
fn info_keys(o: &mut Out, i: &Info) {
    o.raw(",\"label\":").str(&i.label);
    o.raw(",\"sample_id\":");
    match i.sample_id {
        Some(id) => o.int(i64::from(id)),
        None => o.raw("null"),
    };
    o.raw(",\"reader\":");
    match i.reader {
        Some(r) => o.str(r),
        None => o.raw("null"),
    };
    o.raw(",\"input_bytes\":").int(i.input_bytes as i64);
    o.raw(if i.empty {
        ",\"empty\":true"
    } else {
        ",\"empty\":false"
    });
}

/// One input of the conversion as `--report` writes it.
pub(crate) enum Item {
    /// A dry run: the file that would be written.
    Planned {
        input: String,
        output: String,
        info: Box<Info>,
        rename: Option<String>,
    },
    Done {
        input: String,
        output: String,
        info: Box<Info>,
        sha256: String,
        spectra: usize,
        seconds: f64,
        skipped: bool,
        conv: Option<String>,
        /// `method/1.warnings`: key and place of what the reader could not read.
        notes: Vec<(String, String)>,
        /// With `--peaks mzlab`: the centroids flagged (merged, saturated).
        flagged: Option<(usize, usize)>,
        /// A partial read as the record of the run has it, once the scans were read (declared, read, cause, scans with a damaged header, lost detectors).
        lost: Option<Lost>,
        /// The spectrum-type decision (always, for a file written by this version); boxed so that `Done` stays within the size gap of `Failed`.
        spectrum_type: Option<Box<str>>,
        /// The detector delay applied (`dad_delay` JSON), only when `--dad-delay` was given.
        dad_delay: Option<Box<str>>,
        /// Why the file got a name other than the plain one (a clash, the `K-` prefix of the default naming, an unsafe sample name with `--name sample`).
        rename: Option<String>,
    },
    /// A file that failed (a dry run: that will fail); its `info` carries the plan label of the sample.
    Failed {
        input: String,
        info: Box<Info>,
        cause: String,
    },
    /// An mzML met inside an input folder: left aside, with the reason.
    Left { input: String, reason: String },
}

/// The centroids flagged (merged, saturated) of our own peak picking on the input `label`, from the note of its file in the record of the run (a file
/// taken from the cache keeps the note of the run that wrote it).
pub(crate) fn flagged_of(run: &mzlab_core::flow::Run, label: &str) -> Option<(usize, usize)> {
    let note = run
        .activities
        .iter()
        .flat_map(|a| &a.files)
        .find(|(n, _)| n == label)?;
    let n = |k: &str| note.1.get(k).and_then(|v| v.f64()).map(|x| x as usize);
    Some((n("merged")?, n("saturated")?))
}

/// The spectrum-type decision (`spectrum=..; written=..; basis=..`) of the input `label`, from the note of its file in the record of the run.
pub(crate) fn spectrum_type_of(run: &mzlab_core::flow::Run, label: &str) -> Option<Box<str>> {
    let note = run
        .activities
        .iter()
        .flat_map(|a| &a.files)
        .find(|(n, _)| n == label)?;
    note.1.get("spectrum_type")?.str().map(Box::from)
}

/// The partial read (declared, read, cause) of the input `label`, from the note of its file in the record of the run: counted once the scans were read,
/// so it holds the scans left out because their data do not decode, which the `conversion/1` of the header, written before them, cannot.
pub(crate) fn lost_of(run: &mzlab_core::flow::Run, label: &str) -> Option<Lost> {
    let note = run
        .activities
        .iter()
        .flat_map(|a| &a.files)
        .find(|(n, _)| n == label)?;
    let n = |k: &str| note.1.get(k).and_then(|v| v.f64()).map(|x| x as usize);
    let cause = note.1.get("cause").and_then(|v| v.str())?.to_string();
    let more = |k: &str| n(k).map_or(0, |x| x as u32);
    Some((
        n("declared")?,
        n("read")?,
        cause,
        more("headers"),
        more("detectors"),
    ))
}

/// A partial read as the record of the run has it: scans declared, read, the cause key, scans with a damaged header, detectors the file does not give.
pub(crate) type Lost = (usize, usize, String, u32, u32);

/// The read step through the head of an mzML.
const CHUNK: u64 = 1 << 20;

/// Number of spectra, the `conversion/1` document and the `method/1.warnings` entries of the mzML at `path`. Both sit in the header before the first spectrum, after the `method/1`
/// document, which can be many MiB: the head is read until the `spectrumList` opening (or the `chromatogramList`, or the end), not a fixed size.
pub(crate) fn head_of(path: &Path) -> (usize, Option<String>, Vec<(String, String)>) {
    let mut bytes = Vec::new();
    if let Ok(mut f) = File::open(path) {
        loop {
            let from = bytes.len().saturating_sub(64);
            match (&mut f).take(CHUNK).read_to_end(&mut bytes) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            let new = &bytes[from..];
            let end = |m: &[u8]| new.windows(m.len()).position(|w| w == m);
            if let Some(i) = end(b"<spectrumList count=\"") {
                // the count closes within a few bytes of its opening
                if new[i..].iter().skip(21).any(|&b| b == b'"') {
                    break;
                }
            } else if end(b"<chromatogramList").is_some() {
                break;
            }
        }
    }
    let text = String::from_utf8_lossy(&bytes);
    let spectra = text
        .split_once("<spectrumList count=\"")
        .and_then(|(_, r)| r.split_once('"'))
        .and_then(|(n, _)| n.parse().ok())
        .unwrap_or(0);
    let conv = text
        .split_once("name=\"mzLab conversion/1\" value=\"")
        .and_then(|(_, r)| r.split_once('"'))
        .map(|(v, _)| mzlab_core::method::xml_unescape(v));
    (spectra, conv, notes_of(&text))
}

/// The `warnings` of the `method/1` document in the head `text` of an mzML, as (key, place).
fn notes_of(text: &str) -> Vec<(String, String)> {
    let Some(doc) = text
        .split_once("name=\"mzLab method/1\" value=\"")
        .and_then(|(_, r)| r.split_once('"'))
        .map(|(v, _)| mzlab_core::method::xml_unescape(v))
        .and_then(|v| mzlab_core::json::parse(v.as_bytes()).ok())
    else {
        return Vec::new();
    };
    let s = |a: &mzlab_core::json::Value, k: &str| {
        a.get(k)
            .and_then(|v| v.str())
            .unwrap_or_default()
            .to_string()
    };
    doc.get("warnings")
        .map(|a| a.arr())
        .unwrap_or_default()
        .iter()
        .map(|a| (s(a, "key"), s(a, "place")))
        .filter(|(k, _)| !k.is_empty())
        .collect()
}

/// A partial read is written and said, never passed for a whole one: one warning line per file with its counts.
pub(crate) fn partial_lines(items: &[Item]) -> String {
    items
        .iter()
        .filter_map(|i| match i {
            Item::Done {
                input, conv, lost, ..
            } => lost
                .clone()
                .or_else(|| {
                    conv.as_deref()
                        .and_then(partial_of)
                        .map(|(d, r, c)| (d, r, c, 0, 0))
                })
                .map(|(declared, read, cause, heads, detectors)| {
                    // an MRM sample counts its cycles (`unit` of its `conversion/1`), every other its scans
                    let unit = match conv
                        .as_deref()
                        .and_then(|c| mzlab_core::json::parse(c.as_bytes()).ok())
                        .and_then(|d| d.get("unit").and_then(|u| u.str().map(str::to_string)))
                    {
                        Some(u) if u == "cycles" => "MRM cycles",
                        Some(u) if u == "streams" => "streams of the container",
                        _ => "scans",
                    };
                    let heads = if heads > 0 {
                        format!(", {heads} with a damaged header")
                    } else {
                        String::new()
                    };
                    let detectors = if detectors > 0 {
                        format!(", detectors not read: {detectors}")
                    } else {
                        String::new()
                    };
                    format!(
                        "warning: {input}: partial read, {read} of {declared} {unit}{heads}{detectors} ({cause})\n"
                    )
                }),
            _ => None,
        })
        .collect()
}

/// One stderr line per input with centroids flagged merged: a notice (`warn.centroid.merged`), not an answer, that leaves the exit code alone.
pub(crate) fn merged_lines(items: &[Item]) -> String {
    let text = crate::error_text::catalog_text("warn.centroid.merged").unwrap_or_default();
    items
        .iter()
        .filter_map(|i| match i {
            Item::Done {
                input,
                flagged: Some((m, _)),
                ..
            } if *m > 0 => Some(format!(
                "warning: {input}: {m} centroids merged: {text} (warn.centroid.merged)\n"
            )),
            _ => None,
        })
        .collect()
}

/// The scans declared and read and the cause key when the `conversion/1` document `conv` says the read was partial.
pub(crate) fn partial_of(conv: &str) -> Option<(usize, usize, String)> {
    let doc = mzlab_core::json::parse(conv.as_bytes()).ok()?;
    if doc.get("partial").and_then(|p| p.bool()) != Some(true) {
        return None;
    }
    let n = |k: &str| doc.get(k).and_then(|v| v.f64()).unwrap_or(0.0) as usize;
    let cause = doc.get("loss").and_then(|s| s.str()).unwrap_or_default();
    Some((n("declared"), n("read"), cause.to_string()))
}

/// The keys of a written file read back from its mzML: `conversion`, `warnings`, `centroids`, `spectrum_type`.
fn done_tail(
    o: &mut Out,
    (conv, notes): (Option<&str>, &[(String, String)]),
    flagged: Option<(usize, usize)>,
    (spectrum_type, dad_delay): (Option<&str>, Option<&str>),
) {
    if let Some(c) = conv {
        o.raw(",\"conversion\":").raw(c);
    }
    o.raw(",\"warnings\":[");
    for (i, (k, d)) in notes.iter().enumerate() {
        o.raw(if i > 0 { ",{\"key\":" } else { "{\"key\":" });
        o.str(k).raw(",\"place\":").str(d).raw("}");
    }
    o.raw("]");
    if let Some((m, s)) = flagged {
        o.raw(",\"centroids\":{\"merged\":").int(m as i64);
        o.raw(",\"saturated\":").int(s as i64).raw("}");
    }
    if let Some(t) = spectrum_type {
        o.raw(",\"spectrum_type\":").str(t);
    }
    if let Some(d) = dad_delay {
        o.raw(",\"dad_delay\":").raw(d);
    }
}

/// The `convert/1` document (`--report FILE`, and the stdout of `--json`): `{"schema","dry_run":false,"out","items":[...]}` with, per input,
/// `{input, output, sha256, spectra, seconds, skipped, rename (when an automatic rename was made, with either naming), conversion, warnings}` (`centroids` {merged, saturated} with `--peaks mzlab`, `spectrum_type`) or `{input, error, cause, label}`.
pub(crate) fn report(items: &[Item], out: &Path, dry: bool) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"convert/1\",\"dry_run\":")
        .raw(if dry { "true" } else { "false" })
        .raw(",\"out\":")
        .str(&out.display().to_string())
        .raw(",\"items\":[");
    for (i, it) in items.iter().enumerate() {
        o.raw(if i > 0 { ",\n" } else { "\n" });
        match it {
            Item::Planned {
                input,
                output,
                info,
                rename,
            } => {
                o.raw("{\"input\":").str(input);
                o.raw(",\"output\":").str(output);
                info_keys(&mut o, info);
                if let Some(r) = rename {
                    o.raw(",\"rename\":").str(r);
                }
                o.raw("}");
            }
            Item::Done {
                input,
                output,
                info,
                sha256,
                spectra,
                seconds,
                skipped,
                conv,
                notes,
                flagged,
                spectrum_type,
                rename,
                dad_delay,
                ..
            } => {
                o.raw("{\"input\":").str(input);
                o.raw(",\"output\":").str(output);
                info_keys(&mut o, info);
                o.raw(",\"sha256\":").str(sha256);
                o.raw(",\"spectra\":").int(*spectra as i64);
                o.raw(",\"seconds\":").num((seconds * 1e3).round() / 1e3);
                o.raw(",\"skipped\":")
                    .raw(if *skipped { "true" } else { "false" });
                if let Some(r) = rename {
                    o.raw(",\"rename\":").str(r);
                }
                done_tail(
                    &mut o,
                    (conv.as_deref(), notes),
                    *flagged,
                    (spectrum_type.as_deref(), dad_delay.as_deref()),
                );
                o.raw(&crate::convert_read_report::member(it));
                o.raw("}");
            }
            Item::Left { input, reason } => {
                o.raw("{\"input\":").str(input);
                o.raw(",\"skipped\":true,\"reason\":").str(reason).raw("}");
            }
            Item::Failed { input, info, cause } => {
                o.raw("{\"input\":").str(input);
                let key = cause.split(' ').next().unwrap_or_default();
                o.raw(",\"error\":").str(key);
                o.raw(",\"cause\":").str(cause);
                info_keys(&mut o, info);
                o.raw("}");
            }
        }
    }
    o.raw("\n]}\n");
    o.0
}

/// The `--set` pairs of a compression kind (the three choices of the download dialog): standard = zlib, smallest = zlib and MS-Numpress, none = raw arrays.
pub(crate) fn compression_sets(kind: &str) -> Result<[String; 2], String> {
    let o = mzlab_core::mzmlwrite::compression_options(kind)
        .ok_or_else(|| format!("--compression {kind}: expected standard, smallest or none"))?;
    let (z, n) = (o.livello, o.numpress);
    Ok([format!("conv.zlib_level={z}"), format!("conv.numpress={n}")])
}

/// A failure of `convert` with its own code and a hint (its `error/1` key is the generic one of the code).
pub(crate) fn fail(code: u8, msg: &str, hint: &str) -> Outcome {
    Outcome {
        code,
        stdout: Vec::new(),
        stderr: format!("error: {msg}\nhint: {hint}\n"),
        error: None,
    }
}

/// One `note:` line per entry the readers could not read (`method/1.warnings`), as the Method window lists it; the samples of one dataset repeat the same note: said once.
fn note_lines(items: &[Item]) -> String {
    let mut lines: Vec<String> = Vec::new();
    for i in items {
        if let Item::Done { input, notes, .. } = i {
            for (k, d) in notes {
                let line = format!("note: {input}: {}\n", crate::error_text::method_note(k, d));
                if !lines.contains(&line) {
                    lines.push(line);
                }
            }
        }
    }
    lines.concat()
}

fn output_names(items: &[Item]) -> String {
    items
        .iter()
        .filter_map(|i| match i {
            Item::Done { output, .. } => Some(format!("{output}\n")),
            Item::Failed { .. } | Item::Left { .. } | Item::Planned { .. } => None,
        })
        .collect()
}

fn conversion_counts(items: &[Item]) -> (usize, usize, usize, bool) {
    let (mut skipped, mut converted, mut failed) = (0, 0, 0);
    let mut changed = false;
    for item in items {
        match item {
            Item::Done { skipped: true, .. } => skipped += 1,
            Item::Done { .. } | Item::Planned { .. } => converted += 1,
            Item::Left { .. } => {}
            Item::Failed { cause, .. } => {
                failed += 1;
                changed |= cause.split_whitespace().next() == Some("err.file.gone");
            }
        }
    }
    (skipped, converted, failed, changed)
}

/// The last lines on stderr and the code: every file written, or the number that failed.
pub(crate) fn summary(items: &[Item], out: &Path, json: bool) -> Outcome {
    let (skipped, converted, failed, changed) = conversion_counts(items);
    // what the readers could not read (`method/1.warnings`), one note per entry, as the Method window lists it
    let notes = note_lines(items);
    let partial = partial_lines(items);
    let notes = notes + &crate::convert::delay::spectrum_lines(items) + &merged_lines(items);
    let hint = if changed {
        "wait for the acquisition or copy to finish, then try again"
    } else if converted + skipped == 0 {
        NONE_WRITTEN
    } else {
        RETRY
    };
    let (mut code, stderr) = if failed == 0 {
        (
            if partial.is_empty() { 0 } else { 3 },
            format!(
                "{notes}{partial}done: {converted} converted, {skipped} skipped; outputs in {}\n",
                out.display()
            ),
        )
    } else {
        let causes: String = items
            .iter()
            .filter_map(|i| crate::convert::failure_line(i, out))
            .collect();
        let total = items.len();
        let line = format!(
            "error: {failed} of {total} failed ({converted} converted, {skipped} skipped)\n"
        );
        (
            1,
            notes + &partial + &causes + &line + &format!("hint: {hint}\n"),
        )
    };
    let error = if let Some(cause) = items.iter().find_map(crate::convert::output_cause) {
        let failed = Outcome::fail_error(
            &mzlab_core::Error::new("err.cli.out")
                .with("path", out.display())
                .with("detail", crate::error_text::human(cause)),
        );
        code = failed.code;
        failed.error
    } else {
        (failed > 0).then(|| {
            let counts = [failed, items.len(), converted, skipped];
            let message = format!(
                "{failed} of {} failed ({converted} converted, {skipped} skipped)",
                items.len()
            );
            let mut error = failure(&counts, message, hint);
            if changed {
                code = crate::exit::GROWING;
                error.key = "err.file.gone".into();
            }
            error
        })
    };
    Outcome {
        code,
        stdout: if json {
            report(items, out, false)
        } else {
            output_names(items)
        }
        .into_bytes(),
        stderr,
        error,
    }
}

/// The hint of a run that wrote nothing.
const NONE_WRITTEN: &str = "no file was written; the lines above say why for each file";
/// The hint of a run in which some files failed.
const RETRY: &str = "the other files are written; run again to retry the failed ones, the converted ones are skipped";

/// The structured failure of a conversion with failed files: counts (`failed`, `total`, `converted`, `skipped`) as parameters, its own message and hint.
pub(crate) fn failure(n: &[usize; 4], message: String, hint: &str) -> Box<crate::Failure> {
    let names = ["failed", "total", "converted", "skipped"];
    Box::new(crate::Failure {
        key: crate::exit::generic_key(1).to_string(),
        params: names
            .iter()
            .zip(n)
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        hint: hint.to_string(),
        message,
        ..crate::Failure::default()
    })
}

/// `--report PATH`: the `convert/1` document written there; `Some(outcome)` (exit 6) when the file cannot be written.
pub(crate) fn write_report(path: Option<&Path>, items: &[Item], out: &Path) -> Option<Outcome> {
    let path = path?;
    crate::emit::save(path, report(items, out, false).as_bytes())
        .err()
        .map(|e| Outcome::fail_error(&e))
}
