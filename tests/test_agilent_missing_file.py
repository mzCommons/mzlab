"""An Agilent `.D` that lacks one of its two data files: the CLI and the readers module of the site lose the same scans, name the file and write the same mzML."""
import pytest

from test_lettori_parita import da_wasm, first_diff, run, sha, tools  # noqa: F401 (tools: the fixture)


@pytest.mark.parametrize("lost,cause,transitions", [("MSPeak.bin", "warn.agilent.noPeaks", 0), ("MSProfile.bin", "warn.agilent.noProfile", 2)])
def test_a_mixed_agilent_run_without_one_data_file_names_it_on_both_faces(tools, lost, cause, transitions):
    """MRM visits in `MSPeak.bin`, profile scans in `MSProfile.bin`: without one of them its half is left out and told, never read from the other file."""
    import agilent_sintetico
    ds = agilent_sintetico.write_lcms(tools["tmp"] / f"in_mixed_{lost}", "misto.D", "mixed", 20)
    (ds / "AcqData" / lost).unlink()
    out = tools["tmp"] / f"cli_mixed_{lost}"
    r = run([str(tools["cli"]), "file", "convert", str(ds), "--out", str(out), "--fresh", "--workers", "1"])
    assert r.returncode == 3, r.stderr[-1500:]
    assert "10 of 20 " in r.stderr and cause in r.stderr and f"AcqData/{lost} is missing" in r.stderr, r.stderr[-1500:]
    cli = next(out.glob("*.mzML")).read_bytes()
    assert cli.count(b"selected reaction monitoring chromatogram") >= transitions
    assert cli.count(b"<chromatogram ") == 2 + transitions
    wasm = da_wasm(tools, "agilent", ds)
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
