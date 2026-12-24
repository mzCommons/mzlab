"""`raw companions` in the site: the lazy .wasm `raw` (mzlab-raw-wasm, through Node: `raw_companions(size, read, pol, query)`, the call rust-raw.js makes
for the route `/api/rawcomp` over the .mzidx of OPFS) gives the same members and `result`, byte for byte, as `mzlab-cli raw companions` on the synthetic files
of `tools/dati_sintetici.py` (full scan, profile, MS2, alternating polarity); a question the route refuses has the same `error_key` in both; `companion_list`
turns a `liste/1` into the `rel=` the CLI sends for `--list`. The desktop answers the same route (`crates/mzlab-desktop/tests/parity_routes.rs`). Skipped on a
machine without cargo, wasm-bindgen, node or numpy; in CI (GITHUB_ACTIONS) those are required and a missing one fails. Run by the `rest` shards of test.yml."""
import json
import subprocess
import sys
from pathlib import Path

import pytest
from cargo_util import CI, build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NODE = """const [dir, idxPath, pol, ...queries] = process.argv.slice(2);
const { raw_companions, companion_list } = require(dir + '/mzlab_raw_wasm.js'), fs = require('fs');
const call = q => q.startsWith('list:') ? companion_list(q.slice(5)) : (() => { const b = fs.readFileSync(idxPath), read = (off, len) => new Uint8Array(b.subarray(off, off + len)); return raw_companions(b.length, read, Number(pol), q); })();
const out = queries.map(q => { try { return { s: call(q) }; } catch (x) { return { e: String(x) }; } });
process.stdout.write(JSON.stringify(out));"""
LISTE = {"elementi": [{"commento": "", "delta": {"H": -1, "Na": 1}, "nome": "sodium", "ripetizioni_max": None},
                      {"commento": "", "delta": {"H": -2, "O": -1}, "nome": "water", "ripetizioni_max": None}],
         "schema": "liste/1", "tipo": "transformations"}
