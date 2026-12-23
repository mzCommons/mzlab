"""The line and the band of the XIC chart of an open row (`PIPEQC.peakOf`) are at the time of the file with the largest peak, whatever the drift of the series.
The traces keep the times of their files; the row is in the common time (#7396). Invented values."""
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RUN = """
const window = globalThis.window = globalThis;
require("vm").runInThisContext(require("fs").readFileSync(process.argv[1], "utf8"));
console.log(JSON.stringify(JSON.parse(process.argv[2]).map(window.PIPEQC.peakOf)));
"""


def peaks(*rows):
    p = subprocess.run(["node", "-e", RUN, str(ROOT / "TP_Mine/js/36_feature_qc.js"), json.dumps(rows)], capture_output=True, text=True, timeout=60)
    assert p.returncode == 0, p.stderr[-800:]
    return json.loads(p.stdout)


def row(cells, lo=4.9, hi=5.2):
    return {"rt": 5.0, "rt_lo": lo, "rt_hi": hi, "cells": [{"area": a, "apex_rt": t} for a, t in cells]}


def test_the_band_follows_the_file_of_the_largest_peak():
    drifted, still, none, no_edges = peaks(
        row([(1e5, 5.0), (3e5, 5.5), (None, None)]), row([(1e5, 5.0)]), row([(None, None)]), row([(1e5, 5.25)], None, None))
    assert [round(drifted[k], 6) for k in ("apexRt", "lo", "hi")] == [5.5, 5.4, 5.7]
    assert still == {"apexRt": 5.0, "lo": 4.9, "hi": 5.2}
    assert none == still, "no peak in any file: the row as it is"
    assert no_edges == {"apexRt": 5.25, "lo": None, "hi": None}
