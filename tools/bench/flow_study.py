"""Two versions of mzLab on the real series of a frozen protocol: runs them with the preset values, measures the tables, compares each series.

    python3 tools/bench/flow_study.py run PROTOCOL.json SERIES_ID MZML_FOLDER STANDARDS.csv OUT --base CLI --candidate CLI
    python3 tools/bench/flow_study.py compare PROTOCOL.json OUT > comparison.json

The protocol (`flow-study-protocol/1`, tools/bench/studies/) names the series, their split and the limits of each instrument: write it before any result. `run` writes OUT/SERIES_ID.json
(`flow-study-run/1`), also for a run that fails, and refuses to overwrite one: move the old file away and keep it. `compare` prints `flow-study-comparison/1`.

- `found`: standards with a detected row, of the visible ones. `linear`: standards whose areas follow the dilution, of those that do so in the raw points. `pairs`: 12C/13C pairs, of the visible ones.
- A series fails when a share falls by more than `max_drop_pp` points; on the `holdout` split the candidate must also reach the limits of its instrument. A missing series fails too, and so does a run that ends with an error, also when its table was written.
- `cells`: the cells of the found standards where the raw file shows the ion, detected, filled or empty. Described, never judged; a filled cell is not a detection.
- Seconds and peak memory are described. Exit 0 = pass, 1 = fail, 2 = input that cannot be compared."""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
import tempfile
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
    __package__ = "tools.bench"
from . import dilution_quality, run_flow  # noqa: E402

SIDES = ("base", "candidate")
SHARES = {"found": ("standards", "found", "visible"), "linear": ("standards", "linear", "raw_linear"), "pairs": ("pairs", "found", "visible")}


def load_protocol(path: Path) -> dict:
    p = json.loads(Path(path).read_text(encoding="utf-8"))
    ids = [s["id"] for s in p["series"]]
    if p["format"] != "flow-study-protocol/1" or len(set(ids)) != len(ids) or any(s["split"] not in ("dev", "test", "holdout") or s["instrument"] not in p["limits"] for s in p["series"]):
        raise ValueError("invalid protocol")
    return p


def _series(protocol: dict, name: str) -> dict:
    return next((s for s in protocol["series"] if s["id"] == name), None) or _fail(f"{name} is not in the protocol")


def _fail(why: str):
    raise ValueError(why)


def run(protocol: dict, name: str, folder: Path, standards: Path, out: Path, clis: dict) -> dict:
    ppm = protocol["ppm"][_series(protocol, name)["instrument"]]
    doc = {"format": "flow-study-run/1", "protocol": protocol["id"], "series": name, "files": sorted(p.name for p in folder.glob("*.mzML")), "sides": {}}
    tables = {}
    for side, cli in clis.items():
        about = {"version": subprocess.run([str(cli), "--version"], capture_output=True, text=True, check=True).stdout.splitlines()[0], "sha256": hashlib.sha256(Path(cli).read_bytes()).hexdigest()}
        work = out / f"{name}-{side}"
        # a process of its own: the peak memory of a child starts from the size of the process that launches it
        done = subprocess.run([sys.executable, run_flow.__file__, str(folder), str(work), "--cli", str(cli)], capture_output=True, text=True)
        report = work / "flow.json"
        groups = json.loads(report.read_text(encoding="utf-8"))["groups"] if report.is_file() else []
        if len(groups) == 1 and groups[0]["table"]:
            tables[side] = Path(groups[0]["table"])
            about["run"] = {k: groups[0][k] for k in ("code", "seconds", "cpu_s", "peak_mb")}
            for big in (p for kind in ("cen-*.mzML", "idx-*.mzidx") for p in tables[side].parent.glob(kind)):
                big.unlink()    # twice the size of the series, for each side: a real Q-TOF series fills the disk before the second side ends
        else:
            about["error"] = f"{len(groups)} groups, no single table: " + (done.stderr or done.stdout)[-300:]
        doc["sides"][side] = about
    if tables:
        paths = dilution_quality.vials_of(folder)
        with tempfile.TemporaryDirectory(dir=out) as keep:
            files = {v: dilution_quality.read_points(p, Path(keep)) for v, p in paths.items()}
            ref = dilution_quality.reference(files, dilution_quality.formulas_of(standards), ppm)
            for side, table in tables.items():
                doc["sides"][side]["measure"] = dilution_quality.measure(dilution_quality.read_table(table), files, ref, ppm)
    return doc


