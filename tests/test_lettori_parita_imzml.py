"""The reader of imzML (docs/agenti/imzml.md): the module of the site, given the two files of an invented image, and the CLI, given the `.imzML` alone, write the same mzML."""
import pytest

from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


@pytest.mark.parametrize("name", ["continuous", "processed"])
def test_an_imzml_equals_cli(tools, name):
    base = tools["tmp"] / "in_imzml"
    synthetic(base)
    ds = base / f"synthetic/imzml/{name}.imzML"
    cli = da_cli(tools, f"imzml_{name}", ds)
    wasm = da_wasm(tools, "aperti", ds)
    assert cli.count(b"<spectrum ") == 6
    assert b"IMS:1000102" not in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
