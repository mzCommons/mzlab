"""The reader of an FT-ICR run with its signal alone (docs/agenti/bruker-ftms.md): the module of the site and the CLI compute the same spectra from an invented folder and write the same mzML."""
from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


def test_a_signal_alone_equals_cli(tools):
    base = tools["tmp"] / "in_ftms"
    synthetic(base)
    ds = base / "synthetic/ftms/run.d"
    cli = da_cli(tools, "brukerftms", ds)
    wasm = da_wasm(tools, "brukerftms", ds)
    assert cli.count(b"<spectrum ") == 3
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
