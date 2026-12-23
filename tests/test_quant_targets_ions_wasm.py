"""`quant.targets@1` with the opt-in ion scale (`ions`): the `quantions` .wasm (feature `quant_ions`, which the page loads when `ions` is on; `flow_quant_targets`
through Node, the function the browser calls over the .mzidx of OPFS) gives the same table and log bytes as `mzlab-cli quant targets --ions` and as the native step of a `flow run`, on the synthetic unit-resolution
files of `tools/lr_synthetic.py`: with the method values given (`scan_type`, `dwell_ms`), with the factor read from the data (no method value) and with the
step defaults (no ion column at all, in `quantions` and in the smaller `quanttargets`, which refuses `ions` on). Skipped on a machine without cargo, wasm-bindgen or node; in CI (GITHUB_ACTIONS) those are required and a missing one
fails the run, never skips it. Run by the `rest` shards of test.yml."""
import json
import sys
from pathlib import Path

import pytest
from cargo_util import CI, build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NAMES = ["LR_bench-noise-s1.mzML", "LR_bench-blank-s1.mzML", "LR_bench-s1.mzML"]
BLANK = "LR_bench-blank*"
# the parameters as the page sends them: the defaults of the step merged with the ones the plan writes
PARAMS = {"da": 0.5, "min_sn": 3, "min_points": 5, "min_shape": 0.5, "min_half": 0, "max_fwhm": 0, "max_asym": 0, "offset": "0", "blank_pattern": BLANK,
          "ms_level": 1, "smooth_half": 0, "valley": 10, "ions": False, "scan_type": "auto", "fill_ms": 0, "dwell_ms": 0, "scan_s": 0, "step_da": 0,
          "mass_lo": 0, "mass_hi": 0}
ION_COLUMNS = "area_ions,height_ions,sn_ions,ions_per_cps,ion_source,ion_scan_type"
NODE = """const [dir, params, names, targets, ...paths] = process.argv.slice(1);
const w = require(dir + '/mzlab_feat_wasm.js'), fs = require('fs');
const fds = paths.map(p => fs.openSync(p, 'r')), sizes = paths.map(p => fs.statSync(p).size);
const read = (k, off, len) => { const b = new Uint8Array(len); fs.readSync(fds[k], b, 0, len, off); return b; };
try { const r = w.flow_quant_targets(read, sizes, names, fs.readFileSync(targets), params); process.stdout.write(JSON.stringify({ csv: r.csv(), log: r.log(), warnings: JSON.parse(r.warnings()) })); }
catch (e) { process.stdout.write('ERROR ' + String(e)); }"""


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    if CI:
        import numpy  # noqa: F401  (required in CI: a missing numpy fails, never skips)
    else:
        pytest.importorskip("numpy")
    d = tmp_path_factory.mktemp("quant_targets_ions")
    import lr_synthetic
    lr_synthetic.make(d, 1)
    truth = json.loads((d / "LR_bench-s1_truth.json").read_text(encoding="utf-8"))
    rows = ["id,mz,rt_min,rt_max"] + [f"c{c['id']},{c['mz']},{c['rt_s'] / 60 - 0.3:.3f},{c['rt_s'] / 60 + 0.3:.3f}" for c in truth["compounds"][:15]]
    rows.append("away,333.3,0.1,0.4")   # no peak there: an absent row, its ion cells empty
    (d / "targets.csv").write_text("\n".join(rows) + "\n", encoding="utf-8")
    for pkg, feature in (("pkg", "quant_ions"), ("pkg_base", "quant_targets")):
        run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / pkg), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", feature)))
    build("-p", "mzlab-cli")
    for tag, params in (("method", {"ions": True, "scan_type": "sim", "dwell_ms": 5, "blank_pattern": BLANK}),
                        ("data", {"ions": True, "blank_pattern": BLANK}),
                        ("off", {"blank_pattern": BLANK})):
        plan = {"format": "mzflow/2", "inputs": [{"name": n, "type": "raw"} for n in NAMES] + [{"name": "targets.csv", "type": "report"}],
                "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + n for n in NAMES]}},
                          {"id": "qt", "step": "quant.targets@1", "in": {"raw": ["idx.index"], "targets": "file:targets.csv"}, "params": params}]}
        (d / f"plan_{tag}.json").write_text(json.dumps(plan), encoding="utf-8")
        cli("flow", "run", str(d / f"plan_{tag}.json"), "--in", str(d), "--out", str(d / f"run_{tag}"))
    return d


def wasm(work, params, runs, pkg="pkg"):
    paths = [str(work / runs / f"idx-{Path(n).stem}.mzidx") for n in NAMES]
    out = run("node", "-e", NODE, str(work / pkg), json.dumps(params), json.dumps(NAMES), str(work / "targets.csv"), *paths).stdout
    assert not out.startswith("ERROR"), out
    return json.loads(out)


def cli_run(work, tag, *flags):
    log = work / f"cli_{tag}.log.json"
    table = cli("quant", "targets", "--targets", str(work / "targets.csv"), *[str(work / n) for n in NAMES], "--blank-pattern", BLANK, *flags, "--log", str(log)).stdout
    return table, log.read_text(encoding="utf-8")


