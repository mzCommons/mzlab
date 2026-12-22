"""Peak counts of the synthetic file of the MassCube paper (doi 10.5281/zenodo.14159704, CC BY 4.0): 13,500 single and 13,500 double peaks inserted in a urine file.

    python3 tools/bench/masscube_quality.py TABLE.csv FOLDER_OF_THE_DEPOSIT

The rule is the authors': the rows within 0.01 of the inserted m/z must be one (single) or two (double). Their counts for MassCube, MS-DIAL, MZmine and XCMS are in the same
CSV files, so the five numbers come from one rule. `missed` is the share with no row at all: a threshold, not a splitting error.

    python3 tools/bench/masscube_quality.py TABLE.csv 8_experimental_data --file Human_Serum_QTOF_RP_positive

On a real file nobody knows the answer. The reference is the agreement of four programs: the peaks of MassCube that are no isotope and that at least two of MS-DIAL, MZmine and
XCMS also report (0.01 and 0.2 min). `share` is how many of them have a row; it is an agreement, not a recall, and it says nothing about the other rows."""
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
from .flow_quality import read_table  # noqa: E402

HALF = 0.01
RT_TOL = 0.2
FILES = {"single": ("inserted_single_peaks.csv", 1), "double": ("Inserted_shoulder_peaks.csv", 2)}
OTHERS = ("masscube", "msdial", "mzmine", "xcms")


def counts(mz, table_mz) -> np.ndarray:
    """Rows strictly within HALF of each m/z."""
    s = np.sort(np.asarray(table_mz, float))
    mz = np.asarray(mz, float)
    return np.searchsorted(s, mz + HALF, "left") - np.searchsorted(s, mz - HALF, "right")


def measure(table: dict, folder: Path) -> dict:
    out = {}
    for kind, (name, right) in FILES.items():
        with open(folder / name, encoding="utf-8", newline="") as f:
            rows = list(csv.DictReader(f))
        n = counts([r["m/z"] for r in rows], table["mz"])
        noise = np.array([float(r["noise_level"]) for r in rows])
        out[kind] = {"peaks": len(rows), "right": round(float(np.mean(n == right)), 4), "missed": round(float(np.mean(n == 0)), 4), "too_many": round(float(np.mean(n > right)), 4),
                     "by_noise": {f"{x:g}": round(float(np.mean(n[noise == x] == right)), 4) for x in sorted(set(noise))},
                     "others": {o: round(float(np.mean([int(float(r[f"{o}_reported_number"])) == right for r in rows])), 4) for o in OTHERS}}
    return out


def _points(path: Path, sep: str, mz: str, rt: str, minutes: float = 1.0, keep=lambda r: True) -> tuple[np.ndarray, np.ndarray, list[dict]]:
    with open(path, encoding="utf-8", newline="") as f:
        rows = [r for r in csv.DictReader(f, delimiter=sep) if keep(r)]
    return np.array([float(r[mz]) for r in rows]), np.array([float(r[rt]) * minutes for r in rows]), rows


def _near(mz, rt, mz_b, rt_b) -> np.ndarray:
    """Whether each point has at least one of the others beside it."""
    o = np.argsort(mz_b)
    m, r = mz_b[o], rt_b[o]
    lo, hi = np.searchsorted(m, mz - HALF, "left"), np.searchsorted(m, mz + HALF, "right")
    return np.array([bool(np.any(np.abs(r[a:b] - x) <= RT_TOL)) for a, b, x in zip(lo, hi, rt)], bool)


def agreed(folder: Path, name: str) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """m/z, RT and height of the peaks that MassCube and at least two of the other three programs report."""
    mz, rt, rows = _points(folder / "masscube" / f"{name}.txt", "\t", "m/z", "RT", keep=lambda r: r["is_isotope"] == "False")
    other = lambda sub, ext: next(p for n in (name, name.replace("Plasma", "Serum")) if (p := folder / sub / f"{n}{ext}").is_file())  # noqa: E731  (two files have another name there)
    votes = sum(_near(mz, rt, *_points(*a)[:2]).astype(int) for a in (
        (other("msdial", ".txt"), "\t", "Precursor m/z", "RT (min)"), (other("mzmine3", ".csv"), ",", "mz", "rt"), (other("xcms", ".csv"), ",", "mz", "rt", 1 / 60)))
    k = votes >= 2
    return mz[k], rt[k], np.array([float(r["peak_height"]) for r in rows])[k]


def measure_file(table: dict, folder: Path, name: str) -> dict:
    mz, rt, height = agreed(folder, name)
    seen = _near(mz, rt, table["mz"], table["rt"])
    q = np.quantile(height, [0.25, 0.5, 0.75])
    band = np.searchsorted(q, height, "right")
    return {"file": name, "agreed": len(mz), "share": round(float(seen.mean()), 4), "by_height_quarter": [round(float(seen[band == b].mean()), 4) if (band == b).any() else None for b in range(4)],
            "rows": len(table["mz"]), "median_height": float(f"{q[1]:.4g}")}


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("table", type=Path)
    ap.add_argument("folder", type=Path)
    ap.add_argument("--file", help="a real file of 8_experimental_data, without extension")
    a = ap.parse_args(argv)
    if a.file:
        print(json.dumps(measure_file(read_table(a.table), a.folder, a.file)))
        return 0
    print(json.dumps(measure(read_table(a.table), a.folder), indent=1))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
