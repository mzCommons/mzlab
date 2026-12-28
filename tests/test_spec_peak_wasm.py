"""`spectrum get --peak auto` in the site: the lazy .wasm `raw` (mzlab-raw-wasm, through Node: `spec_peak(size, read, pol, query)`, the call rust-raw.js makes
for the route `/api/specpeak` over the .mzidx of OPFS) gives the apex, the window, the sides, the background and the spectrum, byte for byte, as `mzlab-cli spectrum get
--peak auto` prints them (`evidence.peak` is the wasm's answer up to its lines, the points are its lines), on the synthetic files of `tools/dati_sintetici.py` (full scan,
profile, MS2, high-resolution centroid and profile: a peak, no apex); a value the route refuses has the same `error_key` in both. The desktop answers the same route
(`crates/mzlab-desktop/tests/parity_routes/route_steps.rs`, app against `.wasm`). Skipped on a machine without cargo, wasm-bindgen, node or numpy; in CI
(GITHUB_ACTIONS) those are required and a missing one FAILS (`test_the_tools_are_there_in_ci`). Run by the `rest` shards of test.yml."""
import json
import subprocess
import sys
from pathlib import Path

import pytest
from cargo_util import CI, build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NODE = """const [dir, idxPath, pol, fn, ...queries] = process.argv.slice(2);
const ask = require(dir + '/mzlab_raw_wasm.js')[fn], fs = require('fs');
const b = fs.readFileSync(idxPath), read = (off, len) => new Uint8Array(b.subarray(off, off + len));
const out = queries.map(q => { try { return { s: ask(b.length, read, Number(pol), q) }; } catch (x) { return { e: String(x) }; } });
process.stdout.write(JSON.stringify(out));"""
# (file, CLI flags, route query) of the same question
ASKS = [
    ("FS.mzML", ["--rt", "13,16"], "rt0=13&rt1=16&level=1"),
    ("FS.mzML", ["--rt", "13,16", "--set", "factor=3,side_min=0.2", "--set", "gap_min=0.1", "--fill-ms", "20"], "rt0=13&rt1=16&level=1&fill_ms=20&factor=3&side_min=0.2&gap_min=0.1"),
    ("FS_profile.mzML", ["--rt", "13,16"], "rt0=13&rt1=16&level=1"),
    ("MS2.mzML", ["--rt", "5,9", "--ms-level", "2", "--precursor", "229.1"], "rt0=5&rt1=9&level=2&precursor=229.1"),
    ("MS2.mzML", ["--rt", "12,17", "--ms-level", "2", "--precursor", "305.0", "--fill-ms", "50"], "rt0=12&rt1=17&level=2&precursor=305.0&fill_ms=50"),
    ("MS2.mzML", ["--rt", "15,18", "--ms-level", "2", "--precursor", "229.1"], "rt0=15&rt1=18&level=2&precursor=229.1"),
    ("MS2.mzML", ["--rt", "100,101", "--ms-level", "2"], "rt0=100&rt1=101&level=2"),
    # high resolution: a centroid level (the match is in ppm, the level's own by default) and a profile level whose spacing the index lacks
    ("HR.mzML", ["--rt", "13,15.6"], "rt0=13&rt1=15.6&level=1"),
    ("HR.mzML", ["--rt", "13,15.6", "--set", "tol_ppm=10"], "rt0=13&rt1=15.6&level=1&tol_ppm=10"),
    ("HR_profile.mzML", ["--rt", "13,15.6"], "rt0=13&rt1=15.6&level=1"),
    # the net floor: set, switched off (every line), and at a unit-resolution level (absent unless set)
    ("HR.mzML", ["--rt", "13,15.6", "--set", "min_net=50"], "rt0=13&rt1=15.6&level=1&min_net=50"),
    ("HR.mzML", ["--rt", "13,15.6", "--set", "min_net=0"], "rt0=13&rt1=15.6&level=1&min_net=0"),
    ("FS.mzML", ["--rt", "13,16", "--set", "min_net=5"], "rt0=13&rt1=16&level=1&min_net=5"),
]


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    try:
        import numpy as np
    except ImportError:
        if CI:
            pytest.fail("numpy must be installed in CI: tools/dati_sintetici.py needs it")
        pytest.skip("numpy not available")
    import dati_sintetici as d
    w = tmp_path_factory.mktemp("spec_peak")
    r = np.random.default_rng(5)
    d.full_scan(w / "FS.mzML", 3.0, r)
    d.full_scan_profile(w / "FS_profile.mzML", 3.0, r)
    d.ms2(w / "MS2.mzML", r, 15)
    d.hr_dda(w / "HR.mzML", np.random.default_rng(7))
    d.hr_dda(w / "HR_profile.mzML", np.random.default_rng(7), profile=True)
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(w / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-raw-wasm")))
    build("-p", "mzlab-cli")
    (w / "run.js").write_text(NODE, encoding="utf-8")
    return w


def answers(work, name, queries, fn="spec_peak"):
    """The answers of the function `fn` of the wasm to `queries` over the index of `name`."""
    f, cache = work / name, work / "cache"
    key = json.loads(cli("raw", "cache", str(f), "--cache", str(cache)).stdout)["files"][0]["key"]
    return json.loads(subprocess.run(["node", str(work / "run.js"), str(work / "pkg"), str(cache / key), "0", fn, *queries], capture_output=True, encoding="utf-8", check=True).stdout)


@pytest.mark.parametrize("name", ["FS.mzML", "FS_profile.mzML", "MS2.mzML", "HR.mzML", "HR_profile.mzML"])
def test_the_wasm_answer_is_the_cli_evidence_and_points_byte_for_byte(work, name):
    asks = [a for a in ASKS if a[0] == name]
    for (_, flags, query), got in zip(asks, answers(work, name, [q for _, _, q in asks]), strict=True):
        assert "s" in got, f"{name} {query}: {got}"
        text = got["s"]
        cut = text.rindex(',"mz":[')
        doc = cli("spectrum", "get", str(work / name), *flags, "--peak", "auto").stdout
        assert f'"peak":{text[:cut]}}}' in doc, f"{name} {flags}:\nwasm {text[:600]}\ncli  {doc[-1200:]}"
        want = json.loads(text)
        points = json.loads(doc)["points"]
        assert points == [[x, y] for x, y in zip(want["mz"], want["y"], strict=True)], f"{name} {flags}"



def test_a_refused_value_has_the_same_error_key(work):
    (got, tol) = answers(work, "MS2.mzML", ["rt0=5&rt1=9&level=2&factor=0", "rt0=5&rt1=9&level=2&tol_ppm=0"])
    assert json.loads(got["e"])["error_key"] == json.loads(tol["e"])["error_key"] == "err.spec.peak", got
    r = cli("spectrum", "get", str(work / "MS2.mzML"), "--rt", "5,9", "--ms-level", "2", "--peak", "auto", "--set", "factor=0", runner=lambda *a: subprocess.run(a, capture_output=True, encoding="utf-8"))
    doc = json.loads(r.stdout)
    assert r.returncode == 2 and doc["schema"] == "error/1" and doc["error_key"] == "err.spec.peak", r.stdout[:300]


@pytest.mark.parametrize("name,flags,query", [
    ("FS.mzML", [], "level=1"),
    ("FS_profile.mzML", ["--min-rel", "1"], "level=1&min_rel=1"),
    ("MS2.mzML", ["--rt", "5,9", "--ms-level", "2", "--precursor", "229.1"], "level=2&rt0=5&rt1=9&precursor=229.1"),
    ("HR.mzML", ["--rt", "13,15.6"], "level=1&rt0=13&rt1=15.6"),
    ("HR_profile.mzML", ["--rt", "13,15.6"], "level=1&rt0=13&rt1=15.6"),
    ("HR.mzML", ["--rt", "13,15.6", "--minus-rt", "1,2,3,4"], "level=1&rt0=13&rt1=15.6&bg0=1&bg1=2&bg2=3&bg3=4"),
])
def test_the_ions_of_the_wasm_are_the_rows_of_the_cli(work, name, flags, query):
    """`/api/specions` (`spec_ions` of the same module) is what `spectrum ions` prints after the file and the window."""
    [got] = answers(work, name, [query], fn="spec_ions")
    text = got["s"]
    doc = cli("spectrum", "ions", str(work / name), *flags).stdout.strip()
    assert doc.endswith("," + text[1:]) and json.loads(text)["n_ions"] > 0, f"{name}:\nwasm {text[:400]}\ncli  {doc[:400]}"


@pytest.mark.parametrize("name", ["FS.mzML", "HR.mzML"])
def test_the_injections_of_the_wasm_are_those_of_the_cli(work, name):
    """`/api/injections` (`injections` of the same module) is what `spectrum injections` prints after the file."""
    [got] = answers(work, name, ["level=1"], fn="injections")
    doc = cli("spectrum", "injections", str(work / name)).stdout.strip()
    assert doc.endswith("," + got["s"][1:]), f"{name}:\nwasm {got['s'][:400]}\ncli  {doc[:400]}"
