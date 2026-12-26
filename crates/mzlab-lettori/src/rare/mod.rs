//! The small formats of instruments that image a surface, count ions one by one or watch a gas (docs/agenti/rare.md): each file of this folder finds the runs of one format and decodes
//! their spectra, `plain` is the `Reader` of all of them. The layouts were worked out from public files and from the free programs the guide names; no code of theirs is used.
pub mod atomprobe;
pub mod cameca;
pub mod hyperion;
pub mod mibi;
mod plain;
pub mod quadstar;
pub mod shrimp;

use mzlab_core::error::Error;

/// A part of a file of `format` that is damaged or in a layout this program does not know; `detail` is for the CLI.
fn broken(format: &'static str, detail: impl std::fmt::Display) -> Error {
    Error::new("err.file.rareDamaged")
        .with("format", format)
        .with("detail", detail)
}

/// The text of a field of fixed width, up to its first zero.
fn latin1(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    let text: String = b[..end].iter().map(|&c| char::from(c)).collect();
    text.trim().to_string()
}
