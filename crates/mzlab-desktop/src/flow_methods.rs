//! The route `flow/methods` of the app: the methods sheets of a run on the native engine, for the table and the workbook of the Flow page
//! (`flow/lazy/flow-button-methods.js`). On the site the same two functions are exports of the `flowtab` module.

use mzlab_core::step::json::registry_json;
use mzlab_core::zip::unpack;
use mzlab_core::Result;
use mzlab_feat::methods::sheets::{methods_tables, methods_workbook};
use mzlab_feat::store::Slice;
use mzlab_ops::run::table::core::tp_table_json;

/// The sheets of `flow report --sheet` and `--tables` for a run the page holds: the same functions, with the step registry of this build.
pub(crate) fn sheets(op: &str, body: &[u8]) -> Result<Vec<u8>> {
    let files = unpack(body).unwrap_or_default();
    let of = |name: &str| files.iter().find(|(n, _)| *n == name).map(|(_, b)| *b);
    let registry = registry_json(&mzlab_cli::flow::steps());
    let (run, samples, registry) = (
        of("report.json").unwrap_or_default(),
        of("samples.json"),
        Some(registry.as_bytes()),
    );
    // the table a `tp.link` of the run left: its products add two sheets; a table without the block, or damaged, adds none, as in the CLI
    let products = of("table.mzfeat").and_then(|t| {
        let samples = std::str::from_utf8(samples.unwrap_or_default()).ok()?;
        tp_table_json(&mut Slice(t), t.len() as u64, samples, "").ok()
    });
    let products = products.as_deref().map(str::as_bytes);
    match op {
        "sheet" => methods_workbook(run, samples, registry, products),
        _ => methods_tables(run, samples, registry, products).map(String::into_bytes),
    }
}
