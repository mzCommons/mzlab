"""The instrument log of a .raw in the site: `chromatogram` of the `thermo` readers module (through Node, the call `registroDi` of rust-nativo.js makes for the
Data view's «Instrument log» type) gives the bytes of `mzlab-cli raw log` on the synthetic .raw of the readers (example `synthetic` of mzlab-lettori, invented
numbers). That file has no status log: the TIC walks the same path and a series it lacks gives the same error key (the app leg is
crates/mzlab-desktop/tests/natregistry.rs). The instrument events (`method/1.log`, the document of the Method window) are those of `mzlab-cli raw events`
on a Thermo .raw and a Bruker .d with a log (app leg: natevents.rs). Skipped without cargo, wasm-bindgen or node on a local machine; fails in CI (wasm_leg)."""
import json
import subprocess
from pathlib import Path

import pytest
from cargo_util import cli, cli_argv, example_argv, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
MISSING = "status:Ion Source/Spray Voltage (kV)"

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def made(tmp_path_factory):
    d = tmp_path_factory.mktemp("rawlog")
    thermo = wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-lettori-wasm", "--no-default-features", "--features", "thermo")
    bruker = wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-lettori-wasm", "--no-default-features", "--features", "bruker")
    for name, wasm in (("thermo", thermo), ("bruker", bruker)):
        run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / name), str(wasm))
    run(*example_argv("mzlab-lettori", "synthetic", str(d / "syn"), features="tutte"))
    return d


def web(d, series, file="thermo/synt.raw", module="thermo"):
    return run("node", str(ROOT / "tests" / "raw_log_wasm_node.js"), str(d / module), str(d / "syn" / file), series).stdout


def test_the_wasm_and_the_cli_write_the_same_tic(made):
    native = cli("raw", "log", str(made / "syn" / "thermo" / "synt.raw"), "--series", "TIC").stdout.rstrip("\n")
    got = web(made, "TIC")
    assert not got.startswith("ERROR"), got
    assert got == native
    doc = json.loads(got)
    assert doc["id"] == "TIC" and doc["kind"] == "Tic" and len(doc["time"]) == len(doc["intensity"]) > 0


def test_a_series_the_file_lacks_is_the_same_error(made):
    argv = cli_argv("raw", "log", str(made / "syn" / "thermo" / "synt.raw"), "--series", MISSING, "--json")
    r = subprocess.run(argv, cwd=ROOT, capture_output=True, encoding="utf-8")
    assert r.returncode == 5, r.stderr
    key = json.loads(r.stdout)["error_key"]
    got = web(made, MISSING)
    assert got.startswith("ERROR") and key in got, (key, got)


@pytest.mark.parametrize("file, form, last", [
    ("thermo_events/events.raw", "thermo-raw", {"t_min": 0.75, "text": "Reagent vial 1 at 40 °C"}),
    ("bruker_events/events.d", "bruker-tdf", {"text": "Detector saturated"}),
])
def test_the_wasm_and_the_cli_write_the_same_events(made, file, form, last):
    native = cli("raw", "events", str(made / "syn" / file), "--json").stdout
    doc = json.loads(native)
    assert (doc["schema"], doc["format"], doc["n"]) == ("raw-events/1", form, 2)
    assert "t_min" in doc["events"][0] and doc["events"][1] == last
    got = web(made, "--method", file, module=file.split("_")[0])
    assert not got.startswith("ERROR"), got
    # the same bytes, not only the same values
    assert '"log":' + native[native.index('"events":') + len('"events":'):].rstrip("\n").removesuffix("}") in got
