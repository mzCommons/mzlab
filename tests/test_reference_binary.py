"""Synthetic default arrays exercise both the reader and the reference comparison."""
import base64
import json
import struct
import sys
import zlib
from pathlib import Path

import pytest

TOOLS = Path(__file__).resolve().parents[1] / "tools"
sys.path.insert(0, str(TOOLS))
import external_reference as ref  # noqa: E402

TOL = json.loads((TOOLS / "external_reference.json").read_text())["tolerances"]


def _record(tmp_path, tag, fmt="d", compressed=False, declared=2, tail=b"", last=20):
    def array(kind, values, extra=b""):
        raw = struct.pack("<2" + fmt, *values) + extra
        payload = base64.b64encode(zlib.compress(raw) if compressed else raw).decode()
        precision = "1000521" if fmt == "f" else "1000523"
        codec = "1000574" if compressed else "1000576"
        return (f'<binaryDataArray encodedLength="{len(payload)}"><cvParam accession="MS:{kind}"/>'
                f'<cvParam accession="MS:{precision}"/><cvParam accession="MS:{codec}"/>'
                f'<binary>{payload}</binary></binaryDataArray>')

    axis = "1000514" if tag == "spectrum" else "1000595"
    term = "1000511" if tag == "spectrum" else "1001473"
    path = tmp_path / "data.mzML"
    path.write_text(f'<mzML><{tag} id="x" defaultArrayLength="{declared}"><cvParam accession="MS:{term}" value="1"/>'
                    f'{array(axis, (1, 2))}{array("1000515", (10, last), tail)}</{tag}></mzML>')
    return ref.read_mzml(path)["spectra" if tag == "spectrum" else "chromatograms"]


@pytest.mark.parametrize("tag", ["spectrum", "chromatogram"])
@pytest.mark.parametrize("fmt,compressed", [("f", True), ("d", False)])
@pytest.mark.parametrize("declared,tail", [(2, b"x"), (3, b""), (3, b"x"), (0, b""), ("bad", b"")])
def test_invalid_lengths_on_either_side(tmp_path, tag, fmt, compressed, declared, tail):
    good = _record(tmp_path, tag, fmt, compressed)
    bad = _record(tmp_path, tag, fmt, compressed, declared, tail)
    for mine, other in ((good, good), (bad, good), (good, bad)):
        result = ref.Result()
        if tag == "spectrum":
            ref.compare_spectra(mine, other, TOL, result, arrays=True, nonzero=True)
            check, numerical = "array_length", "intensity"
        else:
            ref.compare_chromatograms(mine, other, TOL, result)
            check, numerical = "chrom_length", "chrom_intensity"
        if mine is good and other is good:
            assert not result.failed()
            assert result.n[numerical] == 1
        else:
            assert check in result.failed()
            assert numerical not in result.n


def test_numeric_change_is_still_a_measurement_difference(tmp_path):
    result = ref.Result()
    ref.compare_spectra(_record(tmp_path, "spectrum"), _record(tmp_path, "spectrum", last=21), TOL, result, True)
    assert result.failed() == {"intensity"}


def test_centroid_substitution_keeps_the_error(tmp_path):
    good = _record(tmp_path, "spectrum")
    good[0]["representation"] = "centroid"
    bad = _record(tmp_path, "spectrum", tail=b"x")
    for original, centroid in ((good, bad), (bad, good)):
        replaced = ref.with_centroid_arrays(good, original, centroid)
        result = ref.Result()
        ref.compare_spectra(good, replaced, TOL, result, True)
        assert "array_length" in result.failed()
        assert "points" not in result.n


def test_invalid_trace_does_not_hide_a_valid_one(tmp_path):
    good = _record(tmp_path, "chromatogram")
    bad = _record(tmp_path, "chromatogram", declared=3)
    result = ref.Result()
    ref.compare_chromatograms(good, bad + good, TOL, result)
    assert result.failed() == {"chrom_length"}
    assert result.n["chrom_intensity"] == 1
