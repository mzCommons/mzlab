"""The library match in the site: `MatchSet.matchText` of the library .wasm (mzlab-lib-wasm, through Node: tests/libmatch_wasm_node.js) gives the bytes of the app's `libmatch` rpc op and of
`mzlab-cli spectrum match` on synthetic libraries (crates/mzlab-desktop/tests/parity_libmatch.rs runs the three and takes the .wasm leg from MZLAB_LIBMATCH_WASM_PKG).
Skipped on a machine without cargo, wasm-bindgen or node; in CI (GITHUB_ACTIONS) those are required and a missing one fails. Run by the `rest` shards of test.yml."""
import os
import subprocess
from pathlib import Path

from cargo_util import run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


def test_the_site_the_app_and_the_cli_give_the_same_match(tmp_path):
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(tmp_path / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-lib-wasm")))
    r = subprocess.run(["cargo", "test", "--locked", "-p", "mzlab-desktop", "--test", "parity_libmatch"], cwd=ROOT, capture_output=True, encoding="utf-8", env={**os.environ, "MZLAB_LIBMATCH_WASM_PKG": str(tmp_path / "pkg")})
    assert r.returncode == 0, f"cargo test exited {r.returncode}:\n{r.stdout[-3000:]}\n{r.stderr[-6000:]}"
    assert "4 passed" in r.stdout, r.stdout[-2000:]
