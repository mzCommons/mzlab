"""The reader of TofDaq `.h5` runs (TOFWERK): the module of the site and the CLI write the same mzML of invented runs (docs/agenti/tofwerk.md)."""
import pytest

from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


@pytest.mark.parametrize("name, spectra", [("run", 5), ("segments", 12), ("blocks", 3), ("sum", 1), ("areas", 0)])
def test_a_tofdaq_run_equals_cli(tools, name, spectra):
    """Buffers, segments, added blocks, the sum alone and the areas alone: the same bytes from both faces."""
    base = tools["tmp"] / "in_tofwerk"
    synthetic(base)
    ds = base / f"synthetic/tofwerk/{name}.h5"
    cli = da_cli(tools, f"tofwerk_{name}", ds, code=0)
    wasm = da_wasm(tools, "aperti", ds)
    assert cli.count(b"<spectrum ") == spectra
    assert (b"[A]+" in cli) == (name != "sum")
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
