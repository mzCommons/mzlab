//! Puts the inputs of a `flow/run` plan into its staging folder: the text the page holds (a sample list) is written, `b64:` + base64 (a private `.mzsus` the page read
//! from the libraries folder) is decoded to its bytes, `installed:ID` is linked to the library file (`flow_installed.rs`), a file registered with the app is linked.
//! Used by `flow_run`, `flow_reuse` and `flow_live`.

use std::path::Path;

use mzlab_core::flow::FileInput;
use mzlab_core::{Error, Result};
use serde_json::Value;

use crate::libraries::Folder;
use installed::{file_of, PREFIX};

#[path = "flow_installed.rs"]
mod installed;

/// Standard base64 (RFC 4648, padding optional, whitespace ignored) to bytes; None for any other character.
pub(crate) fn from_base64(text: &str) -> Option<Vec<u8>> {
    let (mut out, mut acc, mut bits) = (Vec::with_capacity(text.len() / 4 * 3), 0u32, 0u32);
    for c in text
        .bytes()
        .filter(|c| !c.is_ascii_whitespace() && *c != b'=')
    {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// Puts each input of the plan into `dir`: the text the page sent for it in `texts` (a sample list the page holds, `{name: text}`), the installed library that text
/// names (`installed:ID`, looked up in `libs`), else a link to the file registered with the app (`held`); a name that is none of them is `err.flow.input.missing`.
pub(crate) fn stage_inputs(
    inputs: &[&FileInput],
    texts: &Value,
    held: &dyn Fn(&str) -> Option<std::path::PathBuf>,
    libs: &Folder,
    dir: &Path,
) -> Result<()> {
    for f in inputs {
        let name = crate::store::clean(&f.name)?;
        let to = dir.join(name);
        let missing = || Error::new("err.flow.input.missing").with("input", name);
        let path = match texts[name].as_str() {
            Some(t) => match t.strip_prefix(PREFIX) {
                Some(id) => file_of(libs, id, name, &f.sha256)?,
                None => {
                    let bytes = match t.strip_prefix("b64:") {
                        Some(b) => from_base64(b).ok_or_else(missing)?,
                        None => t.as_bytes().to_vec(),
                    };
                    clear(&to)?;
                    std::fs::write(&to, bytes).map_err(|e| crate::rpc::io_error(&e))?;
                    continue;
                }
            },
            None => held(name).ok_or_else(missing)?,
        };
        clear(&to)?;
        crate::flow_run::link(&path, &to).map_err(|e| crate::rpc::io_error(&e))?;
    }
    Ok(())
}

/// Takes away what an earlier staging left at `to`. Writing or copying over it would go through the link into the file of the user.
fn clear(to: &Path) -> Result<()> {
    match std::fs::remove_file(to) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(crate::rpc::io_error(&e)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn stage(name: &str, texts: &Value, dir: &Path) -> Result<()> {
        let f = FileInput {
            name: name.into(),
            ..Default::default()
        };
        stage_inputs(&[&f], texts, &|_| None, &Folder::new(dir.join("libs")), dir)
    }

    #[test]
    fn a_b64_input_is_staged_as_its_bytes() {
        let dir = std::env::temp_dir().join(format!("mzlab-flow-b64-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let texts = json!({ "imported-X.mzsus": "b64:AP+AAQL+", "bad.mzsus": "b64:A*" });
        stage("imported-X.mzsus", &texts, &dir).unwrap();
        assert_eq!(
            std::fs::read(dir.join("imported-X.mzsus")).unwrap(),
            [0, 255, 128, 1, 2, 254]
        );
        assert_eq!(from_base64("TWE=").unwrap(), b"Ma");
        assert!(stage("bad.mzsus", &texts, &dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_input_the_page_sent_as_text_needs_no_registering() {
        let dir = std::env::temp_dir().join(format!("mzlab-flow-in-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let texts = json!({ "samples.json": "{\"schema\":\"samples/1\"}" });
        stage("samples.json", &texts, &dir).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("samples.json")).unwrap(),
            "{\"schema\":\"samples/1\"}"
        );
        let e = stage("a.mzML", &texts, &dir).unwrap_err();
        assert_eq!(e.key, "err.flow.input.missing");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A plan is staged again at every change: the text or the library that takes the place of a linked library must not be written through the link.
    #[test]
    fn staging_again_never_writes_into_an_installed_library() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        std::fs::create_dir_all(dir.join("libs")).unwrap();
        let lib = dir.join("libs/pack.mzlib");
        std::fs::write(&lib, "a package").unwrap();
        let installed = json!({ "pack.mzlib": "installed:f:pack.mzlib" });
        let staged = || std::fs::read_to_string(dir.join("pack.mzlib")).unwrap();
        for _ in 0..2 {
            stage("pack.mzlib", &installed, dir).unwrap();
            assert_eq!(staged(), "a package");
        }
        stage("pack.mzlib", &json!({ "pack.mzlib": "a text" }), dir).unwrap();
        assert_eq!(staged(), "a text");
        assert_eq!(std::fs::read_to_string(&lib).unwrap(), "a package");
    }
}
