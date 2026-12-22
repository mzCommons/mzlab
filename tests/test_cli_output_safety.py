"""Failure injection for user-visible CLI destinations, independent of volume size."""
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
resource.setrlimit(resource.RLIMIT_FSIZE, (2048, 2048))
os.execv(sys.argv[1], sys.argv[1:])
"""


@pytest.fixture(scope="module")
def binary():
    return str(cli_bin())


@pytest.mark.skipif(os.name != "posix", reason="POSIX file limits and directory permissions")
@pytest.mark.parametrize("mode", ["short", "readonly"])
@pytest.mark.parametrize("command", ["msn lib build", "file convert", "llm tools"])
def test_keep_previous_output(binary, tmp_path, command, mode):
    if mode == "readonly" and os.geteuid() == 0:
        pytest.skip("root can write through directory permissions")
    folder = tmp_path / "results"
    folder.mkdir()
    args = command.split()
    target = folder / "previous.json"
    if command == "msn lib build":
        shutil.copy(MZML, tmp_path / "msn.mzML")
        manifest = tmp_path / "manifest.tsv"
        manifest.write_text("id\tneutral_formula\texpected_adduct\tfile\n" + "".join(
            f"STD-{i}\tC14H14N3O5\t[M+H]+\tmsn.mzML\n" for i in range(3)))
        args.append(str(manifest))
    elif command == "file convert":
        src = tmp_path / "sample.mzXML"
        src.write_text('<mzXML><msRun scanCount="1"><scan num="1" msLevel="1" peaksCount="2" '
                       'polarity="+" retentionTime="PT2S"><peaks precision="32" byteOrder="network" '
                       'pairOrder="m/z-int">QsgAAEL6AABDSAAAQiAAAA==</peaks></scan></msRun></mzXML>')
        args.append(str(src))
        target = folder / "converted"
    else:
        args.append("--json")
    convert = command == "file convert"
    if not convert:
        target.write_bytes(OLD)
    argv = [binary, *args, "--out", str(target)]
    if mode == "short":
        argv = [sys.executable, "-c", LIMIT, *argv]
    else:
        folder.chmod(0o555)
    try:
        result = subprocess.run(argv, cwd=tmp_path, capture_output=True, text=True)
    finally:
        folder.chmod(0o755)
    assert result.returncode == 6, (result.stdout[-500:], result.stderr[-500:])
    assert str(target) in result.stderr + result.stdout
    if convert:
        assert not list(target.glob("*.mzML"))
    else:
        assert target.read_bytes() == OLD
    assert not list(folder.rglob("*.part"))