# the CLI flags and the route query of the same question (the FS file has its 364.07 peak at 14.3 min); the route's default limit is the CLI's
ASKS = [
    (["--mz", "364", "--rt", "13.9,14.7"], "mz=364&rt=13.9,14.7"),
    (["--mz", "364", "--rt", "13.9,14.7", "--mz-range", "300,420", "--set", "min_r=0.5,weak_r=0.3,max_shift_scans=3"], "mz=364&rt=13.9,14.7&mz_range=300,420&min_r=0.5&weak_r=0.3&max_shift_scans=3"),
    (["--mz", "364", "--rt", "13.9,14.7", "--limit", "2", "--set", "weak_r=-1,min_r=-1,max_shift_scans=100"], "mz=364&rt=13.9,14.7&limit=2&weak_r=-1&min_r=-1&max_shift_scans=100"),
    (["--mz", "364", "--rt", "13.9,14.7", "--mz-offset", "0.1"], "mz=364&rt=13.9,14.7&mz_offset=0.1"),
    (["--mz", "364", "--rt", "13.9,14.7", "--ms-level", "2"], "mz=364&rt=13.9,14.7&ms_level=2"),
    (["--mz", "900", "--rt", "1,2"], "mz=900&rt=1,2"),
    (["--mz", "364", "--rt", "13.9,14.7", "--list", "LIST"], "mz=364&rt=13.9,14.7&rel=sodium:22,water:-18"),
]
BAD = [
    (["--mz", "364", "--rt", "14.7,13.9"], "mz=364&rt=14.7,13.9", "err.raw.companions.param"),
    (["--mz", "364", "--rt", "13.9,14.7", "--set", "weak_r=0.9"], "mz=364&rt=13.9,14.7&weak_r=0.9", "err.raw.companions.param"),
    (["--mz", "364", "--rt", "13.9,14.7", "--mz-range", "1,5000"], "mz=364&rt=13.9,14.7&mz_range=1,5000", "err.raw.companions.range"),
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
    w = tmp_path_factory.mktemp("raw_companions")
    r = np.random.default_rng(5)
    d.full_scan(w / "FS.mzML", 3.0, r)
    d.full_scan_profile(w / "FS_profile.mzML", 3.0, r)
    d.ms2(w / "MS2.mzML", r, 15)
    d.mixed_polarity(w / "POL.mzML", r)
    (w / "list.json").write_text(json.dumps(LISTE), encoding="utf-8")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(w / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-raw-wasm")))
    build("-p", "mzlab-cli")
    (w / "run.js").write_text(NODE, encoding="utf-8")
    return w


def answers(work, name, queries, pol=0):
    f, cache = work / name, work / "cache"
    key = json.loads(cli("raw", "cache", str(f), "--cache", str(cache)).stdout)["files"][0]["key"]
    return json.loads(subprocess.run(["node", str(work / "run.js"), str(work / "pkg"), str(cache / key), str(pol), *queries], capture_output=True, encoding="utf-8", check=True).stdout)


def flags_of(work, flags):
    return [str(work / "list.json") if x == "LIST" else x for x in flags]


def same_bytes(name, flags, query, got, doc):
    """The wasm's members and `result` are inside the CLI document, byte for byte."""
    assert "s" in got, f"{name} {query}: {got}"
    route = got["s"]
    members = route[1:route.index(',"result":{')]
    assert members in doc, f"{name} {flags} {query}:\nwasm {route[:400]}\ncli  {doc[:800]}"
    result = route[route.index(',"result":{') + 11:-1]
    assert result in doc, f"{name} {flags} {query}:\nwasm {result[:400]}"


@pytest.mark.parametrize("name", ["FS.mzML", "FS_profile.mzML", "MS2.mzML", "POL.mzML"])
def test_the_wasm_route_answers_the_members_and_result_of_the_cli(work, name):
    for (flags, query), got in zip(ASKS, answers(work, name, [q for _, q in ASKS]), strict=True):
        same_bytes(name, flags, query, got, cli("raw", "companions", str(work / name), *flags_of(work, flags)).stdout)


@pytest.mark.parametrize("sign,pol", [("+", 1), ("-", -1)])
def test_a_polarity_is_the_same_section_in_the_wasm_and_the_cli(work, sign, pol):
    """`--polarity -` also picks the ESI- table, in the wasm as in the CLI."""
    for (flags, query), got in zip(ASKS[:2], answers(work, "POL.mzML", [q for _, q in ASKS[:2]], pol=pol), strict=True):
        doc = cli("raw", "companions", str(work / "POL.mzML"), *flags, "--polarity", sign).stdout
        same_bytes("POL.mzML", [*flags, "--polarity", sign], query, got, doc)
        assert json.loads(got["s"])["relations"]["polarity"] == sign


def test_a_refused_question_has_the_same_error_key(work):
    for (flags, query, key), got in zip(BAD, answers(work, "FS.mzML", [q for _, q, _ in BAD]), strict=True):
        assert json.loads(got["e"])["error_key"] == key, got
        r = cli("raw", "companions", str(work / "FS.mzML"), *flags, runner=lambda *a: subprocess.run(a, capture_output=True, encoding="utf-8"))
        doc = json.loads(r.stdout)
        assert r.returncode == 2 and doc["schema"] == "error/1" and doc["error_key"] == key, r.stdout[:300]


def test_the_list_of_the_site_is_the_rel_of_the_cli(work):
    got = answers(work, "FS.mzML", ["list:" + json.dumps(LISTE)])[0]
    assert got["s"] == ASKS[-1][1].split("rel=")[1]


def test_the_peak_of_a_full_scan_has_m_and_tested_bins(work):
    """The check that the equality above is not between two empty answers."""
    r = json.loads(answers(work, "FS.mzML", [ASKS[0][1]])[0]["s"])["result"]
    assert r["m"]["verdict"] == "peak" and r["summary"]["bins_tested"] > 100
