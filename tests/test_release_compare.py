"""tools/release_compare.py: what counts as lost, changed, corrected or new between two versions, on spectra written here, and the whole run with two programs that
only copy a prepared mzML."""
import base64
import json
import os
import subprocess
import sys
from pathlib import Path

import numpy as np
import pytest

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import release_compare as rc  # noqa: E402


def spectrum(n=1, mz=(100.0, 200.0, 300.0), y=(1.0, 5.0, 2.0), time="0.5", level="1", precursor="", polarity="MS:1000130", name=None, unit="UO:0000031"):
    def term(acc, value="", unit=""):
        return f'<cvParam cvRef="MS" accession="{acc}" name="" value="{value}"' + (f' unitCvRef="UO" unitAccession="{unit}"' if unit else "") + "/>"

    def array(acc, values):
        data = base64.b64encode(np.asarray(values, "<f8").tobytes()).decode()
        return f'<binaryDataArray encodedLength="{len(data)}">{term("MS:1000523")}{term("MS:1000576")}{term(acc)}<binary>{data}</binary></binaryDataArray>'
    return (f'<spectrum index="0" id="{name or f"scan={n}"}" defaultArrayLength="{len(mz)}">{term("MS:1000511", level)}{term(polarity)}{term("MS:1000016", time, unit) if time else ""}'
            f'{term("MS:1000744", precursor) if precursor else ""}<binaryDataArrayList count="2">{array("MS:1000514", mz)}{array("MS:1000515", y)}</binaryDataArrayList></spectrum>')


def read(*items):
    return rc.parse("".join(items).encode())


def test_equal_spectra_and_dropped_zeros_are_no_difference():
    old = read(spectrum(mz=(99.0, 100.0, 200.0, 300.0), y=(0.0, 1.0, 5.0, 2.0)))
    assert rc.compare(old, read(spectrum())) == ({}, 0, 0)


@pytest.mark.parametrize("change, why", [
    ({"mz": (100.0, 200.0), "y": (1.0, 5.0)}, "fewer points"),
    ({"mz": (100.0, 200.001, 300.0)}, "m/z"),
    ({"mz": (110.0, 210.0, 310.0, 320.0), "y": (1.0, 5.0, 2.0, 0.1)}, "m/z"),
    ({"y": (1.0, 5.1, 2.0)}, "intensity"),
    ({"time": "30"}, "time"),
    ({"level": "2"}, "level"),
    ({"polarity": "MS:1000129"}, "polarity"),
])
def test_every_change_of_the_numbers_is_seen(change, why):
    bad, fixed, _ = rc.compare(read(spectrum()), read(spectrum(**change)))
    assert list(bad) == [why] and not fixed
    # the same change is a correction when MSConvert has it too, but not when it is something else
    assert rc.compare(read(spectrum()), read(spectrum(**change)), lambda: read(spectrum(**change)))[:2] == ({}, 1)
    assert list(rc.compare(read(spectrum()), read(spectrum(**change)), lambda: read(spectrum()))[0]) == [why]


def test_the_unit_of_a_time_does_not_make_a_correction_a_change():
    old, new = read(spectrum()), read(spectrum(y=(1.0, 6.0, 2.0)))
    assert rc.compare(old, new, lambda: read(spectrum(y=(1.0, 6.0, 2.0), time="30", unit="UO:0000010")))[:2] == ({}, 1)
    assert list(rc.compare(old, new, lambda: read(spectrum(y=(1.0, 6.0, 2.0), time="36", unit="UO:0000010")))[0]) == ["intensity"]
    # between the two versions the unit is read too, and a time that differs still stops
    assert rc.compare(old, read(spectrum(time="30", unit="UO:0000010"))) == ({}, 0, 0)
    assert list(rc.compare(old, read(spectrum(time="0.5", unit="UO:0000010")))[0]) == ["time"]


def test_a_trace_in_seconds_is_the_trace_in_minutes():
    def trace(times, unit):
        arrays = ""
        for acc, values, u in (("MS:1000595", times, unit), ("MS:1000515", (1.0, 5.0), "MS:1000131")):
            data = base64.b64encode(np.asarray(values, "<f8").tobytes()).decode()
            arrays += f'<binaryDataArray encodedLength="{len(data)}"><cvParam accession="MS:1000523"/><cvParam accession="{acc}" unitAccession="{u}"/><binary>{data}</binary></binaryDataArray>'
        return rc.parse(f'<chromatogram index="0" id="TIC"><binaryDataArrayList count="2">{arrays}</binaryDataArrayList></chromatogram>'.encode())
    assert rc.compare(trace((0.5, 1.0), "UO:0000031"), trace((30.0, 60.0), "UO:0000010")) == ({}, 0, 0)
    assert list(rc.compare(trace((0.5, 1.0), "UO:0000031"), trace((0.5, 1.0), "UO:0000010"))[0]) == ["time"]


