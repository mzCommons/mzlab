//! `mzlab-cli table spectra`: the MS2 spectra of the rows of a feature table as an `.mgf` (GNPS2) or a SIRIUS `.ms`. The bytes are those of the browser
//! (`export_ms2` of `table`) and of the app (`feat/table` `ms2`): one engine, `mzlab_ops::run::table::core::ms2_file`.

use std::path::{Path, PathBuf};

use mzlab_core::budget::sha256_hex;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::Out;
use mzlab_feat::store::{read_table_from, Slice};
use mzlab_ops::run::table::core;

use super::table_row_cmd::{index_path, opener, read, samples_of, series_names};
use super::Entry;
use crate::{extract, Outcome};

pub const HELP: &str = "mzlab-cli table spectra: the MS2 spectra of the rows of a feature table as one file for GNPS2 (.mgf) or SIRIUS 6 (.ms).

usage: mzlab-cli table spectra TABLE.mzfeat --index DIR [--format mgf|unit|sirius] [--samples FILE.json] [--set NAME=VALUE...] [--dry-run] [--json] [--out PATH]

  TABLE.mzfeat  a feature table; it is read and never changed
  --index DIR   the folder with the `.mzidx` of every file of the table, named after it (`a.mzML` -> `a.mzidx`; build them with `file index`),
                or the --out folder of `flow run`
  --format F    mgf (default; FEATURE_ID and SCANS are the row id), sirius (the SIRIUS .ms, one `feature_<row id>` per row), or unit (the MGF of a
                unit-resolution table: the window of a scan decides alone, and a comment gives the tolerance)
  --samples F   a samples/1 document, as in `table row` (default: proposed from the file names); it says which files are blanks
  --set N=V     ms2_spectrum=best|consensus (one scan, default, or the consensus of the scans of the row); ms2_background=true|false (default false)
  --dry-run     make the file in memory, print table-spectra/1 and write nothing
  --json        print table-spectra/1 (rows, spectra written, polarity, the index of each file, size and SHA-256) instead of the file; without --out it holds the file in `text`
  --out PATH    write the file there

One spectrum per row that has an MS2, the best scan of the ion of the row. The polarity is the one of the table, else the one of its files. `table attrib --return`
puts the results of the two programs back on the rows.
Exit codes: 0 ok; 1 no row has an MS2 spectrum (err.tablems2.none), nothing is written; 2 usage; 4 a table, a samples file or the index of a file is missing or unreadable (the raw file is named); 6 --out cannot be written.";

/// The catalog entry (in `features::TABLE`, after `table attrib`).
pub(super) const ENTRY: Entry = Entry::new(
    "table spectra",
    "mzlab-cli table spectra TABLE --index DIR [--format mgf|unit|sirius] [--json]   MS2 for GNPS2, SIRIUS",
    run,
)
.schema("table-spectra/1")
.exits(&[0, 1, 2, 4, 6]);

struct Job {
    table: PathBuf,
    index: PathBuf,
    kind: String,
    samples: Option<PathBuf>,
    /// The two keys of the view spec the engine reads for a spectrum.
    spec: String,
    dry: bool,
    json: bool,
    out: Option<PathBuf>,
}

/// `--set` as the view spec of the engine; empty when nothing was set, as the page sends it.
fn spec_of(p: &extract::Parsed) -> std::result::Result<String, String> {
    let mut o = Out::default();
    for one in p.all("--set") {
        o.raw(if o.0.is_empty() { "{" } else { "," });
        match one.split_once('=') {
            Some(("ms2_spectrum", v @ ("best" | "consensus"))) => o.raw("\"ms2_spectrum\":").str(v),
            Some(("ms2_background", v @ ("true" | "false"))) => o.raw("\"ms2_background\":").raw(v),
            _ => {
                return Err(format!(
                "--set takes ms2_spectrum=best|consensus or ms2_background=true|false, not {one}"
            ))
            }
        };
    }
    if !o.0.is_empty() {
        o.raw("}");
    }
    Ok(o.0)
}

