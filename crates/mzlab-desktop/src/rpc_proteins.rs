//! `lr_proteins` {names, fid, query}: the protein groups of the runs `names` and their amounts, with the FASTA file `fid` (`mzlab_core::proteins`, the functions
//! of the CLI and of the site). It is a peptide search over several runs, so it has the board of `rpc_pepsearch.rs`: one at a time, `_at` and `_stop` are its own.

use std::io::{Read, Write};
use std::sync::Mutex;

use mzlab_core::pepsearch::route::Proteins;
use mzlab_core::proteins::{table, Study};
use mzlab_core::routes::Query;
use mzlab_core::{Error, Result};
use serde_json::Value;

use crate::engine::State;
use crate::rpc::{io_error, text, Answer};
use crate::rpc_pepsearch::Job;

/// The mzIdentML and the mzTab of the last study, compressed: tens of MB for each run as text, a tenth of it here.
#[derive(Default)]
pub(crate) struct Exports(Mutex<Vec<(&'static str, Vec<u8>)>>);

fn packed(told: impl FnOnce(&mut dyn FnMut(&str))) -> Result<Vec<u8>> {
    let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
    let mut wrong = None;
    told(&mut |piece| {
        if let Err(e) = z.write_all(piece.as_bytes()) {
            wrong = Some(io_error(&e));
        }
    });
    wrong.map_or(Ok(()), Err)?;
    z.finish().map_err(|e| io_error(&e))
}

impl State {
    /// `_csv` {body, table} is a table of an answer, `_file` {format} an export of the last study: `mzid` or `mztab`.
    pub(crate) fn proteins(&self, op: &str, p: &Value) -> Result<Answer> {
        let word = |key: &str| p[key].as_str().unwrap_or("");
        match op {
            "lr_proteins_csv" => text(table::csv(word("body"), word("table"))?),
            "lr_proteins_file" => self.protein_file(word("format")),
            _ => {
                let job = self.peptides.begin();
                let answer = self.studied(p, &job);
                self.peptides.end(&job);
                answer
            }
        }
    }

    fn protein_file(&self, format: &str) -> Result<Answer> {
        let g = self.exports.0.lock().unwrap_or_else(|e| e.into_inner());
        let Some((_, z)) = g.iter().find(|(f, _)| *f == format) else {
            return Err(Error::new("err.request.badValue")
                .with("name", "format")
                .with("value", format));
        };
        let mut out = String::new();
        let read = flate2::read::GzDecoder::new(z.as_slice()).read_to_string(&mut out);
        read.map_err(|e| io_error(&e))?;
        text(out)
    }

    fn studied(&self, p: &Value, job: &Job) -> Result<Answer> {
        let fid = p["fid"].as_u64().and_then(|n| u32::try_from(n).ok());
        let fasta = self.picked(fid.unwrap_or(0))?.path;
        let bytes = std::fs::read(&fasta).map_err(|e| io_error(&e))?;
        let file = fasta.file_name().unwrap_or_default().to_string_lossy();
        let proteins = Proteins {
            name: &file,
            bytes: &bytes,
        };
        let query = Query::parse(p["query"].as_str().unwrap_or(""));
        let mut study = Study::new(&query, &proteins)?;
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let names = p["names"].as_array().map_or(&[][..], Vec::as_slice);
        for (k, name) in names.iter().filter_map(Value::as_str).enumerate() {
            let mut run = self
                .open_index_file(name)
                .map_err(|_| Error::new("err.engine.index").with("name", name))?;
            job.run(k, names.len());
            study.add(name, &mut run, threads, &mut |done, all| {
                job.step(done, all)
            })?;
        }
        let found = study.finish()?;
        let files = vec![
            ("mzid", packed(|to| found.mzid_to(to))?),
            ("mztab", packed(|to| found.mztab_to(to))?),
        ];
        *self.exports.0.lock().unwrap_or_else(|e| e.into_inner()) = files;
        text(found.json())
    }
}
