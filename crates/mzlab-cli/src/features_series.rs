//! The CSV of a series of files (`features`) with the plan (`--dry-run`) and the report (`--report`) of the run: indexes in a folder the caller owns,
//! detection and alignment in parallel by `par`, the rows counted per file for the report.

use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use mzlab_core::budget::{Hashing, MemBudget, WriteAt};
use mzlab_core::error::Result;
use mzlab_core::json::Out;
use mzlab_ops::run::feat::run;
use mzlab_ops::run::table::core::{samples_json, table_file};

use crate::open;

/// Writes the aligned table straight to disk in `tmp` so it does not sit in RAM beside `Aligned` and the CSV.
struct FileSink {
    out: std::io::BufWriter<std::fs::File>,
    pos: u64,
}

impl FileSink {
    fn create(path: &Path) -> Result<Self> {
        let f = std::fs::File::create(path).map_err(|e| crate::emit::output_error(path, e))?;
        Ok(Self {
            out: std::io::BufWriter::new(f),
            pos: 0,
        })
    }
}

impl WriteAt for FileSink {
    fn write_at(&mut self, off: u64, data: &[u8]) -> Result<()> {
        if off != self.pos {
            self.out.seek(SeekFrom::Start(off)).map_err(crate::io)?;
            self.pos = off;
        }
        self.out.write_all(data).map_err(crate::io)?;
        self.pos += data.len() as u64;
        Ok(())
    }
}

/// The CSV of the series `files`, indexes kept in `tmp` (the caller owns it: WASI has no temporary folder).
pub fn features(files: &[PathBuf], params: &str, tmp: &Path) -> Result<String> {
    features_of(files, &vec![String::new(); files.len()], params, tmp)
}

/// `features` of the samples `labels` name: `NAME@ID` is the sample `ID` of the dataset `files[k]`, an empty label the first (or only) sample.
pub fn features_of(
    files: &[PathBuf],
    labels: &[String],
    params: &str,
    tmp: &Path,
) -> Result<String> {
    features_full(files, labels, params, tmp).map(|(csv, _)| csv)
}

/// `features-plan/1` of the series (`features --dry-run`): the indexes are made in `tmp`, nothing is detected.
pub fn features_plan_of(
    files: &[PathBuf],
    labels: &[String],
    params: &str,
    tmp: &Path,
) -> Result<String> {
    let idxs: Vec<PathBuf> = (0..files.len())
        .map(|k| tmp.join(format!("{k}.mzidx")))
        .collect();
    let recipe = crate::par::index_only(files, labels, &idxs, params)?;
    crate::par::features_report::plan_text(&recipe, &idxs, files, labels)
}

/// `features_of` and the `features-report/1` of the run (`--report`).
pub fn features_full(
    files: &[PathBuf],
    labels: &[String],
    params: &str,
    tmp: &Path,
) -> Result<(String, String)> {
    let idxs: Vec<PathBuf> = (0..files.len())
        .map(|k| tmp.join(format!("{k}.mzidx")))
        .collect();
    let (recipe, detected, weak) = crate::par::index_and_detect(files, labels, &idxs, params)?;
    let mut series = crate::par::Series(detected, weak);
    let n_files = mzlab_feat::slabs::Stored::count(&series);
    let mut origin = mzlab_feat::store::Origin::default();
    let mut rows = Vec::with_capacity(n_files);
    for k in 0..n_files {
        let (meta, n) = mzlab_feat::slabs::meta_rows_of(&mut series, k)?;
        origin.add_inputs(mzlab_feat::store::origin_from_meta(&meta));
        rows.push(n);
    }
    eprintln!("align {} file(s)", files.len());
    let table_path = tmp.join("aligned.mzfeat");
    let mut sink = Hashing::new(FileSink::create(&table_path)?);
    let budget = MemBudget::mb(mzlab_core::budget_auto::native_auto_mb());
    let aligned = run::align_to_par(
        &mut series,
        &budget,
        &recipe,
        &|k| open(&idxs[k]),
        &mut sink,
    );
    // Free per-file detections and weak candidates before parsing the aligned table and building CSV.
    drop(series);
    aligned?;
    let (mut file_sink, table_len, table_sha) = sink.finish();
    file_sink.out.flush().map_err(crate::io)?;
    drop(file_sink);
    let mut list = Out::default();
    list.raw("{\"files\":[");
    for (k, (name, sha)) in origin.inputs.iter().enumerate() {
        list.raw(if k > 0 { ",{\"name\":" } else { "{\"name\":" })
            .str(name)
            .raw(",\"sha256\":")
            .str(sha)
            .raw("}");
    }
    list.raw("]}");
    let samples = samples_json(&list.0)?;
    let polarity = recipe.detect.polarity.map_or(1, i32::from);
    let mut table_file_in = std::fs::File::open(&table_path)
        .map_err(|e| crate::error_text::unread(&table_path.display().to_string(), &e))?;
    let csv = table_file(
        &mut table_file_in,
        table_len,
        &samples,
        "",
        &table_sha,
        polarity,
        "full",
    );
    drop(table_file_in);
    let _ = std::fs::remove_file(&table_path);
    let csv = csv?;
    let report = crate::par::features_report::report_text(&recipe, &idxs, files, labels, &rows);
    Ok((csv, report))
}
