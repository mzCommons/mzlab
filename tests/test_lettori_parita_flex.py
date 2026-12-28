"""The reader of a Bruker flex (MALDI) sample: the module of the site and the CLI write the same mzML of an invented sample (docs/agenti/bruker-flex.md)."""
from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


def test_a_bruker_flex_sample_equals_cli(tools):
    """MS spectra (one big endian, one with the high-precision correction) and a LIFT spectrum below one folder: the same bytes from both faces."""
    base = tools["tmp"] / "in_bruker_flex"
    synthetic(base)
    ds = base / "synthetic/bruker_flex/invented"
    cli = da_cli(tools, "bruker_flex", ds)
    wasm = da_wasm(tools, "brukerflex", ds)
    assert cli.count(b"<spectrum ") == 4
    assert b"Bruker FID nativeID format" in cli and b"MS:1002000" in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


def test_an_ft_icr_image_equals_cli(tools):
    """Three pixels of an FT-ICR in the same containers, beside an empty signal (docs/agenti/bruker-mcf.md)."""
    base = tools["tmp"] / "in_bruker_mcf"
    synthetic(base)
    ds = base / "synthetic/bruker_mcf/invented.d"
    cli = da_cli(tools, "bruker_mcf", ds)
    wasm = da_wasm(tools, "brukerflex", ds)
    assert cli.count(b"<spectrum ") == 3
    assert b"MS:1000079" in cli and b"solariX XR" in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


def test_a_bruker_flex_image_equals_cli(tools):
    """Three pixels in `.mcf` containers, one of them with the results alone: the same bytes from both faces."""
    base = tools["tmp"] / "in_bruker_flex_image"
    synthetic(base)
    ds = base / "synthetic/bruker_flex_image/invented.d"
    cli = da_cli(tools, "bruker_flex_image", ds)
    wasm = da_wasm(tools, "brukerflex", ds)
    assert cli.count(b"<spectrum ") == 3
    assert b"Bruker Container nativeID format" in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
