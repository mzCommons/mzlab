"""The ion scale of the integrations table in the site: the lazy .wasm `raw` (mzlab-raw-wasm, through Node: `manual_table_ions(files, windows, sums, ions)` and
`manual_ion_choices(files, ions)`, the calls rust-manions.js makes) writes byte for byte the text `mzlab-cli peak table --ions` writes for the same traces and request, for
each scan type (ems, epi, q1, sim, other); the module `rotte` (`manual_table`) is untouched. Synthetic counts (20 cps per ion), no files of the lab.
Skipped on a machine without cargo, wasm-bindgen or node; in CI (GITHUB_ACTIONS) those are required and a missing one fails. Run by the `rest` shards of test.yml."""
import json
import sys
from pathlib import Path

import pytest
from cargo_util import build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NODE = """const [dir, filesPath, windowsPath, ionsPath, mode] = process.argv.slice(2);
const m = require(dir + '/mzlab_raw_wasm.js'), fs = require('fs');
const t = p => fs.readFileSync(p, 'utf8');
const out = mode === 'choices' ? m.manual_ion_choices(t(filesPath), t(ionsPath)) : m.manual_table_ions(t(filesPath), t(windowsPath), mode !== 'table_plain', t(ionsPath));
process.stdout.write(out);"""

WINDOWS = '[{"file":0,"tr":0,"a":1.7,"b":2.3},{"file":1,"tr":0,"a":1.7,"b":2.3}]'

# the sample doc each CLI request implies, and the CLI flags that give it
CASES = {
    "ems": (["--scan-type", "ems", "--set", "fill_ms=100"], '"scan_type":"ems","scan_from":"scan type given","fill_ms":100'),
    "epi": (["--scan-type", "epi", "--set", "fill_ms=250"], '"scan_type":"epi","scan_from":"scan type given","fill_ms":250'),
    "q1": (["--scan-type", "q1", "--set", "scan_s=2,step_da=0.1,mass_lo=100,mass_hi=300"],
           '"scan_type":"q1","scan_from":"scan type given","scan_s":2,"step_da":0.1,"mass_lo":100,"mass_hi":300'),
    "sim": (["--scan-type", "sim", "--set", "dwell_ms=50"], '"scan_type":"sim","scan_from":"scan type given","dwell_ms":50'),
    "other": (["--scan-type", "other"], '"scan_type":"other","scan_from":"scan type given"'),
}


def trace(scale):
    t, y, s = [], [], 3
    for i in range(400):
        x = i * 0.01
        s = (s * 6364136223846793005 + 1442695040888963407) % (1 << 64)
        bg = (s >> 33) % 3
        peak = round(40.0 * scale * 2.718281828459045 ** (-(((x - 2.0) / 0.1) ** 2)))
        t.append(f"{x:.2f}")
        y.append(str((bg + peak) * 20))
    return '{"q1":100.1,"rt":[%s],"y":[%s]}' % (",".join(t), ",".join(y))


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    w = tmp_path_factory.mktemp("manions")
    files = '[{"name":"a.mzML","transitions":[%s]},{"name":"b.mzML","transitions":[%s]}]' % (trace(1.0), trace(2.0))
    (w / "files.json").write_text(files, encoding="utf-8")
    (w / "windows.json").write_text(WINDOWS, encoding="utf-8")
    build("-p", "mzlab-cli")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(w / "pkg"),
        str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-raw-wasm")))
    (w / "run.js").write_text(NODE, encoding="utf-8")
    return w


def wasm(work, ions, mode="table"):
    (work / "ions.json").write_text(ions, encoding="utf-8")
    p = run("node", str(work / "run.js"), str(work / "pkg"), str(work / "files.json"), str(work / "windows.json"), str(work / "ions.json"), mode)
    return p.stdout


@pytest.mark.parametrize("kind", list(CASES))
def test_the_wasm_table_is_the_cli_table_byte_for_byte(work, kind):
    flags, member = CASES[kind]
    ions = '{"samples":[{%s,"traces":[]},{%s,"traces":[]}]}' % (member, member)
    p = cli("peak", "table", "--traces", str(work / "files.json"), "--windows", str(work / "windows.json"), "--sums", "--ions", *flags)
    got = wasm(work, ions)
    assert got == p.stdout, kind
    head = got.splitlines()[0].split(",")
    assert head[-7:] == ["area_ions", "height_ions", "noise_ions", "sn_ions", "ions_per_cps", "ion_source", "ion_scan_type"]
    assert got.splitlines()[1].split(",")[-1] == kind


