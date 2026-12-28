"""The reader of the IONTOF files (SIMS): the module of the site and the CLI write the same mzML of invented files (docs/agenti/iontof.md)."""
import pytest

from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


@pytest.mark.parametrize("name, spectra", [("raw.itm", 3), ("scans.ita", 3), ("total.ita", 1), ("set.itmx", 3), ("view.itax", 1), ("orbitrap.itm", 2), ("orbitrap.itmx", 2)])
def test_an_iontof_file_equals_cli(tools, name, spectra):
    """Raw run, analysis, data set and data view, by time of flight and by Orbitrap: the same bytes from both faces."""
    base = tools["tmp"] / "in_iontof"
    synthetic(base)
    ds = base / f"synthetic/iontof/{name}"
    cli = da_cli(tools, f"iontof_{name.replace('.', '_')}", ds)
    wasm = da_wasm(tools, "iontof", ds)
    assert cli.count(b"<spectrum ") == spectra
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
