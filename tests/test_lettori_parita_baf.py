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


def test_what_the_lc_measured_equals_cli(tools):
    """The same run with a `chromatography-data.sqlite` that has one damaged trace and one damaged spectrum: the same traces and matrix, and the same warning."""
    base = tools["tmp"] / "in_bruker_lc"
    synthetic(base)
    ds = base / "synthetic/bruker_lc/lc.d"
    cli = da_cli(tools, "bruker_lc", ds, "--set", "conv.dad=true", code=3)
    wasm = da_wasm(tools, "brukerbaf", ds)
    for part in (b'id="UV 254 nm"', b'id="Pressure #4"', b'id="DAD TWC"', b"warn.raw.detectorLost", b"MS:1000804"):
        assert part in cli, part
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


def test_a_recalibration_cut_short_is_said_by_both_faces(tools):
    """The same run with half of its `Calibrator.ami`: every spectrum with the masses of the acquisition, exit 3, and conversion/1 of both names the cause."""
    base = tools["tmp"] / "in_bruker_baf_cut"
    synthetic(base)
    ds = base / "synthetic/bruker_baf_cut/cut.d"
    cli = da_cli(tools, "bruker_baf_cut", ds, code=3)
    wasm = da_wasm(tools, "brukerbaf", ds)
    assert cli.count(b"<spectrum ") == 8
    assert b"warn.bruker.recalibration" in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
