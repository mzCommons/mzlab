"""Compare two complete synthetic Flow studies, keeping each seed separate.
Use counts for decisions so rounded display percentages cannot hide a regression.
"""
from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
    __package__ = "tools.bench"
from .flow_quality import PPM, RT_TOL
from .flow_suite import SEEDS, SERIES


def _require(ok: bool, reason: str) -> None:
    if not ok:
        raise ValueError(reason)


def _number(value, name: str) -> None:
    _require(type(value) in (int, float) and math.isfinite(value) and value >= 0, f"invalid {name}")


def _metrics(row: dict) -> dict:
    total = row["compounds"]
    n = row["rows"]["rows"]
    unexplained = row["rows"]["unexplained"]
    _require(type(total) is int and total > 0 and type(n) is int and n > 0, "invalid denominator")
    _require(type(unexplained) is int and 0 <= unexplained <= n, "invalid unexplained count")
    counts = {"coverage": row["coverage"]["found"]}
    cells = None
    if row["kind"] == "dilution":
        counts["linear"] = row["linearity"]["linear"]
        cells = row["linearity"]["detected_cells"]
        if cells is not None:
            _number(cells, "detected cells")
            _require(cells <= 1, "invalid cell fraction")
        _require((cells is None) == (counts["coverage"] == 0), "inconsistent detected cells")
    else:
        counts["pairs"] = row["pairs"]["found"]
    for key, count in counts.items():
        _require(type(count) is int and 0 <= count <= total, f"invalid {key} count")
        _require(count <= counts["coverage"], f"{key} exceeds coverage")
        if key != "linear":
            _number(row[key]["share"], key)
            _require(row[key]["share"] == round(count / total, 4), f"inconsistent {key} share")
    run = {key: row["run"][key] for key in ("seconds", "cpu_s", "peak_mb")}
    for key, value in run.items():
        if key == "seconds" or value is not None:  # CPU and peak memory are unavailable without wait4.
            _number(value, key)
    return {"compounds": total, "counts": counts, "rows": n, "unexplained": unexplained,
            "missing_cell_share": None if cells is None else round(1 - cells, 4), "run": run}


def _study(doc: dict, split: str) -> dict:
    _require(doc["format"] == "flow-quality/1" and doc["set"] == split, "wrong format or split")
    _require(isinstance(doc["version"], str) and doc["version"].strip(), "missing version")
    params = doc["param"]
    _require(isinstance(params, list) and all(isinstance(p, str) for p in params), "invalid parameters")
    _require(split != "test" or not params, "held-out parameters forbidden")
    expected = {f"{k}-{i}-{s}": (k, i, s) for k, i in SERIES for s in SEEDS[split]}
    results = {}
    for row in doc["results"]:
        name = row["series"]
        _require(name in expected and name not in results and "error" not in row, f"unexpected, duplicate or failed series: {name}")
        instrument = expected[name][1]
        _require(type(row["seed"]) is int and (row["kind"], row["instrument"], row["seed"]) == expected[name],
                 f"inconsistent series: {name}")
        _require(row["ppm"] == PPM[instrument] and row["rt_tol"] == RT_TOL, f"wrong tolerances: {name}")
        results[name] = _metrics(row)
    _require(results.keys() == expected.keys(), "missing series: " + ", ".join(sorted(expected.keys() - results.keys())))
    return results


def compare(baseline: dict, candidate: dict) -> dict:
    """Return a verdict only for like-for-like runs of the same split."""
    try:
        split = baseline["set"]
        _require(split in SEEDS, "unknown split")
        before = _study(baseline, split)
        after = _study(candidate, split)
    except (TypeError, KeyError, OverflowError) as exc:
        raise ValueError(f"invalid study field: {exc}") from exc
    results = []
    for name in sorted(before):
        left, right = before[name], after[name]
        total = left["compounds"]
        _require(total == right["compounds"], f"compound count changed: {name}")
        delta = {key: count - left["counts"][key] for key, count in right["counts"].items()}
        failures = [key for key, change in delta.items() if change * 100 < -2 * total]
        if right["unexplained"] * 100 >= right["rows"]:
            failures.append("unexplained")
        results.append({"series": name, "baseline": left, "candidate": right, "failures": failures,
                        "delta_pp": {k: round(v * 100 / total, 6) for k, v in delta.items()}})
    return {"format": "flow-comparison/1", "set": split, "results": results,
            "versions": [baseline["version"], candidate["version"]], "parameters": [baseline["param"], candidate["param"]],
            "verdict": "fail" if any(row["failures"] for row in results) else "pass"}


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args(argv)
    try:
        report = compare(*(json.loads(path.read_text(encoding="utf-8")) for path in (args.baseline, args.candidate)))
    except (ValueError, OSError) as exc:
        print(f"Cannot compare studies: {exc}", file=sys.stderr)
        return 2
    print(json.dumps(report, indent=2, allow_nan=False))
    return int(report["verdict"] == "fail")


if __name__ == "__main__":
    raise SystemExit(main())
