"""The reader of the Axima spectra (docs/agenti/axima-run.md): the module of the site, given the three files of an invented spectrum, and the CLI, given the `.run` alone, write the same mzML."""
from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


def test_an_axima_equals_cli(tools):
    base = tools["tmp"] / "in_axima"
    synthetic(base)
    ds = base / "synthetic/axima/Spot0001.run"
    cli = da_cli(tools, "axima", ds)
    wasm = da_wasm(tools, "axima", ds)
    assert cli.count(b"<spectrum ") == 1
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
