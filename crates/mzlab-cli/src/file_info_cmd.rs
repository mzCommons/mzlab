//! `mzlab-cli file info FILE...`: everything an agent asks first about a file, in one call (`file_info/1`): the container, its samples, the items summary
//! of `file items`, the channels of `file channels` and the experiment kind proposed for them. Each part is the very document its own command prints.

use std::path::{Path, PathBuf};

use mzlab_core::error::Result;
use mzlab_core::json::{Out, Value};
use mzlab_core::lr::Sample as LrSample;
use mzlab_core::readers::report;

use crate::extract::{self, Parsed};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli file info: what a file holds, in one call, as JSON (file_info/1): container, samples, the items summary, the channels and the proposed experiment kind.

usage: mzlab-cli file info FILE... [--sample LIST] [--out PATH]

  FILE        an mzML, or any single file the app reads (.raw, mzXML, .wiff, ...); several files give one entry each, in order
  --sample LIST the samples of a file with several (.wiff) to read in full, by their ids (1,3,5 or 2-4); default the first. Every sample is listed with
              its id, name and scans; only the ones read carry `items` (items/1), `channels` (channels/1) and `kind`; an id the file does not have: exit 5
  --out PATH  write there instead of the standard output
exit 1: with several files, one or more failed (the rest are read and written, `failed` lists each with its reason); a single unreadable file keeps exit 4";

fn size_of(p: &Path) -> String {
    std::fs::metadata(p)
        .ok()
        .filter(|m| m.is_file())
        .map_or("null".into(), |m| m.len().to_string())
}

type SampleDoc = (
    Option<u32>,
    String,
    String,
    Vec<(u32, String, usize)>,
    String,
    String,
);

/// The `method/1` the sample carries.
fn method_doc<R: mzlab_core::idxread::ReadAt>(
    m: &mut mzlab_core::mzmlhead::Mzml<R>,
    name: &str,
) -> Option<Value> {
    m.method(name, mzlab_core::method_fit::DOC_MAX as u64)
        .ok()
        .flatten()
        .and_then(|d| mzlab_core::json::parse(d.as_bytes()).ok())
}

/// `"acquired":..,"source_path":..,` of that document: ISO 8601 as the file states it and the path it had where it was acquired; `null` when the file has none.
fn origin_members(doc: Option<&Value>) -> String {
    let at = |k: &str| {
        let o = doc.and_then(|d| d.get("origin"));
        o.and_then(|o| o.get(k))
            .and_then(|v| v.str())
            .map(String::from)
    };
    let one = |v: Option<String>| v.map_or("null".to_string(), |t| extract::jstr(&t));
    let acquired = at("acquired").or_else(|| at("file_created"));
    format!(
        "\"acquired\":{},\"source_path\":{},",
        one(acquired),
        one(at("source_path"))
    )
}

/// One sample read in full: its identity and the members `items`, `channels`, `kind`, `read_report` (and `partial` when it was cut).
fn read_sample(file: &Path, id: Option<u32>) -> Result<SampleDoc> {
    let seen = crate::partial_read::count();
    extract::with_tmp("info", |tmp| {
        let mut s = extract::open_sample(file, id, tmp)?;
        let items = mzlab_core::lr::open_items(
            &mut s.routes.idx,
            &mut s.mzml,
            &s.name,
            &LrSample::default(),
        )?;
        let kind = s.routes.canali().experiment.clone();
        let method = method_doc(&mut s.mzml, &s.name);
        let origin = origin_members(method.as_ref());
        let warnings = method.as_ref().and_then(|d| d.get("warnings"));
        let version = warnings.and_then(|w| report::version_in(w.arr()));
        let first = crate::partial_read::since(seen).into_iter().next();
        let losses = first.as_ref().map_or(
            mzlab_core::readers::Losses::complete(s.routes.idx.scans.len()),
            |p| p.losses,
        );
        let made_centroids = s.routes.idx.source.get("centroids").is_some();
        let losses = losses
            .with_no_times(s.routes.idx.no_times())
            .with_reduced(made_centroids);
        let mut rep = Out::default();
        mzlab_core::json::write_value(&mut rep, &report::build(&losses, &[], version));
        let read_report = rep.0;
        let lost = first.map_or(String::new(), |p| {
            format!(",{}", crate::partial_read::json(&p))
        });
        let doc = format!(
                "{origin}\"items\":{},\"channels\":{},\"kind\":{{\"proposed\":{},\"reason\":{}}},\"read_report\":{read_report}{lost}",
                crate::items_cmd::document(&items, false)?,
                s.routes.canali().json(),
                extract::jstr(kind.proposed),
                extract::jstr(kind.reason),
            );
        Ok((
            s.sample,
            s.name.clone(),
            s.container.clone(),
            s.listing.clone(),
            s.note.clone(),
            doc,
        ))
    })
}

