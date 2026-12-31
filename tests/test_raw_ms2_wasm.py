"""`raw ms2` in the site: the lazy .wasm `raw` (mzlab-raw-wasm, through Node: `raw_ms2(size, read, pol, query)`, the call rust-raw.js makes for the route
`/api/rawms2` over the .mzidx of OPFS) gives the same members, summary and rows, byte for byte, as `mzlab-cli raw ms2` on the synthetic files of
`tools/dati_sintetici.py` (two targeted precursors, an IDA look-alike with survey scans, a full scan without MS2); a question the route refuses has the same
`error_key` in both, and a precursor that matches no group is exit 5 in the CLI. The desktop answers the same route (`crates/mzlab-desktop/tests/parity_routes/raw_ms2.rs`).
Skipped on a machine without cargo, wasm-bindgen, node or numpy; in CI (GITHUB_ACTIONS) those are required and a missing one fails. Run by the `rest` shards of test.yml."""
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
const { raw_ms2 } = require(dir + '/mzlab_raw_wasm.js'), fs = require('fs');
const b = fs.readFileSync(idxPath), read = (off, len) => new Uint8Array(b.subarray(off, off + len));
const out = queries.map(q => { try { return { s: raw_ms2(b.length, read, Number(pol), q) }; } catch (x) { return { e: String(x) }; } });
process.stdout.write(JSON.stringify(out));"""
# the CLI words and flags and the route query of the same question (the MS2 file: precursors 229.1 and 305.0, products of 229.1 at 7.07 min)
ASKS = [
    (["list"], "op=list"),
    (["list", "--rt", "5,9", "--tol", "0.2"], "op=list&rt=5,9&tol=0.2"),
    (["spectrum", "--precursor", "229.1", "--rt", "6.5,7.5"], "op=spectrum&precursor=229.1&rt=6.5,7.5"),
    (["spectrum", "--precursor", "305", "--bin", "0.1", "--top", "0", "--ce", "10", "--limit", "100000"], "op=spectrum&precursor=305&bin=0.1&top=0&ce=10"),
    (["xic", "--precursor", "229.1", "--product", "171.2,211.1", "--rt", "6.5,7.6"], "op=xic&precursor=229.1&product=171.2,211.1&rt=6.5,7.6"),
    (["xic", "--precursor", "229.1", "--product", "171.2,211.1", "--rt", "6.5,7.6", "--points", "--ion", "229.1"], "op=xic&precursor=229.1&product=171.2,211.1&rt=6.5,7.6&points=1&ion=229.1"),
    (["xic", "--precursor", "229.1", "--product", "171.2", "--rt", "6.5,7.6", "--da", "0.3", "--set", "min_sn=2,alpha=0.01"], "op=xic&precursor=229.1&product=171.2&rt=6.5,7.6&da=0.3&min_sn=2&alpha=0.01"),
    # find: the CLI asks the route for every match (`limit=0`) and cuts the rows itself
    (["find", "--product", "171.2", "--rt", "6.5,7.6", "--limit", "100000"], "op=find&frag=171.2&rt=6.5,7.6&limit=0"),
    (["find", "--product", "171.2", "--loss", "58", "--set", "min_rel=1", "--limit", "100000"], "op=find&frag=171.2&loss=58&min_rel=1&limit=0"),
    (["find", "--loss", "43.99", "--ppm", "20", "--limit", "100000"], "op=find&loss=43.99&ppm=20&limit=0"),
]
# questions both refuse: the same error key and its exit code in the CLI
BAD = [
    (["list", "--rt", "8,6"], "op=list&rt=8,6", "err.raw.ms2.param", 2),
    (["spectrum", "--precursor", "229.1", "--bin", "0.2"], "op=spectrum&precursor=229.1&bin=0.2", "err.raw.ms2.param", 2),
    (["xic", "--precursor", "229.1", "--product", "171.2"], "op=xic&precursor=229.1&product=171.2", "err.raw.xic.param", 2),
    (["spectrum", "--precursor", "400"], "op=spectrum&precursor=400", "err.raw.ms2.precursor", 5),
    (["find"], "op=find", "err.raw.ms2.param", 2),
    # parent: this file has no analyzer (unit resolution), so the search is refused in both
    (["parent", "--parent", "229.1", "--ions", "171.2,211.1,150.1"], "op=parent&parent=229.1&ions=171.2,211.1,150.1", "err.raw.ms2.param", 2),
    # the route reads numbers only; the CLI turns formulas into numbers first (search_box::frag), so a word that is neither is the same error in both
    (["find", "--product", "zz9"], "op=find&frag=zz9", "err.raw.ms2.param", 2),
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
    w = tmp_path_factory.mktemp("raw_ms2")
    r = np.random.default_rng(5)
    d.full_scan(w / "FS.mzML", 3.0, r)
    d.ms2(w / "MS2.mzML", r, 15)
    d.mixed_ida(w / "IDA.mzML", r)
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(w / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-raw-wasm")))
    build("-p", "mzlab-cli")
    (w / "run.js").write_text(NODE, encoding="utf-8")
    return w


def answers(work, name, queries, pol=0, sample=None):
    """The wasm's answers to `queries` over the index of `name` (of its sample `--sample`), with the polarity `pol` the engine's `set_polarity` takes."""
    f, cache = work / name, work / "cache"
    extra = ["--sample", sample] if sample else []
    key = json.loads(cli("raw", "cache", str(f), "--cache", str(cache), *extra).stdout)["files"][0]["key"]
    return json.loads(subprocess.run(["node", str(work / "run.js"), str(work / "pkg"), str(cache / key), str(pol), *queries], capture_output=True, encoding="utf-8", check=True).stdout)


def same_bytes(name, flags, query, got, doc):
    """The wasm's members, summary and rows are inside the CLI document, byte for byte."""
    assert "s" in got, f"{name} {query}: {got}"
    route = got["s"]
    # the CLI tags the summary and each row with `file` and `sample`: the bytes after that tag are the route's, not a re-serialisation
    members = route[1:route.index(',"summary":{')]
    assert members in doc, f"{name} {flags} {query}:\nwasm {route[:400]}\ncli  {doc[:800]}"
    summary = route[route.index(',"summary":{') + 12:route.index(',"rows":[')]
    assert summary[1:] in doc, f"{name} {flags} {query}:\nwasm {summary[:400]}"
    rows = json.loads(route)["rows"]
    body = route[route.index('"rows":[') + 8:-2]
    first = '{"' + next(iter(rows[0])) + '":' if rows else None
    for row in (body.split("," + first) if rows else []):
        row = row if row.startswith(first) else first + row
        assert row[1:] in doc, f"{name} {flags} {query}:\nwasm {row[:400]}"


