//! `file unzip`: the mass-spectrometry files of a `.zip` (docs/agenti/zip-open.md); `file fetch`: public files from a link (docs/agenti/public-link.md). Their own table so the `file` table keeps its size.

use super::Entry;
#[cfg(target_family = "wasm")]
use crate::Outcome;

#[cfg(not(target_family = "wasm"))]
#[path = "../unzip_cmd.rs"]
mod unzip_cmd;
#[cfg(not(target_family = "wasm"))]
use unzip_cmd::unzip_run;
// In the wasm build the command exists in the help but runs nowhere.
#[cfg(target_family = "wasm")]
fn unzip_run(_: Vec<String>) -> Outcome {
    Outcome::fail("unknown command file unzip")
}

#[cfg(not(target_family = "wasm"))]
use crate::fetch_cmd::run as fetch_run;
#[cfg(target_family = "wasm")]
fn fetch_run(_: Vec<String>) -> Outcome {
    Outcome::fail("unknown command file fetch")
}

pub(crate) static TABLE: &[Entry] = &[Entry::new(
    "file unzip",
    "mzlab-cli file unzip FILE.zip --out DIR [--dry-run] [--force]   MS files of a .zip",
    unzip_run,
)
.schema("unzip-run/1")
.exits(&[0, 1, 2, 3, 4, 6]),
Entry::new(
    "file fetch",
    "mzlab-cli file fetch LINK (--dry-run | --out DIR) [--in FILE.zip] [--file NAME] [--all] [--force]   public files by link",
    fetch_run,
)
.schema("public-files/1")
.exits(&[0, 2, 3, 4, 5, 6])];
