//! `feat/interp/fukui_sites`: the classes of sites of a run (`sites/1`) beside the condensed Fukui f(-) of its parent (`reatt/1`), as the table or as
//! `fukui-sites/1` (`csv: true` for the table). The same bytes as the interp `.wasm` (`fukui_sites`) and `mzlab-cli mol fukui-sites`.

use mzlab_core::Result;
use serde_json::Value;

use mzlab_feat::interp::fukui_sites::{fukui_sites_csv, fukui_sites_json};

use crate::rpc::{text, Answer};

/// `{sites, reactivity, csv}`: the two texts of the run, the answer as the table or as the object.
pub(crate) fn route(p: &Value) -> Result<Answer> {
    let s = |k: &str| p[k].as_str().unwrap_or("");
    let (sites, reatt) = (s("sites"), s("reactivity"));
    text(if p["csv"].as_bool().unwrap_or(false) {
        fukui_sites_csv(sites, reatt)?
    } else {
        fukui_sites_json(sites, reatt)?
    })
}
