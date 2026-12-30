"""The Flow table against the public dilution and 12C/13C files of the untargeted benchmarking project PR002464 (Metabolomics Workbench, doi 10.21228/M84R7C, CC BY-NC-ND).

    python3 tools/bench/dilution_quality.py TABLE.csv MZML_FOLDER STANDARDS.csv [--ppm 10]

MZML_FOLDER holds the centroid mzML of one batch, vials 1-12, 23, 24 and 39-41; STANDARDS.csv has the columns `name,formula` (sheet "Standards" of the design file).
The reference comes from the raw points and not from mzLab: a trace is at least 5 scans within the tolerance with an apex 20 times the median point of the file.

- **standards**: compounds with an ion visible in vial 9 (apex 10 times the blanks), and those of them with a DETECTED cell of a row at that m/z and RT.
- **cells**: for the standards found, the vials 9-12 whose raw points show the tallest ion: the cell is detected, filled or empty.
- **linearity**: rows detected at the top level and 3 times over the blanks, in spike (vials 9-12), plasma (1-4) and yeast (5-8): the share under 20 % of mean
  relative residual (`flow_quality.linearity`). `raw_linear` is the same measure on the raw apexes of the same rows: what the files allow (plasma is not linear).
- **pairs**: a trace only in vial 23 (12C) and one only in vial 24 (13C), same RT, n x 1.00335 apart
  within a third of the tolerance, heights within a factor 3 (equal amounts); `found` has both rows, `decoy` is the count at a false distance.
- **labels**: median height of the strongest plasma traces in each blank over vial 1. Near 0 when the vial number of a file is true; near 1 in
  batches 1 and 2 of ST004504, whose names do not match the contents: leave that study out."""
from __future__ import annotations

import argparse
import base64
import json
import re
import sys
import tempfile
import zlib
from pathlib import Path

import numpy as np

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
    __package__ = "tools.bench"
from .flow_quality import C13, LINEAR_RESIDUAL, linearity, read_table  # noqa: E402

MASS = {"C": 12.0, "H": 1.00782503207, "N": 14.0030740048, "O": 15.9949146196, "S": 31.972071, "P": 30.97376163, "F": 18.99840322, "Cl": 34.96885268, "Br": 78.9183371,
        "K": 38.96370668, "Na": 22.9897692809}
ELECTRON = 0.00054857990946
IONS = {1: ({"H": 1}, {"Na": 1}, {"N": 1, "H": 4}), -1: ({"H": -1}, {"C": 1, "H": 1, "O": 2}, {"C": 2, "H": 3, "O": 2})}
SERIES = {"spike": {9: 1000, 10: 500, 11: 200, 12: 100}, "plasma": {1: 1000, 2: 500, 3: 200, 4: 100}, "yeast": {5: 1000, 6: 500, 7: 200, 8: 100}}
LIGHT, HEAVY, BLANKS = 23, 24, (39, 40, 41)
VIAL = re.compile(r"_\d_\d{3}_(\d\d)(?:\.mzml)?$", re.I)
RT_TOL, PAIR_RT, MIN_SCANS, OVER_MEDIAN, DECOY, PAIR_RATIO = 0.2, 0.1, 5, 20, 0.05, 3


