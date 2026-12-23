"""`raw isotopes` in the site: the lazy .wasm `raw` (mzlab-raw-wasm, through Node: `raw_isotopes(size, read, pol, query)`, the call rust-raw.js makes for the route
`/api/rawiso` over the .mzidx of OPFS) gives the same members and `result`, byte for byte, as `mzlab-cli raw isotopes` on the synthetic files of
`tools/dati_sintetici.py` (full scan, profile, MS2, alternating polarity, a two-sample .wiff); a question the route refuses has the same `error_key` in both. The
desktop answers the same route (`crates/mzlab-desktop/tests/parity_routes.rs`). Skipped on a machine without cargo, wasm-bindgen, node or numpy; in CI
(GITHUB_ACTIONS) those are required and a missing one fails. Run by the `rest` shards of test.yml."""
import hashlib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

import pytest
from cargo_util import CI, build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NODE = """const [dir, idxPath, pol, ...queries] = process.argv.slice(2);
const wasm = require(dir + '/mzlab_raw_wasm.js'), raw_isotopes = wasm[process.env.MZLAB_FN || 'raw_isotopes'], fs = require('fs');
const b = fs.readFileSync(idxPath), read = (off, len) => new Uint8Array(b.subarray(off, off + len));
const out = queries.map(q => { try { return { s: raw_isotopes(b.length, read, Number(pol), q) }; } catch (x) { return { e: String(x) }; } });
process.stdout.write(JSON.stringify(out));"""
# the CLI flags and the route query of the same question (the FS file has its 364.07 peak at 14.3 min)
ASKS = [
    (["--mz", "364", "--rt", "13.9,14.7"], "mz=364&rt=13.9,14.7"),
    (["--mz", "364", "--rt", "13.9,14.7", "--formula", "C14H12N4O2S2", "--adduct", "[M+H]+"], "mz=364&rt=13.9,14.7&formula=C14H12N4O2S2&adduct=[M%2BH]%2B"),
    (["--mz", "364", "--rt", "13.9,14.7", "--formula", "C14H12N4O2S2"], "mz=364&rt=13.9,14.7&formula=C14H12N4O2S2"),
    (["--mz", "364", "--rt", "13.9,14.7", "--set", "min_counts=50,z_ok=1.5,z_bad=4,carbon_k=3"], "mz=364&rt=13.9,14.7&min_counts=50&z_ok=1.5&z_bad=4&carbon_k=3"),
    (["--mz", "364", "--rt", "13.9,14.7", "--mz-offset", "0.1"], "mz=364&rt=13.9,14.7&mz_offset=0.1"),
    (["--mz", "364", "--rt", "13.9,14.7", "--ms-level", "2"], "mz=364&rt=13.9,14.7&ms_level=2"),
    (["--mz", "900", "--rt", "1,2"], "mz=900&rt=1,2"),
    # the spill-over entry: the default band and floor, then a changed band and floor
    (["--mz", "364", "--rt", "13.9,14.7", "--set", "spill_min=0.01,spill_max=0.3,iso_min_corr=0.2"], "mz=364&rt=13.9,14.7&spill_min=0.01&spill_max=0.3&iso_min_corr=0.2"),
]
# questions both refuse: the same error key
BAD = [
    (["--mz", "364", "--rt", "14.7,13.9"], "mz=364&rt=14.7,13.9", "err.raw.isotopes.param"),
    (["--mz", "364", "--rt", "13.9,14.7", "--bin", "0.1"], "mz=364&rt=13.9,14.7&bin=0.1", "err.raw.isotopes.param"),
    (["--mz", "364", "--rt", "13.9,14.7", "--adduct", "[M+H]+"], "mz=364&rt=13.9,14.7&adduct=[M%2BH]%2B", "err.raw.isotopes.adductNeedsFormula"),
    (["--mz", "364", "--rt", "13.9,14.7", "--set", "z_ok=4,z_bad=2"], "mz=364&rt=13.9,14.7&z_ok=4&z_bad=2", "err.raw.isotopes.param"),
    (["--mz", "364", "--rt", "13.9,14.7", "--set", "spill_min=0.9,spill_max=0.5"], "mz=364&rt=13.9,14.7&spill_min=0.9&spill_max=0.5", "err.raw.isotopes.param"),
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
    w = tmp_path_factory.mktemp("raw_isotopes")
    r = np.random.default_rng(5)
    d.full_scan(w / "FS.mzML", 3.0, r)
    d.full_scan_profile(w / "FS_profile.mzML", 3.0, r)
    d.ms2(w / "MS2.mzML", r, 15)
    d.mixed_polarity(w / "POL.mzML", r)
    run(sys.executable, str(ROOT / "tools" / "wiff_riferimento.py"), str(w / "wiff"))
    shutil.copy(w / "wiff" / "two.wiff", w / "two.wiff")
    shutil.copy(w / "wiff" / "two.wiff.scan", w / "two.wiff.scan")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(w / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-raw-wasm")))
    build("-p", "mzlab-cli")
    (w / "run.js").write_text(NODE, encoding="utf-8")
    return w


def answers(work, name, queries, pol=0, sample=None, fn="raw_isotopes"):
    """The wasm's answers to `queries` over the index of `name` (of its sample `--sample`), with the polarity `pol` the engine's `set_polarity` takes."""
    f, cache = work / name, work / "cache"
    extra = ["--sample", sample] if sample else []
    key = json.loads(cli("raw", "cache", str(f), "--cache", str(cache), *extra).stdout)["files"][0]["key"]
    return json.loads(subprocess.run(["node", str(work / "run.js"), str(work / "pkg"), str(cache / key), str(pol), *queries], capture_output=True, encoding="utf-8", check=True, env={**os.environ, "MZLAB_FN": fn}).stdout)


def same_bytes(name, flags, query, got, doc):
    """The wasm's members and `result` are inside the CLI document, byte for byte."""
    assert "s" in got, f"{name} {query}: {got}"
    route = got["s"]
    # the CLI tags the result with `file` and `sample`: the bytes after that tag are the route's, not a re-serialisation
    members = route[1:route.index(',"result":{')]
    assert members in doc, f"{name} {flags} {query}:\nwasm {route[:400]}\ncli  {doc[:800]}"
    result = route[route.index(',"result":{') + 11:-1]
    assert result in doc, f"{name} {flags} {query}:\nwasm {result[:400]}"
    r = json.loads(route)["result"]
    assert r["m"]["verdict"] in ("peak", "trace", "nothing", "no_data")


@pytest.mark.parametrize("name", ["FS.mzML", "FS_profile.mzML", "MS2.mzML", "POL.mzML"])
def test_the_wasm_route_answers_the_members_and_result_of_the_cli(work, name):
    for (flags, query), got in zip(ASKS, answers(work, name, [q for _, q in ASKS]), strict=True):
        same_bytes(name, flags, query, got, cli("raw", "isotopes", str(work / name), *flags).stdout)


@pytest.mark.parametrize("sign,pol", [("+", 1), ("-", -1)])
def test_a_polarity_is_the_same_section_in_the_wasm_and_the_cli(work, sign, pol):
    """`--polarity +|-` is the engine's `set_polarity` 1 | -1: the alternating-polarity file answers each section with the bytes of the CLI."""
    asks = ASKS[:2]
    for (flags, query), got in zip(asks, answers(work, "POL.mzML", [q for _, q in asks], pol=pol), strict=True):
        doc = cli("raw", "isotopes", str(work / "POL.mzML"), *flags, "--polarity", sign).stdout
        same_bytes("POL.mzML", [*flags, "--polarity", sign], query, got, doc)


@pytest.mark.parametrize("sample", ["1", "2"])
def test_a_sample_of_a_multi_sample_file_is_the_same_in_the_wasm_and_the_cli(work, sample):
    """`--sample ID` of a two-sample .wiff (`tools/wiff_riferimento.py`: a scan sample, an MRM sample): the index of that sample answers as the CLI does."""
    for (flags, query), got in zip(ASKS[:2], answers(work, "two.wiff", [q for _, q in ASKS[:2]], sample=sample), strict=True):
        doc = cli("raw", "isotopes", str(work / "two.wiff"), *flags, "--sample", sample).stdout
        same_bytes("two.wiff", [*flags, "--sample", sample], query, got, doc)


def test_a_refused_question_has_the_same_error_key(work):
    for (flags, query, key), got in zip(BAD, answers(work, "FS.mzML", [q for _, q, _ in BAD]), strict=True):
        assert json.loads(got["e"])["error_key"] == key, got
        r = cli("raw", "isotopes", str(work / "FS.mzML"), *flags, runner=lambda *a: subprocess.run(a, capture_output=True, encoding="utf-8"))
        doc = json.loads(r.stdout)
        assert r.returncode == 2 and doc["schema"] == "error/1" and doc["error_key"] == key, r.stdout[:300]


def test_the_peak_of_a_full_scan_has_ions_and_an_expected_pattern(work):
    """The check that the equality above is not between two empty answers: the window of the synthetic peak has the three ions and, with a formula, a pattern."""
    plain, formula = (json.loads(g["s"])["result"] for g in answers(work, "FS.mzML", [ASKS[0][1], ASKS[1][1]]))
    assert len(plain["ions"]) == 3 and plain["ions"][0]["net"] > 0 and plain["expected"] is None
    assert formula["expected"]["formula"] == "C14H12N4O2S2" and len(formula["expected"]["pattern"]) == 3


FIGURE_ASKS = [ASKS[0], ASKS[1], ASKS[6]]   # no formula, a formula with an adduct, a mass with no peak


@pytest.mark.parametrize("name", ["FS.mzML", "FS_profile.mzML", "MS2.mzML", "POL.mzML"])
def test_the_figure_of_the_wasm_route_is_the_svg_file_of_the_cli(work, name):
    """`--figure PATH` writes the bytes the route answers to `figure=1`, so the site, the app and the CLI draw the same SVG; the file's sha256 is in the answer."""
    queries = [q + "&figure=1" for _, q in FIGURE_ASKS]
    for i, ((flags, query), got) in enumerate(zip(FIGURE_ASKS, answers(work, name, queries))):
        assert "s" in got, f"{name} {query}: {got}"
        out = work / f"{name}-{i}.svg"
        doc = json.loads(cli("raw", "isotopes", str(work / name), *flags, "--figure", str(out)).stdout)
        svg = out.read_bytes()
        assert got["s"].encode("utf-8") == svg, f"{name} {flags}: the wasm figure differs from the CLI file"
        assert svg.startswith(b"<svg ") and svg.endswith(b"</svg>\n")
        fig = doc["figures"][0]
        assert fig["path"] == str(out) and fig["bytes"] == len(svg) and fig["sha256"] == hashlib.sha256(svg).hexdigest()


def test_a_refused_figure_value_has_the_same_error_key(work):
    got = answers(work, "FS.mzML", ["mz=364&rt=13.9,14.7&figure=2"])[0]
    assert json.loads(got["e"])["error_key"] == "err.raw.isotopes.param", got


def test_the_figure_without_the_flag_changes_no_byte_of_the_answer(work):
    """No `--figure`: no `figures` member and no `figure` in the query, so the document is what it was."""
    doc = json.loads(cli("raw", "isotopes", str(work / "FS.mzML"), *ASKS[1][0]).stdout)
    assert "figures" not in doc and "figure" not in doc["query"]


def test_the_spillover_entry_is_in_the_wasm_answer_with_its_band_and_floor(work):
    """The `spillover` entry (the rule shared with `features.companions`) comes from the route: ratio, sigma, r, the band and the floor in force, a verdict."""
    plain, wide = (json.loads(g["s"]) for g in answers(work, "FS.mzML", [ASKS[0][1], ASKS[-1][1]]))
    s = plain["result"]["spillover"]
    assert (s["spill_min"], s["spill_max"], s["min_corr"]) == (0.5, 0.8, 0.5)
    assert s["verdict"] in ("spillover", "rejected_corr", "outside_band", "untested") and s["ratio"] is not None
    assert plain["thresholds"]["spill_min"] == 0.5
    w = wide["result"]["spillover"]
    assert (w["spill_min"], w["spill_max"], w["min_corr"]) == (0.01, 0.3, 0.2)


# `raw ms2 checks` is the route `/api/rawchecks`, answered by `raw_checks` of the same module
CHECKS = [
    (["--precursor", "229.1", "--rt", "6.5,7.5"], "precursor=229.1&rt=6.5,7.5"),
    (["--precursor", "229.1", "--rt", "6.5,7.5", "--ppm", "5", "--formula", "C10H15N2O"], "precursor=229.1&rt=6.5,7.5&ppm=5&formula=C10H15N2O"),
]


def test_the_checks_route_gives_the_bytes_of_raw_ms2_checks(work):
    for (flags, query), got in zip(CHECKS, answers(work, "MS2.mzML", [q for _, q in CHECKS], fn="raw_checks"), strict=True):
        assert "s" in got, f"{query}: {got}"
        doc = cli("raw", "ms2", "checks", str(work / "MS2.mzML"), *flags).stdout
        route = got["s"]
        rows = route[route.index('"rows":[') + 8:-2]
        assert rows and rows.count('"n_ms2"') == doc.count('"n_ms2"'), f"{query}: row count differs\nwasm {route[:400]}\ncli {doc[:800]}"
        assert route[1:route.index(',"summary":{')] in doc and rows[1:] in doc, f"{query}:\nwasm {route[:400]}\ncli {doc[:800]}"
