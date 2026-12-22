"""The three measures of the Flow presets against a series with a known answer, as pure functions of the CSV of `run_flow.py` and of a `flow-truth/1` document.

    python3 tools/bench/flow_quality.py TABLE.csv TRUTH.json [--ppm 10] [--rt 0.2]

- **coverage**: compounds with a row within the tolerances (10 ppm Orbitrap, 25 ppm Q-TOF, 0.2 min), one row per compound; only DETECTED cells count, a filled cell is
  not a detection. Also by height over the noise floor, the honest reading of a miss.
- **linearity**: of the compounds covered, those whose mean relative residual from area = k x level is below 20 %. k is the geometric mean of area / level, so the low
  levels weigh as much as the high ones. At least 4 levels with an area are needed; a compound with fewer is not linear and is counted apart.
- **pairs**: 12C/13C pairs with both rows found, at the same RT, in at least two thirds of the injections (the credentialed features of a yeast mix).
- **unexplained**: rows that no true ion, matrix ion or carbon isotope of them explains. Only where the truth lists the matrix (synthetic series)."""
from __future__ import annotations

import argparse
import csv
import json
import sys
from pathlib import Path

import numpy as np

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
    __package__ = "tools.bench"
from . import TOOLS  # noqa: E402,F401
from valida.abbina import match_points  # noqa: E402

C13 = 1.0033548378
RT_TOL = 0.2
PPM = {"orbitrap": 10.0, "qtof": 25.0}
LINEAR_RESIDUAL = 0.20
MIN_LEVELS = 4
BANDS = ((0, 10), (10, 30), (30, 100), (100, 1e99))       # height at the top level over the noise floor


def read_table(path) -> dict:
    """{files, mz, rt, area, detected} of the CSV full of mzLab; a cell without area is NaN."""
    with open(path, encoding="utf-8", newline="") as f:
        rows = list(csv.DictReader(line for line in f if not line.startswith("#")))
        names = [k[9:-5] for k in (rows[0] if rows else {}) if k.startswith("datafile:") and k.endswith(":area")]
    cell = lambda r, n: float(r[f"datafile:{n}:area"] or "nan")  # noqa: E731
    return {"files": names, "mz": np.array([float(r["mz"]) for r in rows]), "rt": np.array([float(r["rt"]) for r in rows]),
            "area": np.array([[cell(r, n) for n in names] for r in rows]).reshape(len(rows), len(names)),
            "detected": np.array([[r[f"datafile:{n}:feature_state"] == "DETECTED" for n in names] for r in rows], bool).reshape(len(rows), len(names))}


def rows_of(mz, rt, t: dict, ppm: float, rt_tol: float) -> np.ndarray:
    """The row of each compound, one to one (-1: none)."""
    out = np.full(len(mz), -1, int)
    if len(mz) and len(t["mz"]):
        i, j = match_points(mz, rt, t["mz"], t["rt"], ppm, rt_tol)
        out[i] = j
    return out


def _share(ok, of) -> float | None:
    return round(float(np.sum(ok)) / len(of), 4) if len(of) else None


def linearity(area: np.ndarray, level: np.ndarray) -> float | None:
    """Mean relative residual of one compound from area = k x level over the means of each level; None with fewer than MIN_LEVELS levels."""
    xs, ys = [], []
    for x in sorted(set(level[level > 0])):
        v = area[(level == x) & (area > 0)]
        if len(v):
            xs.append(x), ys.append(float(np.mean(v)))
    if len(xs) < MIN_LEVELS:
        return None
    x, y = np.array(xs), np.array(ys)
    expected = x * np.exp(np.mean(np.log(y / x)))
    return float(np.mean(np.abs(y - expected) / expected))


def _unexplained(truth: dict, t: dict, ppm: float, rt_tol: float) -> dict:
    ions = [(c["mz"], c["rt"]) for c in truth["compounds"]] + [(c["mz_heavy"], c["rt"]) for c in truth["compounds"] if "mz_heavy" in c] + [(m, r) for m, r, _ in truth["matrix"]]
    mz = np.array([m + k * C13 for m, _ in ions for k in range(-2, 4)])
    rt = np.array([r for _, r in ions for _ in range(-2, 4)])
    bad = sum(not np.any((np.abs(mz - m) <= m * ppm * 1e-6) & (np.abs(rt - r) <= rt_tol)) for m, r in zip(t["mz"], t["rt"]))
    return {"rows": len(t["mz"]), "unexplained": int(bad)}


def measure(truth: dict, t: dict, ppm: float | None = None, rt_tol: float = RT_TOL) -> dict:
    """The measures that the kind of the series allows."""
    ppm = ppm or PPM[truth["instrument"]]
    comp = truth["compounds"]
    mz, rt = [c["mz"] for c in comp], [c["rt"] for c in comp]
    level_of = {f["name"]: f["level"] for f in truth["files"]}
    level = np.array([level_of[n] for n in t["files"]])
    row = rows_of(mz, rt, t, ppm, rt_tol)
    seen = np.array([r >= 0 and bool(np.any(t["detected"][r] & (level > 0))) for r in row], bool)
    out = {"kind": truth["kind"], "instrument": truth["instrument"], "seed": truth.get("seed"), "ppm": ppm, "rt_tol": rt_tol, "compounds": len(comp),
           "coverage": {"found": int(seen.sum()), "share": _share(seen, comp)}}
    if comp and "height" in comp[0]:
        ratio = np.array([c["height"] / truth["floor"] for c in comp])
        out["coverage"]["by_height"] = {f"{lo:g}-{hi:g}" if hi < 1e9 else f">{lo:g}": [int(seen[b].sum()), int(b.sum())]
                                        for lo, hi in BANDS for b in [(ratio >= lo) & (ratio < hi)]}
    if truth["kind"] == "dilution":
        res = [linearity(t["area"][r], level) if s else None for r, s in zip(row, seen)]
        known = [x for x in res if x is not None]
        linear = sum(x < LINEAR_RESIDUAL for x in known)
        cells = np.array([t["detected"][r][level > 0].mean() for r, s in zip(row, seen) if s])
        out["linearity"] = {"linear": linear, "share_of_found": _share([1] * linear, range(int(seen.sum()))) if seen.any() else None, "too_few_levels": int(seen.sum()) - len(known),
                            "median_residual": round(float(np.median(known)), 4) if known else None, "detected_cells": round(float(cells.mean()), 4) if len(cells) else None}
    if truth["kind"] == "yeast":
        heavy = rows_of([c["mz_heavy"] for c in comp], rt, t, ppm, rt_tol)
        mix = level > 0
        both = [bool(a >= 0 and b >= 0 and abs(t["rt"][a] - t["rt"][b]) <= rt_tol / 2 and (t["detected"][a] & t["detected"][b])[mix].mean() >= 2 / 3) for a, b in zip(row, heavy)]
        out["pairs"] = {"found": sum(both), "share": _share(both, comp)}
    if "matrix" in truth:
        out["rows"] = _unexplained(truth, t, ppm, rt_tol)
    return out


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("table", type=Path)
    ap.add_argument("truth", type=Path)
    ap.add_argument("--ppm", type=float)
    ap.add_argument("--rt", type=float, default=RT_TOL)
    a = ap.parse_args(argv)
    print(json.dumps(measure(json.loads(a.truth.read_text(encoding="utf-8")), read_table(a.table), a.ppm, a.rt)))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