def _counts(measure: dict) -> dict:
    out = {}
    for key, (block, part, whole) in SHARES.items():
        n, of = measure[block][part], measure[block][whole]
        if type(n) is not int or type(of) is not int or n < 0 or of <= 0:
            _fail(f"invalid {key} count")
        out[key] = (n, of)
    return out


def compare(protocol: dict, runs: list[dict]) -> dict:
    """One line per series of the protocol, in its order; the verdict covers all of them."""
    by = {}
    for r in runs:
        if r["format"] != "flow-study-run/1" or r["protocol"] != protocol["id"] or r["series"] in by:
            _fail("a run of another protocol, or two runs of one series")
        _series(protocol, r["series"])
        by[r["series"]] = r
    versions = {side: {(r["sides"][side]["version"], r["sides"][side]["sha256"]) for r in runs} for side in SIDES}
    if any(len(v) > 1 for v in versions.values()):
        _fail("the series were not run with the same two programs")
    rows = []
    for s in protocol["series"]:
        row = {**s, "failures": []}
        rows.append(row)
        if s["id"] not in by:
            row["failures"].append("not run")
            continue
        sides = by[s["id"]]["sides"]
        for side in SIDES:
            if "measure" not in sides[side]:
                row["failures"].append(f"{side} run failed")
        if row["failures"]:
            continue
        # the table can be complete although a later step failed: its numbers are shown, the series does not pass
        row["failures"] += [f"{side} run ended with exit {sides[side]['run']['code']}" for side in SIDES if sides[side]["run"]["code"]]
        before, after = (_counts(sides[side]["measure"]) for side in SIDES)
        row["shares"] = {}
        for key in SHARES:
            (a, of), (b, same) = before[key], after[key]
            if of != same:
                _fail(f"{s['id']}: the two sides count {key} on different references")
            limit = protocol["limits"][s["instrument"]][key] if s["split"] == "holdout" else None
            row["shares"][key] = {"of": of, "base": a, "candidate": b, "delta_pp": round((b - a) * 100 / of, 2), "candidate_pct": round(b * 100 / of, 1), "limit_pct": limit}
            if (a - b) * 100 > protocol["max_drop_pp"] * of:
                row["failures"].append(f"{key} fell")
            if limit is not None and b * 100 < limit * of:
                row["failures"].append(f"{key} under the limit")
        row["rows"] = [sides[side]["measure"]["rows"] for side in SIDES]
        row["cells"] = [sides[side]["measure"]["cells"] for side in SIDES]
        row["decoy_pairs"] = sides["base"]["measure"]["pairs"]["decoy"]
        row["run"] = [sides[side]["run"] for side in SIDES]
    return {"format": "flow-study-comparison/1", "protocol": protocol["id"], "versions": {side: next(iter(v), None) for side, v in versions.items()}, "series": rows,
            "verdict": "fail" if any(r["failures"] for r in rows) else "pass"}


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="what", required=True)
    r = sub.add_parser("run")
    r.add_argument("protocol", type=Path)
    r.add_argument("series")
    r.add_argument("folder", type=Path)
    r.add_argument("standards", type=Path)
    r.add_argument("out", type=Path)
    for side in SIDES:
        r.add_argument(f"--{side}", type=Path, required=True)
    c = sub.add_parser("compare")
    c.add_argument("protocol", type=Path)
    c.add_argument("out", type=Path)
    a = ap.parse_args(argv)
    try:
        protocol = load_protocol(a.protocol)
        if a.what == "run":
            made = a.out / f"{a.series}.json"
            if made.exists():
                _fail(f"{made} exists: keep it under another name before a new run")
            a.out.mkdir(parents=True, exist_ok=True)
            doc = run(protocol, a.series, a.folder, a.standards, a.out, {side: getattr(a, side).resolve() for side in SIDES})
            made.write_text(json.dumps(doc, indent=1) + "\n", encoding="utf-8")
            return int(any("error" in x for x in doc["sides"].values()))
        report = compare(protocol, [json.loads(p.read_text(encoding="utf-8")) for p in sorted(a.out.glob("*.json"))])
    except (ValueError, KeyError, TypeError, OSError) as exc:
        print(f"Cannot compare the studies: {exc}", file=sys.stderr)
        return 2
    print(json.dumps(report, indent=1))
    return int(report["verdict"] == "fail")


if __name__ == "__main__":
    raise SystemExit(main())
