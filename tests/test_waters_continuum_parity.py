"""Parity of the Waters continuum scans of a tandem quadrupole (6-byte records whose ion count has a power of 4): the mzML of the readers module (.wasm, what the site
writes) is byte for byte the one of `mzlab-cli file convert`. Invented data (`tools/waters_sintetico.py`), the tools and skips of `test_lettori_parita.py`."""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / "tests"), str(ROOT / "tools")]
import waters_sintetico  # noqa: E402
from test_lettori_parita import da_cli, da_wasm, first_diff, sha, tools  # noqa: E402,F401  (`tools` is the fixture)


def test_waters_continuum_counts_above_16_bits_equal_the_cli(tools):  # noqa: F811
    """Every scan is read, none counted as damaged, each with the precursor of its function."""
    ds = waters_sintetico.write_continuum(tools["tmp"] / "in_waters_continuum")
    cli = da_cli(tools, "waters_continuum", ds)
    wasm = da_wasm(tools, "waters", ds)
    assert cli.count(b"<spectrum ") == 12
    assert cli.count(b'name="selected ion m/z" value="320.5"') == 12
    assert b"warn.waters.damaged" not in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
