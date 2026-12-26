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


def _compare(tag, mine, other):
    result = ref.Result()
    if tag == "spectrum":
        ref.compare_spectra(mine, other, TOL, result, arrays=True)
    else:
        ref.compare_chromatograms(mine, other, TOL, result)
    return result


@pytest.mark.parametrize("tag", ["spectrum", "chromatogram"])
@pytest.mark.parametrize("old,new", [
    ("1000523", "1000522"), ("1000576", "1002312"), ("1000576", "1000574"),
    ('<cvParam accession="MS:1000523"/>', ""), ('<cvParam accession="MS:1000576"/>', ""),
    ("<binary>", '<cvParam accession="MS:1000521"/><binary>'),
    ("<binary>", '<cvParam accession="MS:1000574"/><binary>'),
    ("<binary>", "<binary>!"), ('encodedLength="24"', 'encodedLength="25"'),
])
def test_malformed_encoding_fails_on_either_side(tmp_path, tag, old, new):
    good = _record(tmp_path, tag)
    path = tmp_path / "data.mzML"
    path.write_text(path.read_text().replace(old, new, 1))
    bad = ref.read_mzml(path)["spectra" if tag == "spectrum" else "chromatograms"]
    for pair in ((good, bad), (bad, good)):
        assert "encoding" in _compare(tag, *pair).failed()


@pytest.mark.parametrize("tag", ["spectrum", "chromatogram"])
@pytest.mark.parametrize("unit,factor", [("0000031", 1), ("0000010", 60), ("0000028", 60000), ("0000008", 1)])
def test_only_compatible_time_units_compare(tmp_path, tag, unit, factor):
    good = _record(tmp_path, tag)
    path = tmp_path / "data.mzML"
    text = path.read_text().replace("<binary>", "<binary>\n  ")
    if tag == "spectrum":
        good[0]["rt"] = 1.0
        scan = f'<scan><cvParam accession="MS:1000016" value="{factor}" unitAccession="UO:{unit}"/></scan>'
        text = text.replace("</spectrum>", scan + "</spectrum>")
    else:
        text = text.replace('1000595"', f'1000595" unitAccession="UO:{unit}"')
        payload = base64.b64encode(struct.pack("<2d", factor, 2 * factor)).decode()
        text = text.replace(base64.b64encode(struct.pack("<2d", 1, 2)).decode(), payload)
    path.write_text(text)
    other = ref.read_mzml(path)["spectra" if tag == "spectrum" else "chromatograms"]
    for pair in ((good, other), (other, good)):
        assert bool(_compare(tag, *pair).failed()) == (unit == "0000008")


@pytest.mark.parametrize("invalid", ["NaN", "inf", "invalid"])
def test_invalid_reference_time_is_not_a_missing_time(tmp_path, invalid):
    good = _record(tmp_path, "spectrum")
    path = tmp_path / "data.mzML"
    scan = f'<scan><cvParam accession="MS:1000016" value="{invalid}"/></scan>'
    path.write_text(path.read_text().replace("</spectrum>", scan + "</spectrum>"))
    bad = ref.read_mzml(path)["spectra"]
    assert "rt" in _compare("spectrum", good, bad).failed()


@pytest.mark.parametrize("corruption", ["base64", "zlib_tail", "zlib_short"])
def test_bad_payload_even_with_matching_encoded_length(tmp_path, corruption):
    good = _record(tmp_path, "spectrum", compressed=True)
    path = tmp_path / "data.mzML"
    text = path.read_text()
    old = text.split("<binary>")[1].split("</binary>")[0]
    raw = base64.b64decode(old)
    if corruption == "base64":
        new = "!" + old[1:]
    else:
        new = base64.b64encode(raw + b"x" if corruption == "zlib_tail" else raw[:-1]).decode()
    text = text.replace(f'encodedLength="{len(old)}"', f'encodedLength="{len(new)}"', 1)
    path.write_text(text.replace(old, new, 1))
    bad = ref.read_mzml(path)["spectra"]
    assert _compare("spectrum", good, bad).failed() == {"encoding"}
