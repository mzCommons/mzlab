"""The reader of `.mbi` (MOBILion ion mobility): the module of the site and the CLI write the same mzML of two invented runs (docs/agenti/mobilion-mbi.md)."""
import json

import pytest

from test_lettori_parita import da_cli, da_wasm, first_diff, run, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


@pytest.mark.parametrize("name, spectra", [("run", 3), ("plain", 2)])
def test_an_mbi_equals_cli(tools, name, spectra):
    """Packed and plain numbers, frames with and without collision energy, a frame without calibration: the same bytes from both faces, with the drift time of every point."""
    base = tools["tmp"] / "in_mbi"
    synthetic(base)
    ds = base / f"synthetic/mbi/{name}.mbi"
    partial = 3 if name == "plain" else 0  # its frame without calibration is not read
    cli = da_cli(tools, f"mbi_{name}", ds, code=partial)
    wasm = da_wasm(tools, "aperti", ds)
    assert cli.count(b"<spectrum ") == spectra
    assert b"Mobilion MBI nativeID format" in cli and (b"MS:1003007" in cli) == (name == "run")
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
    units = []
    for file in (ds, next((tools["tmp"] / f"cli_mbi_{name}").glob("*.mzML"))):
        r = run([str(tools["cli"]), "file", "items", str(file), "--no-points"])
        assert r.returncode == partial, r.stderr[-1500:]  # the mzML of a run read in part says it again (`mzLab conversion/1`)
        units.append([i["info"].get("ims") for i in json.loads(r.stdout)["items"]])
    # the list says the mobility of the points for the file as for its mzML
    assert units[0] == units[1] and units[0][0] == ({"unit": "ms"} if name == "run" else None)
