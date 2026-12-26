//! What the readers of the small exchange formats (feature `misc`) share: their two refusals.

use mzlab_core::error::Error;

const DAMAGED: &str = "err.file.exchangeDamaged";

/// A file with nothing that can be read; `detail` is for the CLI.
pub fn broken(detail: impl std::fmt::Display) -> Error {
    Error::new(DAMAGED).with("detail", detail)
}

/// `e` with the name of the file, when it is the refusal of `broken`: the message of the page says which file.
pub fn named(e: Error, name: &str) -> Error {
    if e.key == DAMAGED {
        e.with("name", name)
    } else {
        e
    }
}