def read_points(path: Path, keep: Path | None = None) -> dict:
    """{mz, i, scan, rt, sign, median} of the MS1 points of a centroid mzML, sorted by m/z. With `keep` the three long arrays stay on disk in that folder: a
    time-of-flight file has 50 million points and the measure needs 17 files at once."""
    mz, inten, scan, rts, sign = [], [], [], [], 1
    for s in re.finditer(r"<spectrum .*?</spectrum>", path.read_text(encoding="utf-8"), re.S):
        s = s[0]
        if not re.search(r'MS:1000511"[^>]*value="1"', s):
            continue
        sign = -1 if "MS:1000129" in s else 1
        t = re.search(r'MS:1000016"[^>]*value="([^"]+)"([^>]*)', s)
        pair = {}
        for b in re.findall(r"<binaryDataArray .*?</binaryDataArray>", s, re.S):
            raw = base64.b64decode(re.search(r"<binary>(.*?)</binary>", b, re.S)[1])
            raw = zlib.decompress(raw) if "MS:1000574" in b and raw else raw
            pair["mz" if "MS:1000514" in b else "i"] = np.frombuffer(raw, "<f8" if "MS:1000523" in b else "<f4").astype(float)
        mz.append(pair["mz"]), inten.append(pair["i"]), scan.append(np.full(len(pair["mz"]), len(rts)))
        rts.append(float(t[1]) / (60 if "UO:0000010" in t[2] else 1))
    m, i, k = np.concatenate(mz), np.concatenate(inten), np.concatenate(scan)
    o = np.argsort(m)
    o = o[i[o] > 0]
    long = {"mz": m[o], "i": i[o].astype(np.float32), "scan": k[o].astype(np.int32)}
    middle = float(np.median(long["i"]))
    if keep:
        for name, v in long.items():
            np.save(keep / f"{path.stem}.{name}.npy", v)
            long[name] = np.load(keep / f"{path.stem}.{name}.npy", mmap_mode="r")
    return {**long, "rt": np.array(rts), "sign": sign, "median": middle}


def _xic(f: dict, mz: float, ppm: float) -> np.ndarray:
    a, b = np.searchsorted(f["mz"], [mz * (1 - ppm * 1e-6), mz * (1 + ppm * 1e-6)])
    y = np.zeros(len(f["rt"]))
    np.maximum.at(y, f["scan"][a:b], f["i"][a:b])
    return y


def _run(y: np.ndarray, k: int) -> tuple[int, int]:
    """The scans around k with a point, over 1 % of the apex."""
    on = y > y[k] / 100
    a = b = k
    while a > 0 and on[a - 1]:
        a -= 1
    while b + 1 < len(y) and on[b + 1]:
        b += 1
    return a, b


def height_at(f: dict, mz: float, rt: float, ppm: float, rt_tol: float = RT_TOL) -> float:
    a, b = np.searchsorted(f["mz"], [mz * (1 - ppm * 1e-6), mz * (1 + ppm * 1e-6)])
    near = np.abs(f["rt"][f["scan"][a:b]] - rt) <= rt_tol
    return float(np.max(f["i"][a:b][near], initial=0))


def _strongest(i: np.ndarray, floor: float) -> np.ndarray:
    """The points over the floor, from the highest down."""
    p = np.flatnonzero(i >= floor)
    return p[np.argsort(-i[p], kind="stable")]


def traces(f: dict, ppm: float, limit: int = 4000) -> np.ndarray:
    """(m/z, RT, height) of the strongest traces: from the highest point down, each one takes its points."""
    free, floor, out = np.ones(len(f["mz"]), bool), OVER_MEDIAN * f["median"], []
    for p in _strongest(f["i"], floor):
        if len(out) >= limit:
            break
        if not free[p]:
            continue
        a, b = np.searchsorted(f["mz"], [f["mz"][p] * (1 - ppm * 1e-6), f["mz"][p] * (1 + ppm * 1e-6)])
        y = np.zeros(len(f["rt"]))
        np.maximum.at(y, f["scan"][a:b], f["i"][a:b])
        lo, hi = _run(y, f["scan"][p])
        free[a:b][(f["scan"][a:b] >= lo) & (f["scan"][a:b] <= hi)] = False
        if hi - lo + 1 >= MIN_SCANS:
            out.append((f["mz"][p], f["rt"][f["scan"][p]], f["i"][p]))
    return np.array(out).reshape(-1, 3)


def neutral_mass(formula: str) -> float | None:
    parts = re.findall(r"([A-Z][a-z]?)(\d*)", formula)
    if formula == "NA" or not parts or any(e not in MASS for e, _ in parts):
        return None
    return sum(MASS[e] * int(n or 1) for e, n in parts)


def ion_mz(mass: float, sign: int) -> list[float]:
    return [mass + sum(MASS[e] * n for e, n in a.items()) - sign * ELECTRON for a in IONS[sign]]


