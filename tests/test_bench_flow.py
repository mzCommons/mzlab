"""Quality bench of the Flow presets (tools/bench/flow_*.py): the measures on hand-made tables with a known answer, and the synthetic series. Every number is invented."""
import json
import shutil
import sys
from pathlib import Path

import numpy as np
import pytest

from cargo_util import cli_bin

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT)); sys.path.insert(0, str(ROOT / "tools"))
from bench import flow_quality as Q  # noqa: E402
from bench import flow_series as G  # noqa: E402
from bench import flow_suite as U  # noqa: E402
from bench import run_flow as F  # noqa: E402

LEVELS = [0.0, 1.0, 0.5, 0.25, 0.125]
FILES = ["Blank_1", "L1", "L2", "L3", "L4"]


def _csv(path, rows, files=FILES):
    """rows: (mz, rt, [(area or None, state) per file])."""
    head = ["id", "mz", "rt"] + [f"datafile:{f}:{c}" for f in files for c in ("area", "height", "feature_state")]
    lines = [",".join(head)]
    for i, (mz, rt, cells) in enumerate(rows):
        lines.append(",".join([str(i + 1), str(mz), str(rt)] + [x for a, s in cells for x in ("" if a is None else str(a), "", s)]))
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return Q.read_table(path)


def _truth(kind, comp, **k):
    return {"kind": kind, "instrument": "orbitrap", "files": [{"name": f, "level": x} for f, x in zip(FILES, LEVELS)], "compounds": comp, **k}


def _cells(areas, state="DETECTED"):
    return [(a, state if a else "UNKNOWN") for a in areas]


def test_coverage_counts_detected_cells_only_and_uses_each_row_once(tmp_path):
    comp = [{"mz": 200.1, "rt": 3.0}, {"mz": 200.1005, "rt": 3.05}, {"mz": 300.1, "rt": 5.0}, {"mz": 400.1, "rt": 7.0}]
    t = _csv(tmp_path / "t.csv", [(200.1, 3.0, _cells([None, 8, 4, 2, 1])), (300.1, 5.0, _cells([None, 8, 4, 2, 1], "ESTIMATED")), (400.1, 7.5, _cells([None, 8, 4, 2, 1]))])
    m = Q.measure(_truth("dilution", comp), t)
    assert m["coverage"] == {"found": 1, "share": 0.25}          # one row serves one compound; filled cells and a row 0.5 min away do not count


def test_a_compound_seen_only_in_the_blank_is_not_covered(tmp_path):
    t = _csv(tmp_path / "t.csv", [(200.1, 3.0, _cells([9, None, None, None, None]))])
    assert Q.measure(_truth("dilution", [{"mz": 200.1, "rt": 3.0}]), t)["coverage"]["found"] == 0


def test_linearity_known_values():
    level = np.array(LEVELS)
    assert Q.linearity(np.array([np.nan, 800, 400, 200, 100.0]), level) == pytest.approx(0.0)
    assert Q.linearity(np.array([np.nan, 800, 800, 800, 800.0]), level) > 0.5                 # a flat signal does not follow the dilution
    assert Q.linearity(np.array([np.nan, 800, 400, 200, np.nan]), level) is None              # three levels are not enough
    assert Q.linearity(np.array([5000, 800, 400, 200, 100.0]), level) == pytest.approx(0.0)   # the blank is not a level


def test_pairs_need_both_ions_at_the_same_time(tmp_path):
    comp = [{"mz": m, "rt": 3.0 + i, "mz_heavy": m + 10 * Q.C13} for i, m in enumerate((200.1, 300.1, 400.1))]
    full = _cells([None, 8, 8, 8, 8])
    t = _csv(tmp_path / "t.csv", [(200.1, 3.0, full), (200.1 + 10 * Q.C13, 3.01, full), (300.1, 4.0, full), (300.1 + 10 * Q.C13, 4.19, full), (400.1, 5.0, full),
                                  (400.1 + 9 * Q.C13, 5.0, full)])
    assert Q.measure(_truth("yeast", comp), t)["pairs"] == {"found": 1, "share": round(1 / 3, 4)}     # 0.19 min apart: no pair; the ion one 13C short: no pair


