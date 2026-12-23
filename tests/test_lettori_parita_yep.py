"""The reader of Bruker `analysis.yep` (ion traps): the module of the site and the CLI write the same mzML of an invented run (docs/agenti/bruker-yep.md)."""
from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


def test_a_bruker_yep_equals_cli(tools):
    """MS, MS2 in both polarities, MS3 and a spectrum of lines alone: the same bytes from both faces."""
    base = tools["tmp"] / "in_bruker_yep"
    synthetic(base)
    ds = base / "synthetic/bruker_yep/invented.d"
    cli = da_cli(tools, "bruker_yep", ds)
    wasm = da_wasm(tools, "brukeryep", ds)
    assert cli.count(b"<spectrum ") == 5
    assert b"Bruker/Agilent YEP nativeID format" in cli and b"Bruker Daltonics HCT Series" in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
