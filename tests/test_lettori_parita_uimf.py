"""The reader of `.uimf` (PNNL ion mobility): the module of the site and the CLI write the same mzML of an invented run in both layouts (docs/agenti/uimf.md)."""
import json

import pytest

from test_lettori_parita import da_cli, da_wasm, first_diff, run, sha, synthetic, tools  # noqa: F401  (`tools` is the module fixture)


@pytest.mark.parametrize("layout", ["rows", "columns"])
def test_a_uimf_equals_cli(tools, layout):
    """MS, MS/MS and calibration frames, a scan longer than its page: the same bytes from both faces, with the drift time of every point."""
    base = tools["tmp"] / "in_uimf"
    synthetic(base)
    ds = base / f"synthetic/uimf/{layout}.uimf"
    cli = da_cli(tools, f"uimf_{layout}", ds)
    wasm = da_wasm(tools, "uimf", ds)
    assert cli.count(b"<spectrum ") == 4
    assert b"UIMF nativeID format" in cli and b"MS:1003007" in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
    units = []
    for file in (ds, next((tools["tmp"] / f"cli_uimf_{layout}").glob("*.mzML"))):
        r = run([str(tools["cli"]), "file", "items", str(file), "--no-points"])
        assert r.returncode == 0, r.stderr[-1500:]
        units.append([i["info"].get("ims") for i in json.loads(r.stdout)["items"]])
    # the list says the mobility of the points for the file as for its mzML
    assert units[0] == units[1] and units[0][0] == {"unit": "ms"}
