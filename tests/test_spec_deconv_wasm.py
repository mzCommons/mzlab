"""`spectrum get --deconvolve` in the site: `spec_deconv` of its lazy .wasm (mzlab-spectrum-wasm, through Node: tests/specdeconv_wasm_node.js) gives the bytes of the app's rpc op
`specdeconv`, of `mzlab_core::specdeconv` and of `mzlab-cli spectrum get --deconvolve` on an invented high-resolution spectrum, and the same error key for a refused request
(crates/mzlab-desktop/tests/parity_spec_deconv.rs runs them and takes the .wasm leg from MZLAB_DECONV_WASM_PKG).
Skipped on a machine without cargo, wasm-bindgen or node; in CI (GITHUB_ACTIONS) those are required and a missing one fails."""
import os
import subprocess
from pathlib import Path

from cargo_util import run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


def test_the_site_the_app_and_the_cli_give_the_same_clusters(tmp_path):
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(tmp_path / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-spectrum-wasm")))
    r = subprocess.run(["cargo", "test", "--locked", "-p", "mzlab-desktop", "--test", "parity_spec_deconv"], cwd=ROOT, capture_output=True, encoding="utf-8", env={**os.environ, "MZLAB_DECONV_WASM_PKG": str(tmp_path / "pkg")})
    assert r.returncode == 0, f"cargo test exited {r.returncode}:\n{r.stdout[-3000:]}\n{r.stderr[-6000:]}"
    assert "2 passed" in r.stdout, r.stdout[-2000:]
