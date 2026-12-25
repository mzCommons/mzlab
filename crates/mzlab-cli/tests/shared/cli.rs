//! Shared: `mzlab-cli` run in the folder of the tests.

use std::process::{Command, Output};

pub fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(args)
        .output()
        .unwrap()
}