def test_unexplained_rows_and_isotopes(tmp_path):
    t = _csv(tmp_path / "t.csv", [(m, r, _cells([None, 8, 4, 2, 1])) for m, r in ((200.1, 3.0), (200.1 + Q.C13, 3.0), (500.2, 6.0), (612.3, 6.0))])
    m = Q.measure(_truth("dilution", [{"mz": 200.1, "rt": 3.0}], matrix=[[500.2, 6.0, 1e6]]), t)
    assert m["rows"] == {"rows": 4, "unexplained": 1}


def test_an_empty_table_is_a_result_not_a_crash(tmp_path):
    m = Q.measure(_truth("dilution", [{"mz": 200.1, "rt": 3.0}]), _csv(tmp_path / "t.csv", []))
    assert m["coverage"]["share"] == 0.0 and m["linearity"]["linear"] == 0


@pytest.mark.parametrize("instrument", sorted(G.INSTRUMENTS))
def test_the_series_is_the_same_for_a_seed_and_names_its_instrument(tmp_path, instrument):
    a = G.generate(tmp_path / "a", "yeast", instrument, 5, reps=1)
    G.generate(tmp_path / "b", "yeast", instrument, 5, reps=1)
    names = sorted(p.name for p in (tmp_path / "a").iterdir())
    assert names == ["Blank_1.mzML", "Sample_mix_r1.mzML", "truth.json"]
    assert all((tmp_path / "a" / n).read_bytes() == (tmp_path / "b" / n).read_bytes() for n in names)
    assert G.INSTRUMENTS[instrument]["model"][1] in (tmp_path / "a" / "Blank_1.mzML").read_text(encoding="utf-8")[:4000]
    assert all(c["mz_heavy"] - c["mz"] == pytest.approx(c["carbons"] * Q.C13, abs=2e-6) for c in a["compounds"])
    assert json.loads((tmp_path / "a" / "truth.json").read_text())["seed"] == 5


def test_the_test_seeds_refuse_a_tuned_value(tmp_path):
    assert not set(U.SEEDS["dev"]) & set(U.SEEDS["test"])
    with pytest.raises(SystemExit):
        U.main([str(tmp_path), "--set", "test", "--param", "det.floor=1"])


def test_a_command_is_timed_where_wait4_is_missing_too(tmp_path, monkeypatch):
    """Windows has no `os.wait4`: the exit code, the seconds and the output stay, the processor time and the memory are None."""
    cmd = [sys.executable, "-c", "print('x'); raise SystemExit(3)"]
    monkeypatch.delattr(F.os, "wait4", raising=False)
    r = F._timed(cmd, tmp_path / "log")
    assert (r["code"], r["stdout"].strip(), r["cpu_s"], r["peak_mb"]) == (3, "x", None, None) and r["seconds"] >= 0


@pytest.mark.skipif(not hasattr(F.os, "wait4"), reason="no os.wait4 on Windows")
def test_the_processor_time_and_the_memory_are_measured(tmp_path):
    r = F._timed([sys.executable, "-c", "raise SystemExit(3)"], tmp_path / "log")
    assert r["code"] == 3 and r["cpu_s"] >= 0 and 1 < r["peak_mb"] < 1000


@pytest.mark.skipif(shutil.which("cargo") is None, reason="needs cargo to build mzlab-cli")
def test_the_runner_takes_the_plan_of_flow_auto_to_a_table(tmp_path):
    truth = G.generate(tmp_path / "mzml", "yeast", "orbitrap", 5, reps=1)
    doc = F.run(tmp_path / "mzml", tmp_path / "flow", cli_bin())
    assert [(g["group"], g["code"]) for g in doc["groups"]] == [("g1", 0)] and doc["set"] == []
    m = Q.measure(truth, Q.read_table(doc["groups"][0]["table"]))
    assert m["coverage"]["share"] > 0.7 and m["rows"]["unexplained"] <= m["rows"]["rows"] / 100      # a floor for the runner, not the bench