/// The `files[]` member of one file.
fn file_doc(file: &Path, want: &Option<Vec<u32>>) -> Result<(String, String)> {
    let mzml = extract::is_mzml(file);
    let ids: Vec<Option<u32>> = match want {
        Some(w) if !mzml => crate::sample_select::resolve(file, w)?
            .into_iter()
            .map(Some)
            .collect(),
        _ => vec![None],
    };
    let (mut read, mut notes, mut head) = (Vec::new(), String::new(), None);
    for id in ids {
        let doc = read_sample(file, id)?;
        notes += &doc.4;
        head.get_or_insert((doc.1, doc.2, doc.3));
        read.push((doc.0, doc.5));
    }
    let (name, container, listing) = head.unwrap_or_default();
    let mut o = Out::default();
    o.raw("{\"file\":")
        .str(&name)
        .raw(",\"container\":")
        .str(&container);
    o.raw(",\"size_bytes\":")
        .raw(&size_of(file))
        .raw(",\"samples\":[");
    if listing.is_empty() {
        // an mzML holds one sample
        o.raw(&format!(
            "{{\"id\":null,\"name\":{},{}}}",
            extract::jstr(&name),
            read[0].1
        ));
    }
    for (i, (id, sname, scans)) in listing.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" });
        o.raw(&format!(
            "{{\"id\":{id},\"name\":{},\"scans\":{scans}",
            extract::jstr(sname)
        ));
        // the sample read when none was asked for is the first one of the file
        let detail = read.iter().find(|(r, _)| *r == Some(*id));
        if let Some((_, d)) = detail {
            o.raw(",").raw(d);
        }
        o.raw("}");
    }
    o.raw("]}");
    Ok((o.0, notes))
}

type Args = (Parsed, Vec<PathBuf>, Option<Vec<u32>>);

fn args_of(args: Vec<String>) -> std::result::Result<Option<Args>, String> {
    let Some(p) = extract::parse(args, &["--sample", "--out"], &[])? else {
        return Ok(None);
    };
    let files: Vec<PathBuf> = p.pos.iter().map(PathBuf::from).collect();
    if files.is_empty() {
        return Err("file info needs a file".into());
    }
    let want = p
        .get("--sample")
        .map(|v| crate::sample_select::parse(v).map_err(|e| crate::error_text::human_error(&e)))
        .transpose()?;
    if want.is_some() && files.iter().any(|f| extract::is_mzml(f)) {
        return Err(
            "--sample is for a file of several samples (.wiff, ...), an mzML holds one".into(),
        );
    }
    Ok(Some((p, files, want)))
}

/// True when `err` is not about a single file (usage 2, unknown sample 5, unwritable output/cache 6) and must stop a batch at once.
pub(crate) fn fatal_in_batch(err: &mzlab_core::error::Error) -> Option<Outcome> {
    let o = crate::sample_select::fail(err);
    matches!(o.code, 2 | 5 | 6).then_some(o)
}

/// Builds the exit-1 outcome when a multi-file command finishes good entries and records failed ones (matching `convert_report.rs`).
pub(crate) fn batch_failed(
    body_without_close: String,
    notes: String,
    failed: &[(String, mzlab_core::error::Error)],
    ok: usize,
    total: usize,
    verb: &str,
    out: &Option<PathBuf>,
) -> Outcome {
    let mut stderr = notes;
    let mut bad = Vec::with_capacity(failed.len());
    for (path, err) in failed {
        let msg = crate::error_text::human_error(err);
        stderr += &format!("error: {path}: {msg}\n");
        bad.push(format!(
            "{{\"file\":{},\"error_key\":{},\"message\":{}}}",
            extract::jstr(path),
            extract::jstr(err.key),
            extract::jstr(&msg)
        ));
    }
    let summary = format!("{} of {total} failed ({ok} {verb})", failed.len());
    stderr += &format!("error: {summary}\n");
    let hint = if ok == 0 {
        "no file succeeded; the lines above say why for each file"
    } else {
        "the other files succeeded; check the failed files listed above"
    };
    let text = format!("{body_without_close},\"failed\":[{}]}}\n", bad.join(","));
    let emitted = crate::emit(text, out);
    if emitted.code != 0 {
        return emitted;
    }
    let error = Some(Box::new(crate::Failure {
        key: crate::exit::generic_key(1).to_string(),
        params: vec![
            ("failed".into(), failed.len().to_string()),
            ("total".into(), total.to_string()),
            ("ok".into(), ok.to_string()),
        ],
        hint: hint.into(),
        message: summary,
        ..crate::Failure::default()
    }));
    Outcome {
        code: 1,
        stdout: emitted.stdout,
        stderr,
        error,
    }
}

pub fn run(args: Vec<String>) -> Outcome {
    let (p, files, want) = match args_of(args) {
        Ok(Some(a)) => a,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let (mut docs, mut notes, mut failed) = (Vec::new(), String::new(), Vec::new());
    for f in &files {
        match file_doc(f, &want) {
            Ok((d, n)) => {
                docs.push(d);
                notes += &n;
            }
            Err(e) => {
                if let Some(fatal) = fatal_in_batch(&e) {
                    return fatal;
                }
                failed.push((f.display().to_string(), e));
            }
        }
    }
    if failed.is_empty() {
        let text = format!(
            "{{\"schema\":\"file_info/1\",\"files\":[{}]}}\n",
            docs.join(",")
        );
        let mut o = crate::emit(text, &p.out());
        if o.code == 0 {
            o.stderr = notes;
        }
        return o;
    }
    if files.len() == 1 {
        return crate::sample_select::fail(&failed[0].1);
    }
    let body = format!(
        "{{\"schema\":\"file_info/1\",\"files\":[{}]",
        docs.join(",")
    );
    batch_failed(
        body,
        notes,
        &failed,
        docs.len(),
        files.len(),
        "read",
        &p.out(),
    )
}

#[cfg(test)]
#[path = "file_info_tests.rs"]
mod tests;
