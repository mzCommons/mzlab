//! The op `pfas` of `rpc`: the PFAS evidence panel of the Statistics (high resolution) tab. The twin of `rust-pfas.js`: the same `mzlab_feat::flow_pfas` calls over the
//! `.mzidx` of each file, so the `pfas/1` text is the one the site and `mzlab-cli table pfas` give byte for byte.

use mzlab_core::{Error, Result};
use mzlab_feat::flow_ms2::{json_params, Data};
use mzlab_feat::flow_pfas::{pfas_features, pfas_join, pfas_ms2_rows};
use serde_json::Value;

use crate::engine::State;
use crate::rpc::{map_file, text, Answer};

impl State {
    /// `pfas {params, table, names, slots}`: `params` is the JSON object of the panel, `table` the CSV `id,mz,rt` and one area of the features (as text), `slots` the files that hold the MS2
    /// scans and `names` the name of each one when the page opened it (else the name of the list slot of that number).
    pub(crate) fn op_pfas(&self, p: &Value) -> Result<Answer> {
        let params = json_params(p["params"].as_str().unwrap_or("{}"))?;
        let table = p["table"].as_str().unwrap_or("").as_bytes();
        let slots: Vec<u32> = p["slots"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| s.as_u64().map(|s| s as u32))
            .collect();
        let named: Vec<(u32, String)> = {
            let eng = self.eng.lock().unwrap_or_else(|e| e.into_inner());
            slots
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let given = p["names"][i].as_str().filter(|n| !n.is_empty());
                    let by_slot = || {
                        eng.lr_slot
                            .iter()
                            .find(|(_, v)| *v == s)
                            .map(|(n, _)| n.as_str())
                    };
                    (*s, given.or_else(by_slot).unwrap_or("").to_string())
                })
                .collect()
        };
        let features = pfas_features(&params, table)?;
        if features.is_empty() {
            return Err(Error::new("err.pfas.empty"));
        }
        let cap = mzlab_core::budget::MemBudget::mb(crate::ram::native_budget_mb()).cap();
        let (mut rows, mut n_files) = (Vec::new(), 0);
        for (slot, name) in named.iter().filter(|(_, n)| !n.is_empty()) {
            let Ok(path) = self.indexer()?.path(name) else {
                continue;
            };
            let Ok((mut map, size)) = map_file(&path) else {
                continue;
            }; // a file without an index is left out, as on the site
            rows.extend(pfas_ms2_rows(
                &params,
                table,
                &format!("{slot}.mzidx"),
                &mut Data::Blocks(&mut map, size),
                (size as usize, cap),
            )?);
            n_files += 1;
        }
        text(pfas_join(&params, table, &features, &rows, n_files)?)
    }
}
