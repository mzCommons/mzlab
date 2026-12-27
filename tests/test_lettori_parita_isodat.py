"""The reader of Isodat files (isotope-ratio instruments of Thermo): the module of the site and the CLI write the same mzML of an invented file of each kind (docs/agenti/isodat.md)."""
import pytest

from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


@pytest.mark.parametrize("name, traces", [("run.dxf", 6), ("run.cf", 6), ("run.did", 6), ("run.caf", 6), ("time.scn", 3), ("volts.scn", 3)])
def test_an_isodat_file_equals_cli(tools, name, traces):
    base = tools["tmp"] / "in_isodat"
    synthetic(base)
    ds = base / f"synthetic/isodat/{name}"
    cli = da_cli(tools, f"isodat_{name}", ds)
    wasm = da_wasm(tools, "isodat", ds)
    assert (cli.count(b"<spectrum "), cli.count(b"<chromatogram ")) == (0, traces)
    assert cli.count(b'name="unit" value="mV"') == traces
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
