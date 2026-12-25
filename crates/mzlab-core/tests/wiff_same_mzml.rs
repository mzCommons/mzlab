//! The mzML of the synthetic SCIEX pairs of `tools/wiff_riferimento.py` (invented numbers) has the same SHA-256 in the engine's `.wiff` reader (this crate)
//! and in the one of the `sciex` readers module (`mzlab-lettori`, `estesi`, which includes this file): step 3 of taking the reader out of the engine .wasm
//! (#5528). Needs python3 (`MZLAB_GOLDEN_STRICT=1` fails instead of skipping).

#![allow(clippy::disallowed_methods)]

use std::path::Path;
use std::process::Command;

use mzlab_core::budget::sha256_hex;

mod conv_help;

/// (pair, sample, centroid, hash of the mzML without the release version); both builds must give exactly these. `dadmetodo` is left out on purpose: the module
/// (and the app, which links the readers with `estesi`) adds the DAD header fields to its `method/1` (`method_wiff/extended.rs`), the engine does not.
const SAME: &[(&str, usize, bool, &str)] = &[
    (
        "fill_time",
        0,
        false,
        "75f93c193bbf3a8c2f124caf0881b03b4dc6a1effbf1e85f33f4dff27ff70da9",
    ),
    (
        "one",
        0,
        false,
        "a7d53433b94f9201bc45738305e0c6bf38a0bfaad8dee328e1c11569593d8426",
    ),
    (
        "ida",
        0,
        false,
        "af8ff1b6f2a5edba7c07a4f9cb8c6d7d7ef47bdae0ddd2c4fc04b38e559cafed",
    ),
    (
        "energia",
        0,
        false,
        "e1ed2b200d2f8b969e5b5477e1c64e6c9c30ddac60f4e42960109cc618ed9d45",
    ),
    (
        "serie",
        0,
        false,
        "85fb0369e81e9c8d03e74e5e5b7c0a8853e08d89a32a7c2a994ca4b307dc533d",
    ),
    (
        "two",
        1,
        false,
        "f19ab9bbeb173cf13d3a009c69a0a60be9fefcd0adf1405956ed2b71a5f78aff",
    ),
    (
        "two",
        0,
        true,
        "52ca63b7fcef4a45f9f09e5063f472e78a8135c74f84cd523a38d7ac9763a51c",
    ),
];

fn hash(dir: &Path, name: &str, c: usize, centroid: bool) -> String {
    let out = conv_help::mzml_wiff(dir, name, c, centroid);
    // the version of mzLab is written in the software entries (one more for centroids) and in the conversion report: it changes at every release, the rest must not
    let v = env!("CARGO_PKG_VERSION");
    let text = String::from_utf8_lossy(&out)
        .replace(
            &format!("<software id=\"mzlab\" version=\"{v}\">"),
            "<software id=\"mzlab\" version=\"V\">",
        )
        .replace(
            &format!("<software id=\"mzlab-centroids\" version=\"{v}\">"),
            "<software id=\"mzlab-centroids\" version=\"V\">",
        )
        .replace(
            &format!("&quot;version&quot;:&quot;{v}&quot;"),
            "&quot;version&quot;:&quot;V&quot;",
        );
    sha256_hex(text.as_bytes())
}

#[test]
fn synthetic_wiff_gives_the_same_mzml_in_both_builds() {
    let dir = std::env::temp_dir().join(format!("mzlab_wiff_same_{}", std::process::id()));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ok = Command::new("python3")
        .arg(root.join("tools/wiff_riferimento.py"))
        .arg(&dir)
        .output()
        .ok()
        .filter(|o| o.status.success());
    if ok.is_none() {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 not available"
        );
        eprintln!("SKIP wiff_same_mzml: python3 not available");
        return;
    }
    let got: Vec<String> = SAME
        .iter()
        .map(|&(n, c, k, _)| hash(&dir, n, c, k))
        .collect();
    let _ = std::fs::remove_dir_all(&dir);
    let want: Vec<&str> = SAME.iter().map(|s| s.3).collect();
    assert!(got == want, "mzML hashes changed: {got:#?}");
}
