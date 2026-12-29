//! `mzlab-cli table products`: the table of the transformation products of a feature table (`tptab/1`).
//! The bytes are those of the app (`feat/table`, kind `tp_table`) and, with fewer than two series, of the browser (`tp_table`): one engine, `mzlab_ops::run::table::core`.

use mzlab_core::error::Result;
use mzlab_core::samples::{propose, to_json};
use mzlab_feat::store::table_names;
use mzlab_ops::run::table::core;

use super::table_row_cmd::{read, samples_of};
use super::Entry;
use crate::{extract, Outcome};

pub(super) const ENTRY: Entry = Entry::new(
    "table products",
    "mzlab-cli table products TABLE.mzfeat [--samples S.json]   transformation products",
    run,
)
.schema("tptab/1")
.exits(&[0, 1, 2, 4, 6]);

const HELP: &str = "mzlab-cli table products: the transformation products of a feature table (tptab/1).

usage: mzlab-cli table products TABLE.mzfeat [--samples FILE.json] [--json] [--out PATH]

  TABLE.mzfeat  a table with the products of `tp.link` (`flow run`); one without them is exit 1
  --samples F   a samples/1 document (`sample table`): types, series and times of the files; without it they are proposed from the file names (noted on stderr)
  --json        accepted: the answer is always JSON
  --out PATH    write there instead of the standard output

One row per product, per row formed and not explained, and for the parent: status, kinship, largest area, `tmax` (min), t0 and blank, areas in time.
An area is 0 where the file covers the row and has no peak, and `null` where the file did not measure it; `in_t0` and `in_blank` are `null` when none of those files measured it.
A treated sample with no time counts for the largest area and height, not for `series`: `untimed` is how many there are, `untimed_areas` their areas, and `tmax` is
`null` when the largest area is in one of them.
`tmax_over_half_life`: time of the maximum / half-life of the parent, per series, with median, min and max over the `n` series. A series whose maximum is its last
time is `still_rising`: its value is a lower bound, and `at_least` names the statistics that are lower bounds too. Absent when the parent does not decay.
With two or more series `time_series` names the series of each time and `groups` (groups/1) has the presence and the kinetics in each.
Exit codes: 0 ok; 1 the table has no products; 2 usage; 4 table or samples missing or unreadable; 6 --out cannot be written.";

/// The `samples/1` the names of the files propose, with their series: a product has a course in each.
pub(super) fn proposed_of(table: &[u8]) -> Result<String> {
    let names = table_names(&mut table.to_vec(), table.len() as u64)?;
    let files: Vec<_> = names
        .into_iter()
        .map(|n| (n, String::new(), String::new()))
        .collect();
    Ok(to_json(&propose(&files)))
}

pub(crate) fn answer(
    table: &std::path::Path,
    samples: Option<&std::path::Path>,
) -> Result<(String, bool)> {
    let table = read(table)?;
    let (samples, proposed) = match samples {
        Some(_) => samples_of(samples, &table)?,
        None => (proposed_of(&table)?, true),
    };
    let size = table.len() as u64;
    let text = core::tp_table_cond_json(&mut table.clone(), size, &samples, "", &samples, "")?;
    Ok((text + "\n", proposed))
}

fn run(args: Vec<String>) -> Outcome {
    let p = match extract::parse(args, &["--samples", "--out"], &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let [table] = p.pos.as_slice() else {
        return Outcome::fail("table products takes one table");
    };
    match answer(table.as_ref(), p.get("--samples").map(AsRef::as_ref)) {
        Err(e) => Outcome::fail_error(&e),
        Ok((t, proposed)) => {
            let mut o = crate::emit(t, &p.out());
            if proposed && o.code == 0 {
                o.stderr += "note.table.products.samples: no --samples, the types, series and times come from the file names\n";
            }
            o
        }
    }
}

#[cfg(test)]
#[path = "table_products_cmd_tests.rs"]
pub(super) mod tests;
