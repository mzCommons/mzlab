"""The reader of labelled text (`.jpf` of JEOL and JCAMP-DX): the module of the site and the CLI write the same mzML of invented files (docs/agenti/jcamp.md)."""
import pytest

from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


@pytest.mark.parametrize("name, spectra", [("profile.jpf", 1), ("profile.jsp", 1), ("library.jdx", 5), ("series.jdx", 4)])
def test_a_labelled_text_equals_cli(tools, name, spectra):
    base = tools["tmp"] / "in_jcamp"
    synthetic(base)
    ds = base / "synthetic/jcamp" / name
    cli = da_cli(tools, "jcamp_" + name.split(".")[0], ds)
    wasm = da_wasm(tools, "jcamp", ds)
    assert cli.count(b"<spectrum ") == spectra
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
