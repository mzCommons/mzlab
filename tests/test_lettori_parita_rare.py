"""The readers of rare instruments: the module of the site and the CLI write the same mzML of invented files (docs/agenti/rare.md)."""
import pytest

from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


@pytest.mark.parametrize("name, spectra, traces", [("ions.epos", 1, 0), ("ions.pos", 1, 0), ("hits.rhit", 1, 0), ("tissue.bin", 2, 2), ("slide.mcd", 3, 2), ("grain.im", 3, 0), ("old.im", 3, 0), ("gas.sac", 2, 2), ("flow.datx", 4, 2), ("metals.icp", 0, 5), ("replicates.icp", 3, 2), ("prawn.xml", 0, 4), ("surface.raw", 3, 2), ("line", 3, 2)])
def test_a_rare_file_equals_cli(tools, name, spectra, traces):
    base = tools["tmp"] / "in_rare"
    synthetic(base)
    ds = base / f"synthetic/rare/{name}"
    cli = da_cli(tools, f"rare_{name.replace('.', '_')}", ds)
    wasm = da_wasm(tools, "rare", ds)
    assert cli.count(b"<spectrum ") == spectra
    assert cli.count(b"<chromatogram ") == traces
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
