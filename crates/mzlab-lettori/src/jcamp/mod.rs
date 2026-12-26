//! Mass spectra written as labelled text (docs/agenti/jcamp.md): `.jpf`, which MassCenter of JEOL exports, and JCAMP-DX (`.jdx`, `.dx`, `.jcamp`), the open format of IUPAC.
//! `lines`: the lines of a file of any size; `text`: the labels, the blocks and the points; `header`: what the labels say of the instrument; `reader`: the `Reader`.
mod header;
mod lines;
pub mod reader;
mod text;

use mzlab_core::error::Error;

/// A file with no spectrum that can be read; `detail` is for the CLI.
fn broken(detail: impl std::fmt::Display) -> Error {
    Error::new("err.file.jcampDamaged").with("detail", detail)
}
