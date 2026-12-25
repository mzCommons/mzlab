//! Shared: `mzlab-cli` run in a folder.

use std::path::Path;
use std::process::{Command, Output};

pub fn cli(args: &[&str], at: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(args)
        .current_dir(at)
        .output()
        .unwrap()
}