def ms2(work, name, flags, **kw):
    return cli("raw", "ms2", flags[0], str(work / name), *flags[1:], **kw)


@pytest.mark.parametrize("name", ["MS2.mzML", "IDA.mzML"])
def test_the_wasm_route_answers_the_members_and_rows_of_the_cli(work, name):
    for (flags, query), got in zip(ASKS, answers(work, name, [q for _, q in ASKS]), strict=True):
        same_bytes(name, flags, query, got, ms2(work, name, flags).stdout)


def test_a_file_without_ms2_lists_nothing_in_both(work):
    got = answers(work, "FS.mzML", ["op=list"])[0]
    same_bytes("FS.mzML", ["list"], "op=list", got, ms2(work, "FS.mzML", ["list"]).stdout)
    assert json.loads(got["s"])["rows"] == []


def test_a_refused_question_has_the_same_error_key(work):
    for (flags, query, key, code), got in zip(BAD, answers(work, "MS2.mzML", [q for _, q, _, _ in BAD]), strict=True):
        assert json.loads(got["e"])["error_key"] == key, got
        r = ms2(work, "MS2.mzML", flags, runner=lambda *a: subprocess.run(a, capture_output=True, encoding="utf-8"))
        doc = json.loads(r.stdout)
        assert r.returncode == code and doc["schema"] == "error/1" and doc["error_key"] == key, r.stdout[:300]


