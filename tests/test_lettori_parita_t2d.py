"""The reader of `.t2d` (SCIEX TOF/TOF): the module of the site and the CLI write the same mzML of an invented spectrum, MS and MS/MS (docs/agenti/sciex-t2d.md)."""
import pytest

from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


@pytest.mark.parametrize("name", ["ms", "msms"])
def test_a_t2d_equals_cli(tools, name):
    base = tools["tmp"] / "in_t2d"
    synthetic(base)
    ds = base / f"synthetic/t2d/{name}.t2d"
    cli = da_cli(tools, f"t2d_{name}", ds)
    wasm = da_wasm(tools, "t2d", ds)
    assert cli.count(b"<spectrum ") == 1
    assert b"SCIEX TOF/TOF T2D nativeID format" in cli
    assert (b"<precursor>" in cli) == (name == "msms")
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
