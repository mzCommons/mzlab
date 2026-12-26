"""The reader of `.xms` (triple quadrupoles of Varian and Bruker) and `.sms` (ion traps of Varian): the module of the site and the CLI write the same mzML of invented runs (docs/agenti/varian-xms.md, varian-sms.md)."""
import pytest

from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


@pytest.mark.parametrize("name, spectra, traces", [("mrm.xms", 0, 5), ("full.xms", 8, 3), ("kinds.xms", 8, 2), ("trap.sms", 12, 2)])
def test_a_run_of_ms_workstation_equals_cli(tools, name, spectra, traces):
    base = tools["tmp"] / "in_xms"
    synthetic(base)
    ds = base / f"synthetic/xms/{name}"
    cli = da_cli(tools, f"xms_{ds.stem}", ds)
    wasm = da_wasm(tools, ds.suffix[1:], ds)
    assert (cli.count(b"<spectrum "), cli.count(b"<chromatogram ")) == (spectra, traces)
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