def same_three(work, tag, params, *flags):
    got = wasm(work, {**PARAMS, **params}, f"run_{tag}")
    table, log = cli_run(work, tag, *flags)
    assert got["csv"] == table == (work / f"run_{tag}" / "qt.csv").read_text(encoding="utf-8")
    assert got["log"] == log == (work / f"run_{tag}" / "qt.log.json").read_text(encoding="utf-8")
    return got


def test_the_method_values_give_the_same_ion_columns_and_log_in_the_wasm_the_cli_and_flow_run(work):
    got = same_three(work, "method", {"ions": True, "scan_type": "sim", "dwell_ms": 5}, "--ions", "--scan-type", "sim", "--set", "dwell_ms=5")
    lines = got["csv"].splitlines()
    assert lines[0].endswith(ION_COLUMNS), lines[0]
    cells = [l.split(",")[-6:] for l in lines[1:]]
    # a detected row has its ions and the factor 0.005 ions per cps (5 ms) from the method; an absent row has empty ion cells
    assert any(c[3] == "0.005" and c[4] == "method" and c[5] == "sim" and c[0] for c in cells), cells[:5]
    assert any(l.split(",")[7] == "absent" and not l.split(",")[-6] for l in lines[1:])
    log = json.loads(got["log"])
    assert all(f["ion_scale"] and f["ion_scale"][0]["ion_scale_choice"] for f in log["files"]), log["files"]
    assert any(c["key"] == "ion_scale" for c in log["choices"]), log["choices"]
    assert log["params"]["ions"] is True and log["params"]["scan_type"] == "sim" and log["params"]["dwell_ms"] == 5


def test_the_factor_read_from_the_data_gives_the_same_bytes_in_the_wasm_the_cli_and_flow_run(work):
    got = same_three(work, "data", {"ions": True}, "--ions")
    assert got["csv"].splitlines()[0].endswith(ION_COLUMNS)
    log = json.loads(got["log"])
    assert all("ion_scale" in f for f in log["files"]), log["files"]


def test_without_ions_the_wasm_the_cli_and_flow_run_write_no_ion_column(work):
    got = same_three(work, "off", {})
    assert ION_COLUMNS.split(",")[0] not in got["csv"].splitlines()[0]
    assert "ion_scale" not in got["log"]
    # the module the page loads when ions are off (no ion engine in it) gives the very same bytes
    base = wasm(work, {**PARAMS}, "run_off", "pkg_base")
    assert base["csv"] == got["csv"] and base["log"] == got["log"]


def error_of(work, pkg, params):
    return run("node", "-e", NODE, str(work / pkg), json.dumps({**PARAMS, **params}), json.dumps(NAMES), str(work / "targets.csv"),
               *[str(work / "run_off" / f"idx-{Path(n).stem}.mzidx") for n in NAMES]).stdout


def test_a_scan_type_without_ions_is_the_same_error_key_in_both_wasm_modules(work):
    for pkg in ("pkg", "pkg_base"):
        out = error_of(work, pkg, {"scan_type": "ems"})
        assert out.startswith("ERROR") and "err.quant.targets.needsIons" in out, (pkg, out)


def test_the_module_without_the_ion_engine_refuses_ions_on_by_its_own_key(work):
    out = error_of(work, "pkg_base", {"ions": True})
    assert out.startswith("ERROR") and "err.quant.targets.noIonBuild" in out, out


CARD = """globalThis.FLOW = {};
require(process.argv[1]);
const log = require('fs').readFileSync(process.argv[2], 'utf8');
process.stdout.write(JSON.stringify(FLOW.webQuantTargets.ionLines(log, m => m.key + ' ' + JSON.stringify(m.params))));"""


def card_lines(work, log_text):
    path = work / "card.log.json"
    path.write_text(log_text, encoding="utf-8")
    return json.loads(run("node", "-e", CARD, str(ROOT / "flow" / "lazy" / "flow-web-quanttargets.js"), str(path)).stdout)


def test_the_card_reads_one_line_per_file_and_polarity_with_the_factor_the_log_holds(work):
    """The data the card of the step reads (`ionLines` of flow-web-quanttargets.js over the log of the `quantions` .wasm): the method factor, 5 ms = 0.005 ions per cps."""
    log = wasm(work, {**PARAMS, "ions": True, "scan_type": "sim", "dwell_ms": 5}, "run_method")["log"]
    lines = card_lines(work, log)
    assert len(lines) == len(NAMES), lines
    for name, line in zip(NAMES, lines):
        key, params = line.split(" ", 1)
        assert key == "note.quant.targets.ionScale", line
        assert json.loads(params) == {"file": name, "polarity": "any", "factor": 0.005, "source": "method", "scan_type": "sim"}, line


def test_the_card_names_a_file_without_a_factor_and_a_run_without_ions_gets_no_line(work):
    got = wasm(work, {**PARAMS, "ions": True}, "run_data")
    for line in card_lines(work, got["log"]):
        assert line.startswith(("note.quant.targets.ionScale ", "note.quant.targets.ionScaleNone ")), line
    # the factor of a file with none, as the engine writes it: null, the card says so instead of printing a number
    log = json.loads(got["log"])
    log["files"][0]["ion_scale"][0]["ion_scale"] = None
    lines = card_lines(work, json.dumps(log))
    assert lines[0].startswith("note.quant.targets.ionScaleNone "), lines
    assert card_lines(work, wasm(work, {**PARAMS}, "run_off")["log"]) == []
