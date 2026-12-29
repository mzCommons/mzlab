"""`ion fit` in the site: `iso_fit` of the isotope .wasm (mzlab-spectrum-wasm, through Node: tests/isofit_wasm_node.js) gives the bytes of the app's rpc op `isofit` and of
`mzlab-cli ion fit` on invented spectra, the .xlsx workbook through `iso_fit_bytes`, the SVG figure and a batch (parity_iso_fit_out.rs) (a unit-resolution profile, high-resolution centroids, an element outside the core isotope table), and the same error key for a
request the function refuses (crates/mzlab-desktop/tests/parity_iso_fit.rs runs the three and takes the .wasm leg from MZLAB_ISOFIT_WASM_PKG).
Skipped on a machine without cargo, wasm-bindgen or node; in CI (GITHUB_ACTIONS) those are required and a missing one fails. Run by the `rest` shards of test.yml."""
import os
import subprocess
from pathlib import Path

from cargo_util import run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


def test_the_site_the_app_and_the_cli_give_the_same_comparison(tmp_path):
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(tmp_path / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-spectrum-wasm")))
    for test, n in (("parity_iso_fit", 2), ("parity_iso_fit_out", 1), ("parity_iso_sim", 1)):
        r = subprocess.run(["cargo", "test", "--locked", "-p", "mzlab-desktop", "--test", test], cwd=ROOT, capture_output=True, encoding="utf-8", env={**os.environ, "MZLAB_ISOFIT_WASM_PKG": str(tmp_path / "pkg")})
        assert r.returncode == 0, f"cargo test {test} exited {r.returncode}:\n{r.stdout[-3000:]}\n{r.stderr[-6000:]}"
        assert f"{n} passed" in r.stdout, r.stdout[-2000:]
