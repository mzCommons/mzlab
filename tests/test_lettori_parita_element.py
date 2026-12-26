"""The reader of the `.dat` files of the ELEMENT ICP-MS: the module of the site and the CLI write the same mzML of an invented run (docs/agenti/element-dat.md)."""
from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


def test_an_element_run_equals_cli(tools):
    base = tools["tmp"] / "in_element"
    synthetic(base)
    ds = base / "synthetic/element/run.dat"
    cli = da_cli(tools, "element", ds)
    wasm = da_wasm(tools, "element", ds)
    assert (cli.count(b"<spectrum "), cli.count(b"<chromatogram ")) == (0, 7)
    assert cli.count(b'value="counts per second"') == 3
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