def visible_standards(files: dict, formulas: list[str], ppm: float) -> list[dict]:
    """The ions of each standard that vial 9 shows and the blanks do not; isomers share one entry."""
    top, sign = files[9], files[9]["sign"]
    floor, out = OVER_MEDIAN * top["median"], []
    for formula in sorted(set(formulas)):
        mass, ions = neutral_mass(formula), []
        for mz in ion_mz(mass, sign) if mass else ():
            y = _xic(top, mz, ppm)
            k = int(np.argmax(y))
            lo, hi = _run(y, k)
            blank = max(height_at(files[b], mz, top["rt"][k], ppm) for b in BLANKS)
            if y[k] >= max(floor, 10 * blank) and hi - lo + 1 >= MIN_SCANS:
                ions.append({"mz": mz, "rt": float(top["rt"][k]), "height": float(y[k])})
        if ions:
            out.append({"formula": formula, "ions": ions})
    return out


def _row(t: dict, col: int, mz: float, rt: float, ppm: float, rt_tol: float) -> int:
    ok = (np.abs(t["mz"] - mz) <= mz * ppm * 1e-6) & (np.abs(t["rt"] - rt) <= rt_tol) & t["detected"][:, col]
    return int(np.flatnonzero(ok)[np.argmin(np.abs(t["rt"][ok] - rt))]) if ok.any() else -1


def pairs_of(light: np.ndarray, heavy: np.ndarray, ppm: float, shift: float = 0.0) -> list[tuple[int, int, int]]:
    """(light, heavy, carbons): the strongest free heavy trace for each light one, from the strongest light trace down."""
    used, out = set(), []
    for i, (mz, rt, height) in enumerate(light):
        n = (heavy[:, 0] - mz - shift) / C13
        k = np.rint(n)
        ok = (np.abs(n - k) * C13 <= mz * ppm / 3 * 1e-6) & (k >= max(2, mz * 0.02)) & (k <= mz / 12) & (np.abs(heavy[:, 1] - rt) <= PAIR_RT)
        ok &= (heavy[:, 2] < height * PAIR_RATIO) & (heavy[:, 2] > height / PAIR_RATIO)
        j = next((int(x) for x in np.flatnonzero(ok) if int(x) not in used), None)
        if j is not None:
            used.add(j)
            out.append((i, j, int(k[j])))
    return out


def _share(a, b):
    return round(a / b, 4) if b else None


def reference(files: dict, formulas: list[str], ppm: float) -> dict:
    """What the raw points say, the same for every table: visible standards, labelled traces and their pairs, blanks against the plasma."""
    only = lambda a, b: np.array([x for x in traces(files[a], ppm) if height_at(files[b], x[0], x[1], ppm) < x[2] / 10]).reshape(-1, 3)  # noqa: E731
    light, heavy, strong = only(LIGHT, HEAVY), only(HEAVY, LIGHT), traces(files[1], ppm, 60)
    return {"standards": visible_standards(files, formulas, ppm), "light": light, "heavy": heavy, "pairs": pairs_of(light, heavy, ppm), "decoy": len(pairs_of(light, heavy, ppm, DECOY)),
            "labels": {str(b): round(float(np.median([height_at(files[b], m, r, ppm) / h for m, r, h in strong])), 3) if len(strong) else None for b in BLANKS}}


