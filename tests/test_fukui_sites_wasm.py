"""The changed sites against the reactivity of the parent in the browser: `fukui_sites` of the interp .wasm (through Node) gives the bytes of
`mzlab-cli mol fukui-sites --json` and of tests/dati/fukui_sites.json (which the app route `feat/interp/fukui_sites` reads too,
crates/mzlab-desktop/tests/fukui_sites.rs), as the object and as the table; a sites/1 that is not one is a keyed error.
Skipped without cargo, wasm-bindgen or node on a local machine; in CI it fails instead."""
import json
import subprocess
from pathlib import Path

import pytest
from cargo_util import cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
FX = json.loads((ROOT / "tests" / "dati" / "fukui_sites.json").read_text(encoding="utf-8"))
SITES = str(ROOT / FX["sites"])
REATT = str(ROOT / FX["reactivity"])
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("interp")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"),
        str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "interp")))
    return d / "pkg"


def site(pkg, *extra):
    return run("node", str(ROOT / "tests" / "fukui_sites_node.js"), str(pkg), SITES, REATT, *extra).stdout


def test_the_object_through_wasm_equals_the_cli_and_the_fixture(pkg):
    got = site(pkg)
    assert got == FX["json"]
    assert cli("mol", "fukui-sites", SITES, "--reactivity", REATT, "--json").stdout.rstrip("\n") == got


def test_the_table_through_wasm_equals_the_cli_and_the_fixture(pkg):
    got = site(pkg, "csv")
    assert got == FX["table"]
    assert cli("mol", "fukui-sites", SITES, "--reactivity", REATT).stdout == got


def test_a_file_that_is_not_a_sites_1_is_a_keyed_error(pkg):
    r = subprocess.run(["node", str(ROOT / "tests" / "fukui_sites_node.js"), str(pkg), REATT, REATT],
                       cwd=ROOT, capture_output=True, encoding="utf-8")
    assert r.returncode == 1 and "error.fukuisites.sites" in r.stderr, r.stderr
