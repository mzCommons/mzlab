"""The reader of Bruker `analysis.baf`: the module of the site and the CLI write the same mzML of an invented run (docs/agenti/bruker-baf.md)."""
from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


def test_a_bruker_baf_equals_cli(tools):
    """An `analysis.baf` with a spectrum of each kind (every profile coding, lines, MS2, broad-band CID) and its `Calibrator.ami`: the same bytes from both faces."""
    base = tools["tmp"] / "in_bruker_baf"
    synthetic(base)
    ds = base / "synthetic/bruker_baf/invented.d"
    cli = da_cli(tools, "bruker_baf", ds)
    wasm = da_wasm(tools, "brukerbaf", ds)
    assert cli.count(b"<spectrum ") == 8
    assert b"Bruker BAF nativeID format" in cli and b"Calibrator.ami" in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
