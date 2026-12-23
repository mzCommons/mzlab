//! The list of compounds of `quant targets` and `quant ion-ratio --targets`, as the user saved it.

use std::path::Path;

use mzlab_core::error::{Error, Result};

/// The bytes of the target list (`-`: the standard input).
pub(super) fn read(path: &Path) -> Result<Vec<u8>> {
    if path.as_os_str() == "-" {
        let input = crate::argv::read_input("-");
        return input.map_err(|e| super::input_error(Path::new("- (standard input)"), e));
    }
    std::fs::read(path).map_err(|e| super::input_error(path, e))
}

/// The list of compounds, a UTF-16 text (Excel's Unicode text) as UTF-8.
pub(super) fn read_targets(path: &Path) -> Result<Vec<u8>> {
    let raw = read(path)?;
    if !(raw.starts_with(&[0xFF, 0xFE]) || raw.starts_with(&[0xFE, 0xFF])) {
        return Ok(raw);
    }
    let text = crate::samples_import::table_text::decode_text(&raw);
    text.map(String::into_bytes).map_err(|msg| {
        Error::new("err.cli.file")
            .with("path", path.display().to_string())
            .with("detail", msg)
    })
}
