"""The reader of the LECO `.peg` and `.smp` (Pegasus GC time-of-flight): the module of the site and the CLI write the same mzML of three invented runs (docs/agenti/leco.md)."""
import pytest

from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


@pytest.mark.parametrize("name, spectra", [("run.peg", 40), ("inside.smp", 600), ("profiles.smp", 230)])
def test_a_leco_run_equals_cli(tools, name, spectra):
    base = tools["tmp"] / "in_leco"
    synthetic(base)
    ds = base / f"synthetic/leco/{name}"
    cli = da_cli(tools, "leco_" + name.replace(".", "_"), ds)
    wasm = da_wasm(tools, "leco", ds)
    assert (cli.count(b"<spectrum "), cli.count(b"<chromatogram ")) == (spectra, 2)
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
