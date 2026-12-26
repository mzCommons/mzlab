"""The reader of `.xms` (triple quadrupoles of Varian and Bruker): the module of the site and the CLI write the same mzML of three invented runs (docs/agenti/varian-xms.md)."""
import pytest

from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


@pytest.mark.parametrize("name, spectra, traces", [("mrm", 0, 5), ("full", 8, 3), ("kinds", 8, 2)])
def test_an_xms_equals_cli(tools, name, spectra, traces):
    base = tools["tmp"] / "in_xms"
    synthetic(base)
    ds = base / f"synthetic/xms/{name}.xms"
    cli = da_cli(tools, f"xms_{name}", ds)
    wasm = da_wasm(tools, "xms", ds)
    assert (cli.count(b"<spectrum "), cli.count(b"<chromatogram ")) == (spectra, traces)
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
