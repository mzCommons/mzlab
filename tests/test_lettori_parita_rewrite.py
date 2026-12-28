"""The site's open-format reader keeps point mobility when it rewrites a compressed mzML."""
import gzip
import json
import subprocess

import pytest

from test_lettori_parita import ROOT, da_cli, da_wasm, tools  # noqa: F401


@pytest.mark.parametrize("numpress,wrapped", [(False, True), (True, False), (True, True)])
def test_mobility_survives_mzml_rewrite(tools, numpress, wrapped):
    """Compare the same part of the ramp before and after the site's to_mzml call."""
    folder = ROOT / "tests_e2e/fixtures/bruker_pasef/x.d"
    options = ["--numpress"] if numpress else []
    original = da_cli(tools, f"ramp_{numpress}_{wrapped}", folder, *options)
    assert (b'"MS:1002312"' in original) == numpress
    source = tools["tmp"] / ("ramp.mzML.gz" if wrapped else "ramp.mzML")
    source.write_bytes(gzip.compress(original) if wrapped else original)
    rewritten = da_wasm(tools, "aperti", source)
    assert rewritten.count(b'"MS:1003008"') == original.count(b"<spectrum ") > 0
    output = tools["tmp"] / "rewritten.mzML"
    output.write_bytes(rewritten)

    def band(path, level):
        return subprocess.check_output([tools["cli"], "trace", "mobility", path,
                                        "--ms-level", level, "--band", "1.5,1.59"])

    for level in ("1", "2"):
        before = band(source, level)
        assert json.loads(before)["mz"]
        assert band(output, level) == before
        if not numpress:
            assert band(folder, level) == before
