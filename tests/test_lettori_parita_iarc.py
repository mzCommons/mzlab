"""The reader of `.iarc` archives (isotope-ratio instruments of Elementar and Isoprime): the module of the site and the CLI write the same mzML of an invented sequence (docs/agenti/iarc.md)."""
from test_lettori_parita import da_wasm, first_diff, run, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


def test_the_first_sample_of_a_sequence_equals_cli(tools):
    """The CLI writes an mzML of each sample, the module the one it is asked: the first."""
    base = tools["tmp"] / "in_iarc"
    synthetic(base)
    ds, out = base / "synthetic/iarc/run.iarc", tools["tmp"] / "cli_iarc"
    r = run([str(tools["cli"]), "file", "convert", str(ds), "--out", str(out), "--fresh", "--workers", "1"])
    files = [f.read_bytes() for f in sorted(out.glob("*.mzML"))]
    assert sorted(f.count(b"<chromatogram ") for f in files) == [4, 8], r.stderr[-1500:]
    cli = next(f for f in files if f.count(b"<chromatogram ") == 8)
    wasm = da_wasm(tools, "aperti", ds)
    assert (cli.count(b"<spectrum "), cli.count(b'name="unit" value="nA"')) == (0, 8)
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
