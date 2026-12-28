"""Spectra saved as plain text (MGF, MS1, MS2, DTA, PKL, two columns): the module of the site and the CLI write the same mzML of the same invented files (docs/agenti/peak-text.md)."""
import pytest

from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


@pytest.mark.parametrize("name, spectra", [("list.mgf", 3), ("run.ms2", 2), ("run.ms1", 2), ("one.dta", 1), ("joined.txt", 2), ("list.pkl", 2), ("columns.xy", 1)])
def test_a_text_of_spectra_equals_cli(tools, name, spectra):
    base = tools["tmp"] / "in_peak_text"
    synthetic(base)
    ds = base / "synthetic/peak-text" / name
    cli = da_cli(tools, "peak_text_" + name.replace(".", "_"), ds)
    wasm = da_wasm(tools, "peak-text", ds)
    assert cli.count(b'name="ms level"') == spectra
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
