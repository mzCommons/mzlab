"""The reader of the first JEOL AccuTOF (docs/agenti/fastflight.md): the module of the site, given the files of an invented run, and the CLI, given the `.FFC` alone, write the same mzML."""
from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


def test_a_fastflight_run_equals_cli(tools):
    base = tools["tmp"] / "in_fastflight"
    synthetic(base)
    ds = base / "synthetic/fastflight/MsData.FFC"
    cli = da_cli(tools, "fastflight", ds)
    wasm = da_wasm(tools, "fastflight", ds)
    assert cli.count(b"<spectrum ") == 3
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
