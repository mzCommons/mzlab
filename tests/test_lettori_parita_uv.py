"""The UV spectra of a run with a diode array: the modules of the site and the CLI write the same bytes (SITE-UV-DOWNLOAD)."""
from test_lettori_parita import da_cli, da_wasm, first_diff, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


def test_waters_uv_function_is_not_mass_spectra_in_both_faces(tools):
    """An MSe folder with a diode array: the 12 mass scans with an MS level, the UV scans as optical spectra (SITE-UV-DOWNLOAD: the page always asks for them, the CLI
    with `conv.dad=true`), and the total UV trace among the chromatograms, byte for byte."""
    import waters_sintetico
    ds = waters_sintetico.write_uv(tools["tmp"] / "in_waters_uv")
    cli = da_cli(tools, "waters_uv", ds, "--set", "conv.dad=true")
    wasm = da_wasm(tools, "waters", ds)
    uv = cli.count(b"MS:1000804") - 1  # one is the content of the file
    assert uv and cli.count(b"<spectrum ") == 12 + uv
    assert b'id="DAD TWC"' in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


def test_shimadzu_diode_array_equals_the_cli(tools):
    """An `.lcd` with a diode array: its 5 UV spectra are in the file of both faces (SITE-UV-DOWNLOAD), byte for byte."""
    base = tools["tmp"] / "in_shimadzu_pda"
    synthetic(base)
    ds = base / "synthetic/shimadzu_pda"
    cli = da_cli(tools, "shimadzu_pda", ds, "--set", "conv.dad=true")
    wasm = da_wasm(tools, "shimadzu", ds)
    assert cli.count(b"MS:1000804") == 1 + 5  # one is the content of the file
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
