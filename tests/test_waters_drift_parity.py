"""Parity of the drift times of a Waters ion-mobility folder (`_funcNNN.ind` and `.cdt`): the mzML of the readers module (.wasm, what the site writes) is byte for byte
the one of `mzlab-cli file convert`. Invented data (`tools/waters_sintetico.py`), the tools and skips of `test_lettori_parita.py`."""
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / "tests"), str(ROOT / "tools")]
import waters_sintetico  # noqa: E402
from test_lettori_parita import da_cli, da_wasm, first_diff, sha, tools  # noqa: E402,F401  (`tools` is the fixture)


@pytest.mark.parametrize("version", [0, 2])
def test_waters_drift_times_equal_the_cli(tools, version):  # noqa: F811
    """Every spectrum keeps one array of drift times, in both layouts of the files."""
    ds = waters_sintetico.write_drift(tools["tmp"] / f"in_waters_drift_{version}", version=version)
    cli = da_cli(tools, f"waters_drift_{version}", ds)
    wasm = da_wasm(tools, "waters", ds)
    assert cli.count(b"<spectrum ") == cli.count(b'"MS:1003007"') == 6
    assert b"drift times" not in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
