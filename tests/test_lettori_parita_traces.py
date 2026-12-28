"""The readers of the runs with no mass spectra: the modules of the site and the CLI write the same mzML of invented files (docs/agenti/traces.md, bruker.md, shimadzu.md, agilent-detectors.md)."""
import pytest

from test_lettori_parita import da_cli, da_wasm, first_diff, run, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)

RUNS = [("traces", "trace.arw", 1), ("traces", "matrix.arw", 1), ("bruker", "traces.unt", 5), ("bruker", "spectra.u2", 1), ("bruker", "lc.d", 6),
        ("agilent", "FID1A.ch", 1), ("agilent", "dad1.uv", 1), ("agilent", "gc.D", 2), ("shimadzu", "fid.gcd", 1), ("shimadzu", "detectors.lcd", 4),
        ("agilent", "injection.dx", 5), ("traces", "clarity.prm", 4), ("thermo", "elite.dat", 2), ("thermo", "elite.dat.asc", 2), ("traces", "akta.res", 3), ("traces", "akta 7.Result", 3)]


@pytest.mark.parametrize("module, name, traces", RUNS)
def test_a_run_of_traces_equals_cli(tools, module, name, traces):
    base = tools["tmp"] / "in_traces"
    synthetic(base)
    ds = base / "synthetic/traces" / name
    cli = da_cli(tools, "traces_" + name.replace(".", "_"), ds, "--set", "conv.dad=true")      # the page always asks for the UV spectra
    wasm = da_wasm(tools, module, ds)
    light = cli.count(b"<spectrum ")      # every spectrum is one of light (named once more in the fileContent)
    assert (cli.count(b"MS:1000804"), cli.count(b"<chromatogram ")) == (light + (light > 0), traces)
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


@pytest.mark.parametrize("name, traces, light, masses", [("backup.cmbx", 4, 2, False), ("masses.cmbx", 5, 2, True)])
def test_the_first_injection_of_a_backup_equals_cli(tools, name, traces, light, masses):
    """A `.cmbx` holds two injections: the CLI writes an mzML of each, the module the one it is asked. `masses.cmbx` holds the Thermo `.raw` of the first."""
    base = tools["tmp"] / "in_traces"
    synthetic(base)
    ds, out = base / "synthetic/traces" / name, tools["tmp"] / ("cli_" + name)
    r = run([str(tools["cli"]), "file", "convert", str(ds), "--out", str(out), "--fresh", "--workers", "1", "--set", "conv.dad=true"])
    files = sorted(out.glob("*.mzML"))
    assert len(files) == 2, r.stderr[-1500:]
    first, wasm = next(b for f in files if b"UV_VIS_1" in (b := f.read_bytes()) and b"Pump_Pressure" in b), da_wasm(tools, "thermo", ds)
    spectra = first.count(b"<spectrum ")
    assert (first.count(b"<chromatogram "), first.count(b"MS:1000804") - 1) == (traces, light)
    assert (spectra > light) == masses
    assert sha(wasm) == sha(first), (len(wasm), len(first), first_diff(wasm, first))
