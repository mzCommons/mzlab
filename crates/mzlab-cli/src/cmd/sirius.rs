//! The `sirius` commands: the SIRIUS 6 open on this computer. A native build only: the browser build has no network client.

use super::Entry;
#[cfg(target_family = "wasm")]
use crate::Outcome;
use mzlab_core::error::Result;

#[cfg(not(target_family = "wasm"))]
#[path = "../sirius_send.rs"]
pub mod delivery;
#[cfg(not(target_family = "wasm"))]
#[path = "../sirius_read.rs"]
pub mod results;
#[cfg(not(target_family = "wasm"))]
#[path = "../sirius_cmd.rs"]
mod run;

/// The result tables of the SIRIUS open on this computer, for `table attrib --from-sirius`.
#[cfg(not(target_family = "wasm"))]
pub(crate) fn result_tables(name: Option<&str>, port: Option<u16>) -> Result<Vec<String>> {
    let service = delivery::Service::find(port, delivery::port_file().as_deref())?;
    Ok(service.results(name)?.files)
}
#[cfg(target_family = "wasm")]
pub(crate) fn result_tables(_: Option<&str>, _: Option<u16>) -> Result<Vec<String>> {
    Err(mzlab_core::error::Error::new("err.sirius.closed"))
}

#[cfg(not(target_family = "wasm"))]
use run::{send, status};
#[cfg(target_family = "wasm")]
fn status(_: Vec<String>) -> Outcome {
    Outcome::fail("unknown command sirius status")
}
#[cfg(target_family = "wasm")]
fn send(_: Vec<String>) -> Outcome {
    Outcome::fail("unknown command sirius send")
}

pub(crate) static TABLE: &[Entry] = &[
    Entry::new(
        "sirius status",
        "mzlab-cli sirius status [--port N]   state",
        status,
    )
    .schema("sirius-status/1")
    .exits(&[0, 1, 2, 6]),
    Entry::new(
        "sirius send",
        "mzlab-cli sirius send FILE|- [--name NAME] [--dry-run] [--port N]   to SIRIUS",
        send,
    )
    .schema("sirius-send/1")
    .exits(&[0, 1, 2, 4, 6]),
];
