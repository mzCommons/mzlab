"""`peak table --rt-ref` in the site: the engine .wasm (`manual_rtref`, `manual_rtref_windows`, `manual_rtref_column`) and the lazy `rotte` .wasm (`manual_table`),
called in the order of `manTable` in rust-worker.js, write byte for byte the CSV of `mzlab-cli peak table --traces F --windows W --rt-ref SPEC --sums`, and the engine's
evidence is the `rt_ref` member of the CLI's `--json`: an applied shift, a search too narrow (nothing moves) and an ion that is no channel; a `follow` window
starts in each sample from the difference of the two reference shifts. The app's op `manint`
(`manint_rtref::table_any`) is pinned to the CLI in `manual_table_rtref_tests.rs`. Synthetic traces. Skipped on a machine without cargo, wasm-bindgen or node;
in CI a missing tool fails."""
import csv
import io
import json
import math

import pytest
from cargo_util import build, cli, run, wasm_leg, wasm_module

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NODE = """const [dir, rotte, files, windows, spec, mode] = process.argv.slice(2);
const fs = require('fs'), t = p => fs.readFileSync(p, 'utf8');
const w = require(dir + '/mzlab_wasm.js'), r = require(rotte + '/mzlab_rotte_wasm.js');
const ev = w.manual_rtref(t(files), spec);
if (mode === 'evidence' || ev[0] === 'E') { process.stdout.write(ev); } else {
  const moved = w.manual_rtref_windows(t(windows), ev);
  const table = r.manual_table(t(files), moved, true);
  process.stdout.write(w.manual_rtref_column(table, ev));
}"""


def channel(q1, apex):
    rt = [round(i * 0.01, 2) for i in range(800)]
    y = [round(100 + (i * 7919) % 13 + 5000 * math.exp(-(((x - apex) / 0.06) ** 2)), 1) for i, x in enumerate(rt)]
    return {"q1": q1, "rt": rt, "y": y}


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    w = tmp_path_factory.mktemp("manrtref")
    files = [{"name": f"{n}.mzML", "transitions": [channel(200.1, 3.0 + d), channel(300.2, 5.0 + d)]} for n, d in (("a", 0.0), ("b", 0.3), ("c", -0.2))]
    (w / "files.json").write_text(json.dumps(files), encoding="utf-8")
    wins = [{"file": i, "tr": 0, "a": 2.8, "b": 3.2, "baseline": "line", "line": [2.8, 100, 3.2, 100], "label": "x, y"} for i in range(3)]
    (w / "windows.json").write_text(json.dumps({"windows": wins, "columns": ["state"]}), encoding="utf-8")
    (w / "follow.json").write_text(json.dumps({"windows": [{"file": 0, "tr": 0, "a": 2.8, "b": 3.2, "follow": True}], "max_shift": 0.1}), encoding="utf-8")
    build("-p", "mzlab-cli")
    build("--target", "wasm32-unknown-unknown", "-p", "mzlab-wasm")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(w / "pkg"), "target/wasm32-unknown-unknown/release/mzlab_wasm.wasm")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(w / "rotte"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-rotte-wasm")))
    (w / "run.js").write_text(NODE, encoding="utf-8")
    return w


def site(work, spec, mode="table", windows="windows.json"):
    return run("node", str(work / "run.js"), str(work / "pkg"), str(work / "rotte"), str(work / "files.json"), str(work / windows), spec, mode).stdout


def app(work, spec, *more, windows="windows.json"):
    return cli("peak", "table", "--traces", str(work / "files.json"), "--windows", str(work / windows), "--sums", "--rt-ref", spec, *more)


@pytest.mark.parametrize("spec,shifts", [("300.2@5", ["0", "0.3", "-0.2"]), ("300.2@4:0.1", ["0", "0", "0"]), ("450@5", ["0", "0", "0"])])
def test_the_site_table_and_evidence_are_the_cli_bytes(work, spec, shifts):
    p = app(work, spec)
    got = site(work, spec)
    assert got == p.stdout
    head, *rows = list(csv.reader(io.StringIO(p.stdout)))
    assert head[-1] == "rt_shift_min"
    col = head.index("sample_id")
    assert [r[-1] for r in sorted((r for r in rows if r[1] != "sum"), key=lambda r: int(r[col]))] == shifts
    doc = json.loads(app(work, spec, "--json").stdout)
    assert json.dumps(doc["rt_ref"], separators=(",", ":")) == json.dumps(json.loads(site(work, spec, "evidence")), separators=(",", ":"))
    assert [e["rt_shift_min"] for e in doc["rt_ref"]] == [float(s) for s in shifts]


def test_a_bad_spec_is_the_same_key_in_the_site(work):
    got = site(work, "300.2")
    assert got.startswith("E") and '"err.rt.ref.spec"' in got, got


def test_a_follow_window_starts_from_each_sample_reference_in_the_site_too(work):
    p = app(work, "300.2@5", windows="follow.json")
    assert site(work, "300.2@5", windows="follow.json") == p.stdout
    head, *rows = list(csv.reader(io.StringIO(p.stdout)))
    at = {c: head.index(c) for c in ("start_min", "end_min", "origin", "shift_min", "sample_id")}
    late = {r[at["sample_id"]]: r for r in rows if r[1] != "sum"}
    # the late and the early sample: the reference explains their drift, the apex search adds nothing and max_shift 0.1 refuses nothing
    assert [late[i][at["start_min"]] for i in "012"] == ["2.8", "3.1", "2.6"]
    assert [late[i][at["origin"]] for i in "12"] == ["applied", "applied"]
    assert [late[i][at["shift_min"]] for i in "12"] == ["0.000", "0.000"]
    shifts = json.loads(app(work, "300.2@5", "--shifts", windows="follow.json").stdout)
    assert [(s["a"], s["b"]) for s in shifts] == [(3.1, 3.5), (2.6, 3.0)]


def test_replay_snapped_limits_in_the_site_and_cli(work, tmp_path):
    tr = channel(200.1, 0.0)
    tr["rt"] = [i * 0.0078125 for i in range(len(tr["rt"]))]
    files, windows = tmp_path / "files.json", tmp_path / "windows.json"
    files.write_text(json.dumps([{"name": "edge", "transitions": [tr]}]), encoding="utf-8")
    script = """const read = p => require('fs').readFileSync(p, 'utf8');
    process.stdout.write(require(process.argv[1]).manual_table(read(process.argv[2]), read(process.argv[3]), false));"""

    def integrate(a, b):
        windows.write_text(json.dumps([{"file": 0, "tr": 0, "a": a, "b": b, "baseline": "zero"}]), encoding="utf-8")
        native = cli("peak", "table", "--traces", str(files), "--windows", str(windows)).stdout
        assert run("node", "-e", script, str(work / "rotte" / "mzlab_rotte_wasm.js"), str(files), str(windows)).stdout == native
        return native

    original = integrate(-0.001, 0.15)
    row = next(csv.DictReader(io.StringIO(original)))
    assert (float(row["start_min"]), float(row["end_min"])) == (0, tr["rt"][19])
    assert integrate(float(row["start_min"]), float(row["end_min"])) == original
