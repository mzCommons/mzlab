"""The common routes answer the same in the desktop engine and in the engine .wasm (mzlab-wasm, through Node): crates/mzlab-desktop/tests/parity_routes.rs
sends one plan of routes to both on the same example and index; profile_hr_spectrum.rs does the same on a high-resolution profile file, profile_sparse_wiff.rs on sparse product-ion scans of a .wiff, parity_nominal_bin.rs `/api/spectrum` with `rebin=` (`spectrum get --bin`) on a unit-resolution profile, parity_spec_bg_profile.rs a background subtracted on a high-resolution profile, parity_ticbg.rs api/tic_background on a synthetic run with chemical background, parity_search.rs the answer of the search box (search/1). Skipped without cargo, wasm-bindgen or node."""
import os
import subprocess
from pathlib import Path

from cargo_util import build, wasm_leg

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


def run(*a, env=None):
    r = subprocess.run(a, cwd=ROOT, capture_output=True, encoding="utf-8", env=env)
    # the tail of both streams goes into the failure: cargo test prints the panic on stdout/stderr and a bare exit status hides it in CI
    assert r.returncode == 0, f"{' '.join(a)} exited {r.returncode}:\n{r.stdout[-3000:]}\n{r.stderr[-6000:]}"
    return r


def test_the_app_and_the_wasm_give_the_same_answers(tmp_path):
    build("--target", "wasm32-unknown-unknown", "-p", "mzlab-wasm", "-p", "mzlab-rotte-wasm", "-p", "mzlab-estimate-wasm", "-p", "mzlab-ticfondo-wasm", "-p", "mzlab-mobility-wasm", "-p", "mzlab-dad-wasm", "-p", "mzlab-raw-wasm", "-p", "mzlab-rawxic-wasm", "-p", "mzlab-rawscan-wasm", "-p", "mzlab-rawms2-wasm", "-p", "mzlab-rawiso-wasm", "-p", "mzlab-rawchecks-wasm", "-p", "mzlab-rawcomp-wasm", "-p", "mzlab-specpeak-wasm", "-p", "mzlab-specions-wasm", "-p", "mzlab-search-wasm", "-p", "mzlab-reflist-wasm", "-p", "mzlab-cmdfuzzy-wasm", "-p", "mzlab-calc-wasm", "-p", "mzlab-ion-wasm", "-p", "mzlab-cascadefig-wasm", runner=run)
    for crate in ("mzlab_wasm", "mzlab_rotte_wasm", "mzlab_estimate_wasm", "mzlab_ticfondo_wasm", "mzlab_mobility_wasm", "mzlab_raw_wasm", "mzlab_rawxic_wasm", "mzlab_rawscan_wasm", "mzlab_rawms2_wasm", "mzlab_rawiso_wasm", "mzlab_rawchecks_wasm", "mzlab_rawcomp_wasm", "mzlab_specpeak_wasm", "mzlab_specions_wasm", "mzlab_search_wasm", "mzlab_reflist_wasm", "mzlab_cmdfuzzy_wasm", "mzlab_calc_wasm", "mzlab_ion_wasm", "mzlab_cascadefig_wasm"):   # the engine and its lazy modules (statistics, Data and Flow routes; api/tic_background; api/rawinfo, api/rawxic, api/specsum, api/rawscan, api/rawiso, api/specpeak and api/search), side by side in one folder
        run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(tmp_path / "pkg"), f"target/wasm32-unknown-unknown/release/{crate}.wasm")
    run("cargo", "test", "--locked", "-p", "mzlab-desktop", "--test", "parity_cascade_figure", "--test", "parity_routes", "--test", "profile_hr_spectrum", "--test", "profile_sparse_wiff", "--test", "parity_ticbg", "--test", "parity_mobility", "--test", "parity_reflist", "--test", "parity_cmd_fuzzy", "--test", "parity_search", "--test", "parity_flow_defaults", "--test", "parity_molecules", "--test", "parity_estimate", "--test", "parity_union", "--test", "parity_layout", "--test", "parity_carryover", "--test", "parity_mapcascade", "--test", "parity_nominal_bin", "--test", "parity_nominal_blank", "--test", "parity_spec_bg_two", "--test", "parity_spec_bg_profile", env={**os.environ, "MZLAB_WASM_PKG": str(tmp_path / "pkg")})