fn job(args: Vec<String>) -> std::result::Result<Option<Job>, String> {
    let valued = ["--index", "--format", "--samples", "--set", "--out"];
    let json = args.iter().any(|a| a == "--json");
    let Some(p) = extract::parse(args, &valued, &["--dry-run"])? else {
        return Ok(None);
    };
    let table = match p.pos.as_slice() {
        [t] => PathBuf::from(t),
        [] => return Err("table spectra needs a table".into()),
        _ => return Err("table spectra takes one table".into()),
    };
    let kind = p.get("--format").unwrap_or("mgf");
    if !["mgf", "unit", "sirius"].contains(&kind) {
        return Err(format!("--format takes mgf, unit or sirius, not {kind}"));
    }
    Ok(Some(Job {
        table,
        index: p
            .get("--index")
            .ok_or("table spectra needs --index DIR")?
            .into(),
        kind: kind.to_string(),
        samples: p.get("--samples").map(Into::into),
        spec: spec_of(&p)?,
        dry: p.flag("--dry-run"),
        json,
        out: p.out(),
    }))
}

/// The index of every file of the table; those that are not there are named together, by raw file.
fn indexes(dir: &Path, names: &[String]) -> Result<Vec<PathBuf>> {
    let paths: Vec<PathBuf> = names.iter().map(|n| index_path(dir, n)).collect();
    let away: Vec<&str> = names
        .iter()
        .zip(&paths)
        .filter(|(_, p)| !p.is_file())
        .map(|(n, _)| n.as_str())
        .collect();
    match paths.iter().find(|p| !p.is_file()) {
        None => Ok(paths),
        Some(first) => Err(crate::error_text::file_error(
            first.display(),
            format!("no index of {}", away.join(", ")),
        )),
    }
}

struct Made {
    text: String,
    doc: String,
    proposed: bool,
}

fn made(j: &Job) -> Result<Made> {
    let table = read(&j.table)?;
    let size = table.len() as u64;
    let (samples, proposed) = samples_of(j.samples.as_deref(), &table)?;
    let names = series_names(&table, &samples)?;
    let paths = indexes(&j.index, &names)?;
    let polarity = crate::flow_export::polarity_of(&table, &paths)?;
    let text = core::ms2_file(
        &mut Slice(&table),
        size,
        &samples,
        &j.spec,
        &sha256_hex(&table),
        polarity,
        if j.kind == "unit" {
            "mgf_unit"
        } else {
            &j.kind
        },
        opener(&j.index, &names),
    )?;
    let mark = if j.kind == "sirius" {
        ">compound"
    } else {
        "BEGIN IONS"
    };
    let spectra = text.lines().filter(|l| l.starts_with(mark)).count();
    if spectra == 0 {
        return Err(Error::new("err.tablems2.none"));
    }
    let rows = read_table_from(&mut Slice(&table), size)?.0.mz.len();
    let mut o = Out::default();
    o.raw("{\"schema\":\"table-spectra/1\",\"format\":")
        .str(&j.kind);
    o.raw(",\"polarity\":").int(i64::from(polarity));
    o.raw(",\"rows\":").int(rows as i64);
    o.raw(",\"spectra\":").int(spectra as i64);
    o.raw(",\"files\":[");
    for (k, (n, p)) in names.iter().zip(&paths).enumerate() {
        o.raw(if k > 0 { ",{\"file\":" } else { "{\"file\":" })
            .str(n);
        o.raw(",\"index\":").str(&p.display().to_string()).raw("}");
    }
    o.raw("],\"bytes\":").int(text.len() as i64);
    o.raw(",\"sha256\":").str(&sha256_hex(text.as_bytes()));
    if j.json && !j.dry && j.out.is_none() {
        o.raw(",\"text\":").str(&text);
    }
    o.raw("}\n");
    Ok(Made {
        text,
        doc: o.0,
        proposed,
    })
}

pub fn run(args: Vec<String>) -> Outcome {
    let j = match job(args) {
        Ok(Some(j)) => j,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let m = match made(&j) {
        Ok(m) => m,
        Err(e) => return Outcome::fail_error(&e),
    };
    let mut o = if j.dry || (j.json && j.out.is_none()) {
        Outcome::ok(m.doc.into_bytes())
    } else {
        let mut o = crate::emit(m.text, &j.out);
        if j.json && o.code == 0 {
            o.stdout = m.doc.into_bytes();
        }
        o
    };
    if m.proposed && o.code == 0 {
        o.stderr +=
            "note.table.row.samples: no --samples, the types and times come from the file names\n";
    }
    o
}

#[cfg(test)]
#[path = "table_spectra_cmd_tests.rs"]
mod tests;
