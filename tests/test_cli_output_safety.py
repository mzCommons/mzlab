"""Failure injection for user-visible CLI destinations, independent of volume size."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

import pytest
from cargo_util import cli_bin

ROOT = Path(__file__).resolve().parents[1]
MZML = ROOT / "tests/golden/ref/msntree_rotta/msn.mzML"
OLD = b"previous output\n"
# Limit only the CLI, never pytest or the build. Ignore SIGXFSZ so writes
# return an error and exercise recovery rather than killing the process.
LIMIT = """
import os, resource, signal, sys
signal.signal(signal.SIGXFSZ, signal.SIG_IGN)
resource.setrlimit(resource.RLIMIT_FSIZE, (int(sys.argv[1]),) * 2)
os.execv(sys.argv[2], sys.argv[2:])
"""


@pytest.fixture(scope="module")
def binary():
    return str(cli_bin())


# Exercise the real dispatcher, including commands with their own writers.
# Keep arguments local and deterministic, with no vendor data or network.
CASES = {
    "quant union": "targets.csv",
    "quant targets": "--targets targets.csv msn.mzML",
    "table pfas": "tablediff/a.mzfeat",
    "table row": "tablediff/a.mzfeat --id 1",
    "table slots": "tablediff/a.mzfeat --id 1",
    "table card": "tablediff/a.mzfeat --id 1",
    "table kinetics": "tablediff/a.mzfeat --id 1",
    "table pair": "pair/pos.mzfeat pair/neg.mzfeat",
    "table polpair": "polpair/pos.mzfeat polpair/neg.mzfeat",
    "table diff": "tablediff/a.mzfeat tablediff/b.mzfeat",
    "file sequence": "sequence/synthetic-v66.sld",
    "file functions": "msn.mzML",
    "file index": "msn.mzML",
    "trace cascade": "msn.mzML",
    "raw masscal": "msn.mzML",
    "raw cache": "msn.mzML",
    "file list": ".",
    "file info": "msn.mzML",
    "file items": "msn.mzML",
    "file method": "msn.mzML",
    "file channels": "msn.mzML",
    "spectrum get": "msn.mzML --scan 1",
    "spectrum list": "msn.mzML",
    "spectrum header": "msn.mzML --scan 1",
    "estimate": "msn.mzML",
    "features": "msn.mzML --notes notes.json",
    "sample table": "msn.mzML",
    "trace xic": "msn.mzML --mz 100 --ppm 5",
    "raw info": "msn.mzML",
    "raw scan": "msn.mzML --rt 0,1",
    "raw where": "msn.mzML --mz 100",
    "raw xic": "msn.mzML --mz 100 --rt 0,1",
    "raw events": "msn.mzML",
    "raw mdf": "msn.mzML --md 0-0.5",
    "raw ms2": "list msn.mzML",
    "llm tools": "--json",
    "msn lib build": "",
    "file convert": "",
}


@pytest.mark.skipif(os.name != "posix", reason="POSIX file limits and directory permissions")
@pytest.mark.parametrize("mode", ["short", "readonly"])
@pytest.mark.parametrize("command", CASES)
def test_keep_previous_output(binary, tmp_path, command, mode):
    if mode == "readonly" and os.geteuid() == 0:
        pytest.skip("root can write through directory permissions")
    folder = tmp_path / "results"
    folder.mkdir()
    data = ROOT / "crates/mzlab-feat/tests/data"
    if command == "file sequence":
        data = ROOT / "crates/mzlab-cli/tests/data"
    args = command.split() + [str(data / x) if "/" in x else x for x in CASES[command].split()]
    shutil.copy(MZML, tmp_path / "msn.mzML")
    if command.startswith("quant "):
        (tmp_path / "targets.csv").write_text("id,mz,rt,rt_min,rt_max\n1,100,1,0,2\n")
    target = folder / "previous.json"
    if command == "msn lib build":
        manifest = tmp_path / "manifest.tsv"
        manifest.write_text("id\tneutral_formula\texpected_adduct\tfile\n" + "".join(
            f"STD-{i}\tC14H14N3O5\t[M+H]+\tmsn.mzML\n" for i in range(16)))
        args.append(str(manifest))
    elif command == "file convert":
        src = tmp_path / "sample.mzXML"
        src.write_text('<mzXML><msRun scanCount="1"><scan num="1" msLevel="1" peaksCount="2" '
                       'polarity="+" retentionTime="PT2S"><peaks precision="32" byteOrder="network" '
                       'pairOrder="m/z-int">QsgAAEL6AABDSAAAQiAAAA==</peaks></scan></msRun></mzXML>')
        args.append(str(src))
        target = folder / "converted"
    convert = command == "file convert"
    argv = [binary, *args, "--out", str(target)]
    # Avoid limiting the index/cache writes that precede --out. For these
    # commands inject ENOSPC at the destination only, through a device.
    device = mode == "short" and command not in {"file convert", "msn lib build", "llm tools"}
    env = dict(os.environ, MZLAB_CACHE=str(tmp_path / "cache"))
    if device:
        if not Path("/dev/full").is_char_device():
            pytest.skip("requires /dev/full")
        target.symlink_to("/dev/full")
    elif not convert:
        target.write_bytes(OLD)
    if mode == "readonly":
        folder.chmod(0o555)
    elif not device:
        argv = [sys.executable, "-c", LIMIT, "65536" if command == "msn lib build" else "2048", *argv]
    try:
        result = subprocess.run(argv, cwd=tmp_path, env=env, capture_output=True, text=True)
    finally:
        folder.chmod(0o755)
    assert result.returncode == 6, (result.stdout[-500:], result.stderr[-500:])
    assert str(target) in result.stderr + result.stdout
    if device:
        assert target.is_symlink()
    elif convert:
        assert not list(target.glob("*.mzML"))
    else:
        assert target.read_bytes() == OLD
    assert not list(folder.rglob("*.part"))


def test_catalog_advertises_output_errors(binary):
    rows = json.loads(subprocess.check_output([binary, "commands", "--json"]))["commands"]
    outputs = [row for row in rows if "--out " in row["synopsis"]]
    assert outputs
    # Compact rows omit exit codes when they match the default (+6 for --out).
    assert not [row["synopsis"] for row in outputs if "6" not in row.get("exit_codes", "6")]


@pytest.mark.skipif(os.name != "posix", reason="POSIX file limits")
def test_mcp_plan_short_write(binary, tmp_path):
    plans = tmp_path / "plans"
    plans.mkdir()
    target = plans / "test.json"
    target.write_bytes(OLD)
    request = {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
               "params": {"name": "plan_propose",
                          "arguments": {"name": "test", "plan": {"note": "x" * 8192}}}}
    argv = [sys.executable, "-c", LIMIT, "2048", binary, "mcp", "--root", str(tmp_path)]
    response = subprocess.check_output(argv, input=json.dumps(request) + "\n", text=True)
    reply = json.loads(response)["result"]
    assert reply["isError"]
    error = json.loads(reply["content"][0]["text"])
    assert reply["_meta"]["mzlab"]["exit_code"] == error["code"] == 6
    assert error["error_key"] == "err.cli.out"
    assert Path(error["params"]["path"]) == target
    assert target.read_bytes() == OLD
    assert not list(plans.glob("*.part"))
