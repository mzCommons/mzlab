"""The detector delay applied at conversion (`file convert --dad-delay`, step parameter `dad_delay`) on the site: `to_mzml_with` of the `sciex` module writes the
bytes of `mzlab-cli file convert` with the same delay (auto, minutes, with and without the optical matrix), and with no delay the file of a conversion that never had
the option. The app's Flow is compared with the CLI in crates/mzlab-desktop/tests/parity_dad_delay.rs. Synthetic pair `daddelay` of tools/wiff_dad_mrm.py (MS peaks
0.15 min after the UV ones). Skipped without cargo, wasm-bindgen or node on a local machine only."""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

import pytest
from cargo_util import build, cli_bin, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    d = tmp_path_factory.mktemp("daddelay")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "mod"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-lettori-wasm", "--no-default-features", "--features", "sciex-cold")))
    build("-p", "mzlab-cli")
    subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_dad_mrm.py"), str(d / "ref")], check=True, capture_output=True)
    return d


def site(work, name, delay, dad=False):
    pair = [work / "ref" / "daddelay.wiff", work / "ref" / "daddelay.wiff.scan"]
    out = work / f"{name}.site.mzML"
    env = {**os.environ, "MZLAB_DAD": "1" if dad else "0", "MZLAB_DAD_DELAY": delay}
    subprocess.run(["node", str(ROOT / "tests" / "mzml_scarica_node.js"), str(work / "mod"), str(out), "0", "standard", *map(str, pair)], check=True, env=env, cwd=ROOT)
    return out.read_bytes()


def cli(work, name, *opts):
    out = work / f"{name}.cli"
    p = run(str(cli_bin()), "file", "convert", str(work / "ref" / "daddelay.wiff"), "--out", str(out), "--fresh", "--workers", "1", *opts)
    return (out / "daddelay.mzML").read_bytes(), p.stderr


def applied(mzml):
    m = re.search(rb'name="mzLab dad delay" value="([^"]*)"', mzml)
    return json.loads(m.group(1).decode().replace("&quot;", '"')) if m else None


@pytest.mark.parametrize(("name", "delay", "dad", "opts"), [
    ("auto", "auto", False, ["--dad-delay", "auto"]),
    ("given", "-0.05", False, ["--dad-delay", "-0.05"]),
    ("matrix", "0.2", True, ["--dad-delay", "0.2", "--set", "conv.dad=true"]),
    ("off", "", False, []),
])
def test_the_site_writes_the_bytes_of_the_cli(work, name, delay, dad, opts):
    s = site(work, name, delay, dad)
    c, err = cli(work, name, *opts)
    assert s == c, name
    if not opts:
        assert applied(c) is None and b"mzLab dad delay" not in c
        assert "--dad-delay auto" in err, "the hint names the option when the UV and the MS disagree"
    else:
        assert f"dad delay: {work / 'ref' / 'daddelay.wiff'}: " in err, err
    if dad:
        # the rows of the optical matrix move with the traces: the first one (0 min on the detector) is at the delay
        uv = c[c.index(b'id="uv=0"'):]
        assert re.search(rb'name="scan start time" value="([^"]+)"', uv).group(1) == delay.encode()


def test_auto_takes_the_estimate_and_moves_the_uv_onto_the_ms_clock(work):
    c, _ = cli(work, "auto2", "--dad-delay", "auto")
    a = applied(c)
    assert a["source"] == "auto" and a["peaks"] >= 1 and abs(a["min"] - 0.15) < 0.01, a
    # the converted file has the UV trace on the MS clock: the estimate on it is about 0, against 0.15 on the source
    for f, want in ((work / "auto2.cli" / "daddelay.mzML", 0.0), (work / "ref" / "daddelay.wiff", 0.15)):
        d = json.loads(run(str(cli_bin()), "dad", "delay", str(f)).stdout)["delay"]["delay"]
        assert abs(d - want) < 0.01, (f, d)


def test_a_bad_delay_is_a_usage_error(work):
    p = subprocess.run([str(cli_bin()), "file", "convert", str(work / "ref" / "daddelay.wiff"), "--out", str(work / "bad"), "--dad-delay", "soon"], capture_output=True, text=True)
    assert p.returncode == 2 and "--dad-delay soon" in p.stderr
