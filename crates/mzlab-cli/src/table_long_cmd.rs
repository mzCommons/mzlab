//! `mzlab-cli table long`: the attribution table (`attrib/1`) as CSV or TSV for other programs. The bytes are those of the browser (`flow_package` `long`)
//! and of the app (`flow/package`): one engine, `mzlab_ops::flowpkg::long`.

use mzlab_core::error::Error;
use mzlab_ops::flowpkg::{self, long, Role};

use super::Entry;
use crate::{extract, Outcome};

const HELP: &str = "mzlab-cli table long: the attribution table as CSV or TSV for other programs.

usage: mzlab-cli table long FILE --kind areas|cells|candidates|decisions|fbmn [--table NAME] [--tsv] [--out PATH]

  FILE          an attrib/1 document (`table attrib --out FILE`) or a package of `flow save`
  --kind K      areas (one row per table row, one area column per file), cells (one line per row and file, with its state), candidates (the name
                shown, then its alternatives), decisions, or fbmn (the integer of row ID, FEATURE_ID and SCANS with its row_uid)
  --table NAME  the table, when a package holds the attribution of more than one
  --tsv         tabs instead of commas
  --out PATH    write there instead of the standard output
UTF-8, decimal point, the unit in the column name. An empty cell is a file with no peak, 0 is a measured zero. A text a spreadsheet would run as a
formula gets a leading '.
exit: 0 done; 2 usage; 3 FILE or --kind is not valid; 4 FILE is missing; 5 the package has no such table; 6 PATH cannot be written

example: mzlab-cli table long result.flowpkg --kind areas --out areas.csv";

pub(super) const ENTRY: Entry = Entry::new(
    "table long",
    "mzlab-cli table long FILE --kind areas|cells|candidates|decisions|fbmn [--table NAME] [--tsv] [--out PATH]   attribution CSV",
    run,
)
.exits(&[0, 2, 3, 4, 5, 6]);

/// The `attrib/1` in `bytes`: the document itself, or the one of `table` in a package.
fn document(bytes: Vec<u8>, table: Option<&str>) -> Result<Vec<u8>, Error> {
    if !bytes.starts_with(b"PK") {
        return Ok(bytes);
    }
    let mut docs = flowpkg::read(&bytes)?.parts;
    docs.retain(|p| p.role == Role::Attrib);
    let stem = |n: &str| n.trim_end_matches(".mzfeat").to_string();
    let found = match table {
        Some(t) => docs
            .iter()
            .position(|p| p.name == format!("{}.json", stem(t))),
        None if docs.len() == 1 => Some(0),
        None => None,
    };
    let names: Vec<&str> = docs
        .iter()
        .map(|p| p.name.trim_end_matches(".json"))
        .collect();
    match found {
        Some(i) => Ok(docs.swap_remove(i).bytes),
        None => Err(Error::new("err.pack.flowTable").with("tables", names.join(", "))),
    }
}

pub fn run(args: Vec<String>) -> Outcome {
    let p = match extract::parse(args, &["--kind", "--table", "--out"], &["--tsv"]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let ([file], Some(kind)) = (&p.pos[..], p.get("--kind")) else {
        return Outcome::fail("table long needs one file and --kind");
    };
    let text = super::table_row_cmd::read(std::path::Path::new(file))
        .and_then(|b| document(b, p.get("--table")))
        .and_then(|b| long::write(&b, kind, p.flag("--tsv")));
    match text {
        Ok(t) => crate::emit(t, &p.out()),
        // the engine names the member `attrib`: here it is the file given
        Err(e) if e.key == "err.pack.flowMember" => Outcome::fail_error(
            &Error::new(e.key)
                .with("path", file.as_str())
                .with("format", "attrib/1"),
        )
        .with_hint("make it with `table attrib --out FILE`, or give a package of `flow save`"),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "table_long_cmd_tests.rs"]
mod tests;
