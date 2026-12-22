"""The automatic peak table of a scheduled MRM .wiff is the one of the mzML that holds only the detection windows, as MSConvert writes it: same peaks, areas
and S/N. A zero for each cycle out of the window, where nothing was acquired, gives false peaks, a higher S/N and other areas. Invented values
(tools/wiff_riferimento.py writes the .wiff). Skipped without cargo."""
import base64
import json
import math
import random
import shutil
import struct
import sys
from pathlib import Path

import pytest
from cargo_util import build, cli_bin, run

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import wiff_riferimento as wiff  # noqa: E402

pytestmark = pytest.mark.skipif(not shutil.which("cargo"), reason="cargo missing")
CYCLE_S, CYCLES, WINDOW_S = 1.5, 800, 120
# Q1, Q3, target RT (min), name, apex RT (min), height
TRANSITIONS = [(301.0, 101.0, 4.1234, "s0", 4.15, 9000.0), (302.0, 102.0, 9.8765, "s1", 9.8, 2500.0), (303.0, 103.0, 15.4321, "s2", 15.5, 700.0)]


def nearest(times, rt):
    return min(range(len(times)), key=lambda c: abs(times[c] - rt))


def cps(rng, t, apex, height):
    """Counts of a cycle in the window: a peak on a noisy baseline with some zeros."""
    noise = rng.choice((0.0, 0.0, 20.0, 40.0, 60.0))
    return float(round(height * math.exp(-0.5 * ((t - apex) / 0.05) ** 2) + noise))


def sparse(row):
    """A sparse block: `-(N + 0.01)`, then the counts and `-(k + 0.01)` for k transitions without counts."""
    out, skip = [-(len(row) + 0.01)], 0
    for v in [*row, None]:
        if v:
            out += ([-(skip + 0.01)] if skip else []) + [v]
            skip = 0
        else:
            skip += 1
    return out + ([-(skip - 1 + 0.01)] if skip > 1 else [])


def reference_mzml(traces):
    def array(v, term, unit):
        b = base64.b64encode(struct.pack(f"<{len(v)}d", *v)).decode()
        return (f'<binaryDataArray encodedLength="{len(b)}"><cvParam cvRef="MS" accession="MS:1000523" name="64-bit float"/>'
                f'<cvParam cvRef="MS" accession="MS:1000576" name="no compression"/>{term}{unit}<binary>{b}</binary></binaryDataArray>')
    out = []
    for k, ((q1, q3, *_), (time, y)) in enumerate(zip(TRANSITIONS, traces)):
        ion = '<{0}><isolationWindow><cvParam cvRef="MS" accession="MS:1000827" name="isolation window target m/z" value="{1}"/></isolationWindow>{2}</{0}>'
        act = '<activation><cvParam cvRef="MS" accession="MS:1000133" name="collision-induced dissociation"/></activation>'
        t = array(time, '<cvParam cvRef="MS" accession="MS:1000595" name="time array" ', 'unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/>')
        i = array(y, '<cvParam cvRef="MS" accession="MS:1000515" name="intensity array" ', 'unitCvRef="MS" unitAccession="MS:1000131" unitName="number of detector counts"/>')
        out.append(f'<chromatogram index="{k}" id="SRM SIC Q1={q1} Q3={q3} sample=1 period=1 experiment=1 transition={k}" defaultArrayLength="{len(time)}">'
                   '<cvParam cvRef="MS" accession="MS:1001473" name="selected reaction monitoring chromatogram"/><cvParam cvRef="MS" accession="MS:1000130" name="positive scan"/>'
                   f'{ion.format("precursor", q1, act)}{ion.format("product", q3, "")}<binaryDataArrayList count="2">{t}{i}</binaryDataArrayList></chromatogram>')
    return ('<?xml version="1.0" encoding="utf-8"?><mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><run id="r">'
            f'<chromatogramList count="{len(out)}">{"".join(out)}</chromatogramList></run></mzML>')


def table(path):
    out = json.loads(run(str(cli_bin()), "peak", "table", str(path), "--auto", "--with-table", "--columns", "sn", "--json").stdout)
    return [{k: v for k, v in row.items() if k not in ("sample", "file")} for row in out["table"]["rows"]]


def test_the_automatic_areas_are_the_ones_of_the_detection_window(tmp_path):
    build("-p", "mzlab-cli")
    rng = random.Random(7)
    times = [struct.unpack("<f", struct.pack("<f", c * CYCLE_S / 60))[0] for c in range(CYCLES)]
    # acquired from the cycle nearest to the start of the window to the one nearest to its end
    half = WINDOW_S / 120
    spans = [range(nearest(times, tr[2] - half), nearest(times, tr[2] + half) + 1) for tr in TRANSITIONS]
    rows = [[cps(rng, t, *tr[4:]) if c in span else None for tr, span in zip(TRANSITIONS, spans)] for c, t in enumerate(times)]
    method = {"Experiment0/ExperimentHeader": wiff.header(4, 0.0),
              "Experiment0/MassRangeEx/MassRangeEx": wiff.mrm_method([(q1, q3, rt, name, 40.0, 10.0, 25.0, 5.0) for q1, q3, rt, name, *_ in TRANSITIONS]),
              "Experiment0/sMRM": bytes(36) + struct.pack("<II", 1, WINDOW_S) + bytes(8),
              "Experiment0/IonSourceParamsTable/Parameter0/ParameterData": wiff.ion_spray(5500.0)}
    w = wiff.Writer()
    w.sample(1, [("mrm", sparse(r), t * 60000, sum(v or 0 for v in r)) for t, r in zip(times, rows)], method)
    w.save(tmp_path, "sched")
    ref = tmp_path / "ref.mzML"
    ref.write_text(reference_mzml([[list(x) for x in zip(*[(t, r[k]) for t, r in zip(times, rows) if r[k] is not None])] for k in range(len(TRANSITIONS))]))
    run(str(cli_bin()), "file", "convert", str(tmp_path / "sched.wiff"), "--out", str(tmp_path / "out"))
    want, got = table(ref), table(tmp_path / "out" / "sched.mzML")
    assert {r["channel"] for r in want} == {"301>101", "302>102", "303>103"}, want
    assert got == want
