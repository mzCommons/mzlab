"""The reader of an Agilent ion-mobility run: the module of the site and the CLI write the same mzML of an invented run (docs/agenti/agilent-ims.md)."""
from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


def test_an_agilent_run_with_ion_mobility_equals_cli(tools):
    """Four frames split into drift bins: the mzML of both faces holds the drift time of every point, byte for byte."""
    base = tools["tmp"] / "in_agilent_ims"
    synthetic(base)
    ds = base / "synthetic/agilent_ims/x.d"
    cli = da_cli(tools, "agilent_ims", ds)
    wasm = da_wasm(tools, "agilent", ds)
    assert cli.count(b'"MS:1003007"') == cli.count(b"<spectrum ") == 4
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
