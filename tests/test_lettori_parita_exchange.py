"""The small exchange formats (`.spc`, GAML, AnIML, `.mea`, mzDB, TotalChrom `.raw`): the module of the site and the CLI write the same mzML of the same invented run (docs/agenti/readers-module.md)."""
import gzip

import pytest

from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


@pytest.mark.parametrize("name, spectra", [("run.spc", 4), ("array.spc", 0), ("run.gaml", 4), ("run.animl", 4), ("run.mea", 0), ("run.mzDB", 4), ("run.raw", 0)])
def test_a_small_format_equals_cli(tools, name, spectra):
    base = tools["tmp"] / "in_exchange"
    synthetic(base)
    ds = base / "synthetic/exchange" / name
    cli = da_cli(tools, "exchange_" + name.replace(".", "_"), ds, "--set", "conv.dad=true")      # the page always asks for the UV spectra
    wasm = da_wasm(tools, "traces" if name == "run.raw" else "exchange", ds)      # a trace alone goes with the runs without mass spectra
    assert cli.count(b'name="ms level"') == spectra
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


def test_a_packed_mea_equals_its_mea(tools):
    """The page inflates a `.mea.gz` before its module reads it, the CLI has a reader for it: the same mzML."""
    base = tools["tmp"] / "in_exchange_gz"
    synthetic(base)
    plain = base / "synthetic/exchange/run.mea"
    packed = base / "packed" / "run.mea.gz"
    packed.parent.mkdir()
    packed.write_bytes(gzip.compress(plain.read_bytes(), mtime=0))
    cli = da_cli(tools, "exchange_mea_gz", packed, "--set", "conv.dad=true")
    wasm = da_wasm(tools, "exchange", plain)
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