def test_the_two_precursors_are_listed_and_the_spectrum_has_rows(work):
    """The check that the equality above is not between two empty answers."""
    got = answers(work, "MS2.mzML", [ASKS[0][1], ASKS[2][1]])
    rows = json.loads(got[0]["s"])["rows"]
    assert [r["precursor_mz"] for r in rows] == [229.1, 305]
    spec = json.loads(got[1]["s"])
    assert spec["rows"][0]["share"] == 100 and spec["summary"]["n_scans"] > 0
    # find: the planted product 171.2 of 229.1 is found, with the loss of 58 Da read from the same peak
    both = json.loads(answers(work, "MS2.mzML", [ASKS[8][1]])[0]["s"])
    assert both["summary"]["n_matches"] > 0 and {h["kind"] for h in both["rows"][0]["hits"]} == {"frag", "loss"}


def test_the_cli_documents_respect_the_schema(work):
    """Each answer of the CLI (list, spectrum, xic, a file without MS2) validates against `raw-ms2/1`, which `mzlab-cli schema raw-ms2/1` serves."""
    from jsonschema import Draft202012Validator
    s = json.loads(cli("schema", "raw-ms2/1").stdout)
    assert s == json.loads((ROOT / "docs/schemi/raw-ms2-1.json").read_text(encoding="utf-8"))
    for name, flags in [("IDA.mzML", f) for f, _ in ASKS] + [("FS.mzML", ["list"])]:
        doc = json.loads(ms2(work, name, flags).stdout)
        errors = [f"{list(e.path)}: {e.message}" for e in Draft202012Validator(s).iter_errors(doc)]
        assert not errors, (name, flags, errors[:3])


# `raw where` is the same route with `op=where` (the CLI word and the route query of the same question; FS.mzML has its peaks at 229.1 (7.06 min) and 305 (14.68 min))
WHERE = [(["--mz", "229.1"], "op=where&mz=229.1"), (["--mz", "305", "--tol", "0.2"], "op=where&mz=305&tol=0.2"), (["--mz", "500", "--ppm", "5"], "op=where&mz=500&ppm=5")]


@pytest.mark.parametrize("name", ["FS.mzML", "MS2.mzML", "IDA.mzML"])
def test_where_gives_the_rows_of_the_route_and_validates_against_its_schema(work, name):
    from jsonschema import Draft202012Validator
    s = json.loads(cli("schema", "raw-where/1").stdout)
    assert s == json.loads((ROOT / "docs/schemi/raw-where-1.json").read_text(encoding="utf-8"))
    for (flags, query), got in zip(WHERE, answers(work, name, [q for _, q in WHERE]), strict=True):
        out = cli("raw", "where", str(work / name), *flags).stdout
        route = got["s"]
        assert route[1:route.index(',"summary":{')] in out, f"{name} {query}:\nwasm {route[:400]}\ncli  {out[:900]}"
        row = route[route.index('"rows":[{') + 9:-2]
        assert row.split(",", 0)[0] in out and row in out, f"{name} {query}: {row}"
        errors = [f"{list(e.path)}: {e.message}" for e in Draft202012Validator(s).iter_errors(json.loads(out))]
        assert not errors, (name, flags, errors[:3])


def test_where_finds_the_known_apex_and_lists_the_file_without_signal(work):
    doc = json.loads(cli("raw", "where", str(work / "FS.mzML"), str(work / "MS2.mzML"), "--mz", "229.1").stdout)
    full, none = doc["rows"]
    assert full["found"] and abs(full["apex_rt"] - 7.06) < 0.1 and full["n_scans_above"] > 3
    assert not none["found"] and none["apex_rt"] is None and none["ms2_count"] > 0
    assert doc["summary"] == {"n_files": 2, "n_found": 1, "found_anywhere": True}
