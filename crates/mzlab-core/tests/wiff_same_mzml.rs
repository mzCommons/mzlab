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
        "one",
        0,
        false,
        "179bff5c1ad43cc8cab8f5116358a9a00f3ed41b5b3960e19d27544512c00120",
    ),
    (
        "ida",
        0,
        false,
        "1aaddae468c24eddb7eca7018f1be7d758c87bafafad93de8af11b90ebf5e04d",
    ),
    (
        "energia",
        0,
        false,
        "47b12b860d5849405d124e4b46c452ea6bccc1c468cba5b66a82d5cd56371d9b",
    ),
    (
        "serie",
        0,
        false,
        "a966372e444d26e4637986a46ce1f81899c99ffe1a78180e214454f933d9b767",
    ),
    (
        "two",
        1,
        false,
        "5c935f56504c038cdc6e3acf4ab795bc376aee6a0ae5fb8ea6f757d6856c681e",
    ),
    (
        "two",
        0,
        true,
        "83c5f3d5e4c86687c864fab88d814c63426814adc98e01113db9a624f6d9e567",
    ),
];

fn hash(dir: &Path, name: &str, c: usize, centroid: bool) -> String {
    let out = conv_help::mzml_wiff(dir, name, c, centroid);
    // the version of mzLab is written twice (software and conversion report): it changes at every release, the rest must not
    let v = env!("CARGO_PKG_VERSION");
    let text = String::from_utf8_lossy(&out)
        .replace(
            &format!("<software id=\"mzlab\" version=\"{v}\">"),
            "<software id=\"mzlab\" version=\"V\">",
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
