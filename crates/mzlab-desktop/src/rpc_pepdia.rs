//! `lr_dia` {names, fid, query}: the peptides of the library or FASTA file `fid` in the DIA runs `names` (`mzlab_core::pepdia::route`, the function of the CLI
//! and of the site). It has the board of `rpc_pepsearch.rs`: one at a time, `lr_pepsearch_at` and `_stop` are its own, in thousandths of the work.

use mzlab_core::pepdia::route::{extraction, Run};
use mzlab_core::pepdia::table;
use mzlab_core::pepsearch::route::Proteins;
use mzlab_core::routes::Query;
use mzlab_core::{Error, Result};
use serde_json::Value;

use crate::engine::State;
use crate::rpc::{io_error, text, Answer};
use crate::rpc_pepsearch::Job;

impl State {
    /// `_csv` {body, table} is a table of an answer.
    pub(crate) fn dia(&self, op: &str, p: &Value) -> Result<Answer> {
        let word = |key: &str| p[key].as_str().unwrap_or("");
        if op == "lr_dia_csv" {
            return text(table::csv(word("body"), word("table"))?);
        }
        let job = self.peptides.begin();
        let answer = self.extracted(p, &job);
        self.peptides.end(&job);
        text(answer?)
    }

    fn extracted(&self, p: &Value, job: &Job) -> Result<String> {
        let fid = p["fid"].as_u64().and_then(|n| u32::try_from(n).ok());
        let path = self.picked(fid.unwrap_or(0))?.path;
        let bytes = std::fs::read(&path).map_err(|e| io_error(&e))?;
        let known = Proteins {
            name: &path.file_name().unwrap_or_default().to_string_lossy(),
            bytes: &bytes,
        };
        let mut runs = vec![];
        let names = p["names"].as_array().map_or(&[][..], Vec::as_slice);
        for name in names.iter().filter_map(Value::as_str) {
            let routes = self
                .open_index_file(name)
                .map_err(|_| Error::new("err.engine.index").with("name", name))?;
            runs.push(Run {
                name: name.to_string(),
                routes,
            });
        }
        if runs.is_empty() {
            return Err(Error::new("err.pepdia.noDia"));
        }
        let query = Query::parse(p["query"].as_str().unwrap_or(""));
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        extraction(&mut runs, &query, &known, threads, &mut |done| {
            job.step((1000.0 * done).round() as usize, 1000)
        })
    }
}
