"""The reader of a timsTOF run: the module of the site and the CLI write the same mzML of an invented run (docs/agenti/bruker.md)."""
from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


def test_a_negative_run_recalibrated_after_the_acquisition_equals_cli(tools):
    """A mass calibration of model 2, negative voltages and energies, and the last state of `calibration.sqlite`: the same bytes from both faces."""
    base = tools["tmp"] / "in_bruker_recal"
    synthetic(base)
    ds = base / "synthetic/bruker_recal/minus.d"
    cli = da_cli(tools, "bruker_recal", ds)
    wasm = da_wasm(tools, "bruker", ds)
    assert b"calibration.sqlite" in cli and b'"MS:1002815"' in cli and b'name="collision energy" value="30"' in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
