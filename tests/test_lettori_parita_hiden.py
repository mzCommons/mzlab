"""The reader of Hiden MASsoft (docs/agenti/small-formats.md): the module of the site, given the four files of an invented run, and the CLI, given the `.dat` alone, write the same mzML."""
from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


def same(tools, ds, code=0):
    cli = da_cli(tools, f"hiden{code}", ds, code=code)
    wasm = da_wasm(tools, "hiden", ds)
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
    return cli


def test_a_massoft_run_equals_cli_whole_and_cut(tools):
    base = tools["tmp"] / "in_hiden"
    synthetic(base)
    ds = base / "synthetic/hiden/gas.dat"
    whole = same(tools, ds)
    assert whole.count(b"<spectrum ") == 3 and whole.count(b"<chromatogram ") >= 2
    assert b"Q1=20" in whole and b"Q1=21" in whole
    # the copy stops inside the last sweep
    ds.write_bytes(ds.read_bytes()[:-12])
    assert same(tools, ds, code=3).count(b"<spectrum ") == 3