def test_no_time_in_msconvert_is_our_zero_and_nothing_else():
    old = read(spectrum(time="0", y=(1.0, 6.0, 2.0)))
    new = read(spectrum(time="0"))
    assert rc.compare(old, new, lambda: read(spectrum(time="")))[:2] == ({}, 1)
    assert list(rc.compare(old, read(spectrum(time="0.5")), lambda: read(spectrum(time="")))[0]) == ["intensity"]
    # a time the last version had and the new one lost is still a loss
    assert list(rc.compare(read(spectrum()), read(spectrum(time="")))[0]) == ["time"]


def test_a_moved_precursor_and_a_lost_scan():
    old = read(spectrum(1), spectrum(2, level="2", precursor="150.5"))
    assert list(rc.compare(old, read(spectrum(1), spectrum(2, level="2", precursor="151.5")))[0]) == ["precursor"]
    bad, _, _ = rc.compare(old, read(spectrum(1)), lambda: read(spectrum(1)))
    assert bad == {"lost": [1, "scan=2"]}      # never a correction


def test_a_new_id_is_the_same_scan_and_a_new_scan_is_only_told():
    new = read(spectrum(name="function=1 scan=1"), spectrum(7, mz=(5.0,), y=(1.0,)))
    assert rc.compare(read(spectrum()), new) == ({}, 0, 1)
    assert list(read(spectrum(name="trace &#xB5;"))) == ["trace µ"]


def test_an_expected_change_counts_for_one_version_only():
    def rows():
        return [{"file": "A/a.raw", "bad": {"time": [1, "scan=1"]}, "fixed": 0, "more": 0, "items": 1, "opens": [True, True]}]
    listed = {"A/a.raw": {"from": "9.8.6", "why": "seconds, not minutes"}}
    assert rc.judge(rows(), listed, "9.8.6") == [] and len(rc.judge(rows(), listed, "9.8.7")) == 1 and len(rc.judge(rows(), {}, "9.8.6")) == 1
    assert isinstance(json.loads(rc.EXPECTED.read_text(encoding="utf-8")), dict)


@pytest.mark.skipif(os.name == "nt", reason="the job runs on Linux, and the two programs here are shell scripts")
def test_the_whole_run_stops_on_a_file_that_no_longer_opens(tmp_path, monkeypatch, capsys):
    data = tmp_path / "files" / rc.READERS / "Maker" / "Reader_Maker_Test.data"
    data.mkdir(parents=True)
    subprocess.run(["git", "init", "-q", str(tmp_path / "files")], check=True)
    for name in ("a.raw", "b.raw"):
        (data / name).write_text(spectrum())

    def program(name, version, refuses="none"):
        p = tmp_path / name
        p.write_text(f"""#!/bin/sh
if [ "$1" = --version ]; then echo '{{"version": "{version}+abc"}}'; exit 0; fi
case "$3" in *{refuses}) exit 6;; esac
mkdir -p "$5" && cp "$3" "$5/run.mzML"
""")
        p.chmod(0o755)
        return str(p)
    monkeypatch.setattr(rc, "MIN_RUNS", 2)
    old, same, worse = program("old", "9.8.6"), program("same", "9.8.7"), program("worse", "9.8.7", "b.raw")
    assert rc.main(["run", "--old", old, "--new", same, "--files", str(tmp_path / "files")]) == 0
    assert "9.8.7 against 9.8.6" in capsys.readouterr().out
    report = tmp_path / "r.md"
    assert rc.main(["run", "--old", old, "--new", worse, "--files", str(tmp_path / "files"), "--report", str(report)]) == 1
    text = report.read_text()
    assert "Maker/b.raw" in text and "STOP" in text and "a.raw" not in text
    monkeypatch.setattr(rc, "MIN_RUNS", 3)
    assert rc.main(["run", "--old", old, "--new", same, "--files", str(tmp_path / "files")]) == 4