def test_the_choices_name_each_sample_and_the_cps_table_is_untouched(work):
    flags, member = CASES["sim"]
    ions = '{"samples":[{%s},{%s}]}' % (member, member)
    choices = json.loads(wasm(work, ions, "choices"))
    assert [c["sample"] for c in choices] == ["a", "b"]
    assert all(c["scan_type"] == "sim" and c["facts"] == {"dwell_ms": 50} for c in choices)
    plain = cli("peak", "table", "--traces", str(work / "files.json"), "--windows", str(work / "windows.json"), "--sums").stdout
    with_ions = wasm(work, ions)
    assert all(b.startswith(a) for a, b in zip(plain.splitlines(), with_ions.splitlines()))


def test_an_unknown_scan_type_is_the_engines_error(work):
    out = wasm(work, '{"samples":[{"scan_type":"qqq"}]}')
    assert out.startswith("E{") and "err.manint.ions" in out


# a full-scan file: the scans name the scan type and the factor is the one `trace xic --ions` gives, the same for every channel of the sample
FULLSCAN = {
    "ems": ("EMS", ["--set", "fill_ms=100"], '"fill_ms":100'),
    "epi": ("EPI", ["--set", "fill_ms=250"], '"fill_ms":250'),
    "q1": ("Q1", ["--set", "scan_s=2,step_da=0.1,mass_lo=100,mass_hi=300"], '"scan_s":2,"step_da":0.1,"mass_lo":100,"mass_hi":300'),
    "other": (None, [], ""),
}


def full_scan_file(path, name):
    """Scans every 3 s of whole numbers of 20 cps (an ion at 241.3 peaking at 3 min) that name `name` as their experiment, and the same peak as an SRM channel."""
    import dati_sintetici as ds
    import numpy as np
    peak = lambda t: round(40.0 * np.exp(-0.5 * ((t - 3.0) / 0.15) ** 2)) * 20.0
    rts = [0.5 + 0.05 * i for i in range(120)]
    specs = []
    for i, rt in enumerate(rts):
        mz, it = [150.0 + i % 7], [20.0]
        if peak(rt) > 0:
            mz.append(241.3)
            it.append(peak(rt))
        sp = ds._spec(i, rt, np.array(mz), np.array(it), filt="+ p ESI Q1MS [100.000-400.000]")
        if name:
            sp = sp.replace("<scanList", '<userParam name="analyst scan type" value="%s"/><scanList' % name, 1)
        specs.append(sp)
    y = [peak(t) + 20.0 for t in rts]
    cid = "SRM SIC Q1=241.3 Q3=100.1 sample=1 period=1 experiment=1 transition=0 ce=20 name=Quant"
    ds._write(path, specs, [ds._chrom(0, cid, np.array(rts), np.array(y))])
    return rts, y


@pytest.mark.parametrize("kind", list(FULLSCAN))
def test_the_wasm_table_of_a_full_scan_file_is_the_cli_table_byte_for_byte(work, kind):
    name, flags, member = FULLSCAN[kind]
    f = work / f"{kind}.mzML"
    rts, y = full_scan_file(f, name)
    (work / "w1.json").write_text('[{"file":0,"tr":0,"a":2.5,"b":3.5}]', encoding="utf-8")
    p = cli("peak", "table", str(f), "--windows", str(work / "w1.json"), "--ions", *flags)
    # the site asks the engine for the factor of the scans (api/xicions) and hands it to the table: the same number `trace xic --ions` writes
    t = json.loads(cli("trace", "xic", str(f), "--mz", "241.3", "--da", "0.4", "--ions", *flags).stdout)["evidence"]["ion_scale"]
    assert t["scan_type"] == kind
    tr = {"id": 0, "q1": 241.3, "q3": 100.1, "ce": 20, "name": "Quant", "dwell": None,
          "rt": [round(x, 4) for x in rts], "y": [round(v, 1) for v in y]}
    files = json.dumps([{"name": f.name, "transitions": [tr]}])
    sep = "," if member else ""
    ions = '{"samples":[{"scan_type":"%s","scan_from":"%s"%s%s,"traces":[{"ions_per_cps":%s}]}]}' % (
        kind, "the scans of the file (as trace xic --ions)", sep, member, t["ions_per_cps"])
    (work / "files1.json").write_text(files, encoding="utf-8")
    (work / "ions1.json").write_text(ions, encoding="utf-8")
    got = run("node", str(work / "run.js"), str(work / "pkg"), str(work / "files1.json"), str(work / "w1.json"), str(work / "ions1.json"), "table_plain")
    assert got.stdout == p.stdout, kind
    assert got.stdout.splitlines()[1].split(",")[-3:] == [str(t["ions_per_cps"]), "trace", kind]