def measure(t: dict, files: dict, ref: dict, ppm: float) -> dict:
    col = {int(VIAL.search(n)[1]): c for c, n in enumerate(t["files"])}
    std, light, heavy, pairs = (ref[k] for k in ("standards", "light", "heavy", "pairs"))
    top, found, residual, raw, cells = SERIES["spike"], 0, [], [], {"visible": 0, "detected": 0, "filled": 0, "empty": 0}
    levels = np.array(list(top.values()), float)
    for s in std:
        best = max(s["ions"], key=lambda x: x["height"])
        raw.append(linearity(np.array([height_at(files[v], best["mz"], best["rt"], ppm) for v in top]), levels))
        rows = [r for x in s["ions"] if (r := _row(t, col[9], x["mz"], x["rt"], ppm, RT_TOL)) >= 0]
        found += bool(rows)
        if rows:
            residual.append(linearity(t["area"][rows[0], [col[v] for v in top]], levels))
            row = _row(t, col[9], best["mz"], best["rt"], ppm, RT_TOL)
            for v in top:                                      # what the table has where the raw file shows the ion
                if height_at(files[v], best["mz"], best["rt"], ppm) >= OVER_MEDIAN * files[v]["median"]:
                    k = row if row >= 0 else rows[0]
                    state = "detected" if t["detected"][k, col[v]] else "filled" if t["area"][k, col[v]] > 0 else "empty"
                    cells["visible"] += 1
                    cells[state] += 1
    good = lambda r: sum(x is not None and x < LINEAR_RESIDUAL for x in r)  # noqa: E731
    out = {"rows": len(t["mz"]), "standards": {"visible": len(std), "found": found, "share": _share(found, len(std)), "linear": good(residual), "raw_linear": good(raw)}, "cells": cells, "linearity": {}}
    area = np.nan_to_num(t["area"])
    blank = area[:, [col[b] for b in BLANKS]].max(axis=1)
    for name, vials in SERIES.items():
        c = [col[v] for v in vials]
        keep = np.flatnonzero(t["detected"][:, c[0]] & (area[:, c[0]] > 3 * blank))
        r = [linearity(t["area"][k, c], levels) for k in keep]
        of_raw = [linearity(np.array([height_at(files[v], t["mz"][k], t["rt"][k], ppm) for v in vials]), levels) for k in keep]
        out["linearity"][name] = {"rows": len(keep), "linear": good(r), "raw_linear": good(of_raw), "share": _share(good(r), len(keep)), "too_few_levels": sum(x is None for x in r)}
    seen = np.array([[_row(t, col[LIGHT], *light[i][:2], ppm, RT_TOL) >= 0, _row(t, col[HEAVY], *heavy[j][:2], ppm, RT_TOL) >= 0] for i, j, _ in pairs], bool).reshape(-1, 2)
    both = seen.all(axis=1)
    out["pairs"] = {"visible": len(pairs), "found": int(both.sum()), "share": _share(int(both.sum()), len(pairs)), "light": int(seen[:, 0].sum()), "heavy": int(seen[:, 1].sum()),
                    "strongest_quarter": _share(int(both[: len(pairs) // 4].sum()), len(pairs) // 4), "decoy": ref["decoy"]}
    out["labels"] = ref["labels"]
    return out


def formulas_of(standards: Path) -> list[str]:
    return [x.rsplit(",", 1)[1].strip() for x in standards.read_text(encoding="utf-8").splitlines()[1:]]


def vials_of(folder: Path) -> dict[int, Path]:
    """The file of each vial. Vial 39 of these studies is injected again at the end of a batch, with fragment scans: the first injection is the MS1 run."""
    need = {*LEVEL_VIALS, LIGHT, HEAVY, *BLANKS}
    paths = {int(v[1]): p for p in sorted(folder.glob("*.mzML"), reverse=True) if (v := VIAL.search(p.name)) and int(v[1]) in need}
    if missing := sorted(need - set(paths)):
        raise SystemExit(f"missing vials: {missing}")
    return paths


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("table", type=Path, nargs="+", help="one or more tables of the same files")
    ap.add_argument("folder", type=Path)
    ap.add_argument("standards", type=Path)
    ap.add_argument("--ppm", type=float, default=10.0, help="10 for Orbitrap, 25 for Q-TOF")
    a = ap.parse_args(argv)
    formulas, paths = formulas_of(a.standards), vials_of(a.folder)
    with tempfile.TemporaryDirectory(dir=a.folder) as keep:
        files = {v: read_points(p, Path(keep)) for v, p in paths.items()}
        ref = reference(files, formulas, a.ppm)
        print(json.dumps({str(p): measure(read_table(p), files, ref, a.ppm) for p in a.table}, indent=1))
    return 0


LEVEL_VIALS = [v for s in SERIES.values() for v in s]

if __name__ == "__main__":
    raise SystemExit(main())
