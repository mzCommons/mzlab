"""An mzML whose scans state no retention time, whole or in part (#7480), is told alike by the site (engine .wasm through Node) and by the CLI, which reads with the engine of the
app: the same `.mzidx` bytes, the same scans counted as damaged, `null` in place of every missing time. Synthetic file. Skipped without cargo, wasm-bindgen or node; required in CI."""
import json
import re
import subprocess
from pathlib import Path

import pytest
from cargo_util import build, cli_argv, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
TIMES = {"none": lambda i: None, "zero": lambda i: i * 0.1 if i else None,
         "gap": lambda i: None if i in (2, 4) else i * 0.1 + 0.1, "all": lambda i: i * 0.1 + 0.1}
NODE = """const [dir, mzml, out] = process.argv.slice(2);
const w = require(dir + '/mzlab_wasm.js'), fs = require('fs'), path = require('path'), b = fs.readFileSync(mzml), fd = fs.openSync(out, 'w');
const read = (o, n) => b.subarray(o, o + n), p = Array.from(w.prepare_upload(b.length, read, path.basename(mzml), undefined, undefined, 0));
const stats = JSON.parse(w.build_mzidx(b.length, read, (o, d) => fs.writeSync(fd, d, 0, d.length, o), p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7], 256, undefined, undefined, 0, undefined));
fs.closeSync(fd);
const x = fs.readFileSync(out), e = new w.Engine();
e.open_index(0, x.length, (o, n) => x.subarray(o, o + n));
process.stdout.write(JSON.stringify({ damaged: stats.damaged, items: JSON.parse(e.lr_items(0, path.basename(mzml), b.length, read, '{}')),
  scans: JSON.parse(e.route(0, '/api/scanlist', 'level=1')), channels: JSON.parse(e.route(0, '/api/channels', '')) }));"""


def mzml(time_of):
    array = ('<binaryDataArray encodedLength="24"><cvParam accession="MS:1000523" name="64-bit float"/><cvParam accession="MS:1000576" name="no compression"/>'
             '<cvParam accession="{}" name="a"/><binary>AAAAAAAAWUAAAAAAAABpQA==</binary></binaryDataArray>')
    rows = []
    for i in range(6):
        t = time_of(i)
        term = "" if t is None else f'<cvParam accession="MS:1000016" name="scan start time" value="{t:.1f}" unitAccession="UO:0000031" unitName="minute"/>'
        rows.append(f'<spectrum index="{i}" id="scan={i + 1}" defaultArrayLength="2"><cvParam accession="MS:1000511" name="ms level" value="1"/>'
                    f'<cvParam accession="MS:1000130" name="positive scan"/><cvParam accession="MS:1000127" name="centroid spectrum"/><scanList count="1"><scan>{term}</scan></scanList>'
                    f'<binaryDataArrayList count="2">{array.format("MS:1000514")}{array.format("MS:1000515")}</binaryDataArrayList></spectrum>')
    return ('<?xml version="1.0" encoding="utf-8"?>\n<mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><run id="r"><spectrumList count="6">'
            + "".join(rows) + "</spectrumList></run></mzML>\n")


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    d = tmp_path_factory.mktemp("notime")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "eng"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-wasm")))
    build("-p", "mzlab-cli")
    (d / "run.js").write_text(NODE, encoding="utf-8")
    for name, time_of in TIMES.items():
        (d / f"{name}.mzML").write_text(mzml(time_of), encoding="utf-8")
    return d


def cli(*args):
    return subprocess.run([str(a) for a in cli_argv(*args)], cwd=ROOT, capture_output=True, encoding="utf-8")   # a gap is a partial read: exit 3, not a failure


def answer(p, code):
    assert p.returncode == code, p.stderr[-1500:]
    return json.loads(p.stdout)


@pytest.mark.parametrize("name", list(TIMES))
def test_the_site_and_the_cli_tell_the_missing_times_alike(work, name):
    f, code, cache = str(work / f"{name}.mzML"), 3 if name == "gap" else 0, str(work / f"cache_{name}")
    p = subprocess.run(["node", str(work / "run.js"), str(work / "eng"), f, str(work / f"{name}.mzidx")], capture_output=True, encoding="utf-8")
    site = answer(p, 0)
    # one index, byte for byte
    key = answer(cli("file", "index", f, "--cache", cache), code)["files"][0]["key"]
    assert (Path(cache) / key).read_bytes() == (work / f"{name}.mzidx").read_bytes()
    # the counts
    sample = answer(cli("file", "info", f, "--json"), code)["files"][0]["samples"][0]
    lost = sample.get("partial", {"declared": 6, "read": 6})
    assert site["damaged"] == lost["declared"] - lost["read"] == (2 if name == "gap" else 0)
    # the times: null everywhere in a file that states none
    scans = answer(cli("spectrum", "list", f, "--json"), code)["scans"]
    assert {s["scan_id"]: s["rt_min"] for s in scans} == dict(zip(site["scans"]["sid"], site["scans"]["rt"]))
    assert sample["channels"]["channels"] == site["channels"]["channels"]
    drop = lambda i: {k: v for k, v in i["info"].items() if k != "sha256"}
    assert [drop(i) for i in sample["items"]["items"]] == [drop(i) for i in site["items"]]
    trace = answer(cli("trace", "chrom", f, "--id", "tic"), code)["points"]
    said = [x["key"] for x in sample["read_report"]["parts"] if x.get("key")]
    if name == "none":
        assert set(site["scans"]["rt"]) == {None} and {x for x, _ in trace} == {None}
        assert site["items"][0]["info"]["no_times"] is True and said == ["warn.file.noTimes"]
        assert re.fullmatch(r"rt_min,intensity\n(,[\d.]+\n){6}", cli("trace", "chrom", f, "--id", "tic", "--format", "csv").stdout)
    else:
        assert "no_times" not in site["items"][0]["info"] and said == (["warn.file.damaged"] if name == "gap" else [])
        assert None not in site["scans"]["rt"]
