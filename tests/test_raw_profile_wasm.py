"""`raw profile` in the site: the lazy .wasm `raw` (mzlab-raw-wasm, through Node: `raw_profile(answers, samples, query)`, the call rust-raw.js makes
with the `/api/rawxic` answers of the files, here those of the same .wasm over each .mzidx) gives `quantity`, `shape_set`, `rows` and `series` byte for
byte as `mzlab-cli raw profile` (and with `figure=1`, drawn by its `raw_profile_figure` as rust-raw.js does, the SVG that `--figure` writes) on a synthetic series of `tools/dati_sintetici.py` (a product that rises, the parent that decays) with the `samples/1` of
`mzlab-cli sample table`; a value both refuse has the same `error_key`. The app leg is `crates/mzlab-desktop/tests/parity_rawprofile.rs`. Skipped on a machine
without cargo, wasm-bindgen, node or numpy; in CI (GITHUB_ACTIONS) those are required and a missing one fails. Run by the `rest` shards of test.yml."""
import json
import subprocess
import sys
from pathlib import Path

import pytest
from cargo_util import CI, build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

# argv: pkg dir, samples path, xic query, profile query, then name=idx pairs; the answers are passed as text, never re-serialised
NODE = """const [dir, samplesPath, xq, pq, ...pairs] = process.argv.slice(2);
const { raw_xic, raw_profile, raw_profile_figure } = require(dir + '/mzlab_raw_wasm.js'), fs = require('fs');
const parts = pairs.map(p => { const [name, idx] = p.split('='), b = fs.readFileSync(idx);
  return '{"file":' + JSON.stringify(name) + ',"answer":' + raw_xic(b.length, (off, len) => new Uint8Array(b.subarray(off, off + len)), 0, xq) + '}'; });
// as rust-raw.js: with figure=1 the same .wasm draws the profile document
let out; try { const doc = raw_profile('[' + parts.join(',') + ']', fs.readFileSync(samplesPath, 'utf8'), pq);
  out = { s: new URLSearchParams(pq).get('figure') === '1' ? raw_profile_figure(doc) : doc }; } catch (x) { out = { e: String(x) }; }
process.stdout.write(JSON.stringify(out));"""
TIMES = [0, 30, 60, 120, 240]
NAMES = [f"S_t{t}min.mzML" for t in TIMES]
# the CLI flags and the two queries (raw xic, profile) of the same question
ASKS = [
    (["--mz", "229.1", "--rt", "6,8", "--da", "0.3"], "mz=229.1&rt=6,8&da=0.3", "quantity=area"),
    (["--mz", "229.1", "--rt", "6,8", "--da", "0.3", "--quantity", "height", "--set", "rho_min=0.9,flat_ratio=2"], "mz=229.1&rt=6,8&da=0.3", "quantity=height&rho_min=0.9&flat_ratio=2"),
    (["--mz", "364.07", "--rt", "13.5,15", "--da", "0.5"], "mz=364.07&rt=13.5,15&da=0.5", "quantity=area"),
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
    w = tmp_path_factory.mktemp("raw_profile")
    r = np.random.default_rng(7)
    for t, n in zip(TIMES, NAMES, strict=True):
        d.full_scan(w / n, float(t), r)
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(w / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-raw-wasm")))
    build("-p", "mzlab-cli")
    (w / "samples.json").write_text(cli("sample", "table", *[str(w / n) for n in NAMES]).stdout, encoding="utf-8")
    (w / "run.js").write_text(NODE, encoding="utf-8")
    keys = [json.loads(cli("raw", "cache", str(w / n), "--cache", str(w / "cache")).stdout)["files"][0]["key"] for n in NAMES]
    (w / "pairs.json").write_text(json.dumps([f"{n}={w / 'cache' / k}" for n, k in zip(NAMES, keys, strict=True)]), encoding="utf-8")
    return w


def wasm(work, xq, pq):
    p = subprocess.run(["node", str(work / "run.js"), str(work / "pkg"), str(work / "samples.json"), xq, pq, *json.loads((work / "pairs.json").read_text(encoding="utf-8"))], capture_output=True, encoding="utf-8", check=True)
    return json.loads(p.stdout)


def body(doc):
    """`quantity` to the end of `series`: the members the route and the CLI share (the `quantity` right before `shape_set`; `query` and `provenance` hold one too)."""
    s = doc.index(',"shape_set":')
    return doc[doc.rindex('"quantity":', 0, s):doc.index(',"warnings":', s)]


def test_the_wasm_profile_is_the_bytes_of_the_cli(work):
    shapes = []
    for flags, xq, pq in ASKS:
        got = wasm(work, xq, pq)
        assert "s" in got, got
        doc = cli("raw", "profile", *[str(work / n) for n in NAMES], *flags, "--samples", str(work / "samples.json")).stdout
        assert body(got["s"]) == body(doc), f"{flags}\nwasm {got['s'][:600]}\ncli  {doc[:600]}"
        shapes.append(json.loads(doc)["series"][0]["shape"])
    # the product forms, the parent is consumed
    assert shapes[0] == "rise" and shapes[2] == "decay", shapes


def test_a_refused_value_has_the_same_error_key(work):
    got = wasm(work, ASKS[0][1], "quantity=volume")
    assert json.loads(got["e"])["error_key"] == "err.raw.profile.param", got
    r = cli("raw", "profile", *[str(work / n) for n in NAMES], *ASKS[0][0], "--quantity", "volume", "--samples", str(work / "samples.json"),
            runner=lambda *a: subprocess.run(a, capture_output=True, encoding="utf-8"))
    doc = json.loads(r.stdout)
    assert r.returncode == 2 and doc["error_key"] == "err.raw.profile.param", r.stdout[:300]


def test_the_wasm_figure_is_the_file_the_cli_writes(work):
    for i, (flags, xq, pq) in enumerate(ASKS):
        got = wasm(work, xq, pq + "&figure=1")
        assert "s" in got, got
        path = work / f"profile-{i}.svg"
        cli("raw", "profile", *[str(work / n) for n in NAMES], *flags, "--samples", str(work / "samples.json"), "--figure", str(path))
        assert got["s"] == path.read_text(encoding="utf-8"), flags
        assert got["s"].startswith("<svg ")
