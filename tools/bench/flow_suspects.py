"""Suspect screening against a known answer: spiked, in every blank, carried over and absent suspects, in two matrices and two batches. All values are invented.

    python3 tools/bench/flow_suspects.py OUT_DIR --set dev|test [--cli PATH]

Each batch is a sequence of ten injections: a solvent standard, blanks, and for each matrix one sample as it is and two spiked ones. The matrix lowers the signal of
the spike (`SUPPRESSION`); some spiked compounds leave `CARRY` of their area in the blank that follows; the contaminants are the same everywhere, blanks too.
The suspect list has all of them and `ABSENT` compounds that are in no file. `flow auto --suspects` and `flow run` do the work, no value touched; the matrix, the batch
and the order of the files are written in `samples.json`, as a user does. OUT_DIR/suspects.json (`flow-suspects/1`) has the counts, stdout a Markdown table.
Exit 1 when a limit of `LIMITS` is broken. A hit by mass on an absent suspect is expected (level 5): it is counted, never a failure."""
from __future__ import annotations

import argparse
import hashlib
import json
import statistics
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
    __package__ = "tools.bench"
from . import flow_series as fs  # noqa: E402
from .flow_suite import SEEDS  # noqa: E402
from .run_flow import ROOT  # noqa: E402

FORMAT = "flow-suspects/1"
PROTON = 1.007276466
SUPPRESSION = {"river": 0.9, "soil": 0.6}
SPIKED, CARRIED, CONTAMINANTS, ABSENT = 60, 12, 20, 300      # the first CARRIED of the spiked ones are carried over
CARRY = 0.03
RT_TOL = 0.15
FOLD = 3.0                                                   # the default blank fold of table.background
# written before the first run: shares of the compounds, and the largest error of a measured carry-over, in percent points
LIMITS = {"recovery": (">=", 0.90), "background_told": (">=", 0.95), "spiked_as_background": ("<=", 0.02), "carryover_error_pct": ("<=", 1.0)}


def sequence() -> list[dict]:
    """The injections of both batches in order; `spike` = the part of the spike the detector sees, `after` = a blank after a spiked injection."""
    out = []
    for b in (1, 2):
        def add(name, kind, matrix="", spike=0.0, after=False, b=b):
            out.append({"name": f"B{b}_{name}", "kind": kind, "matrix": matrix, "batch": str(b), "spike": spike, "after": after})
        add("Blank_start", "blank")
        add("Std_solvent", "std", spike=1.0)
        add("Blank_wash", "blank", after=True)
        for m, part in SUPPRESSION.items():
            add(f"Sample_{m}", "sample", m)
            add(f"Sample_{m}_spike_r1", "sample", m, part)
            add(f"Sample_{m}_spike_r2", "sample", m, part)
        add("Blank_end", "blank", after=True)
    return out


def _key(i: int) -> str:
    return "".join(chr(65 + (i // 26 ** k) % 26) for k in range(14))


def generate(out: Path, instrument: str, seed: int) -> dict:
    """Writes the files and the suspect list; returns the truth."""
    out.mkdir(parents=True, exist_ok=True)
    ins, rng = fs.INSTRUMENTS[instrument], np.random.default_rng([seed, 8896, len(instrument)])
    lo, hi = ins["top"]
    known = fs._ions(rng, SPIKED + CONTAMINANTS, (lo * 100, hi) if instrument == "orbitrap" else (lo * 30, hi))      # a weak spike tests the detection, which flow_suite.py does
    parts = {m: fs._ions(rng, 400, (lo, hi / 10)) for m in SUPPRESSION}
    whole = fs._apart({k: np.concatenate([known[k], *(p[k] for p in parts.values())]) for k in known})
    left = int(np.isin(whole["mz"], known["mz"]).sum())
    if left < SPIKED + CONTAMINANTS:
        known = {k: v[:left] for k, v in whole.items()}
    n_spiked = min(SPIKED, left - CONTAMINANTS)
    take = lambda d, a, b: {k: v[a:b] for k, v in d.items()}  # noqa: E731
    spiked, dirt = take(known, 0, n_spiked), take(known, n_spiked, left)
    matrix = {m: {k: v[np.isin(whole["mz"], p["mz"])] for k, v in whole.items()} for m, p in parts.items()}
    files = sequence()
    drift = {b: rng.normal(1, 0.08) for b in ("1", "2")}
    for f in files:
        gain = drift[f["batch"]] * rng.normal(1, 0.03)
        bits = [fs._with_isotopes({**dirt, "height": dirt["height"] * gain})]
        if f["matrix"]:
            bits.append(fs._with_isotopes({**matrix[f["matrix"]], "height": matrix[f["matrix"]]["height"] * gain}))
        if f["spike"]:
            bits.append(fs._with_isotopes({**spiked, "height": spiked["height"] * f["spike"] * gain}))
        if f["after"]:
            some, before = take(spiked, 0, CARRIED), files[files.index(f) - 1]["spike"]
            bits.append(fs._with_isotopes({**some, "height": some["height"] * before * CARRY * gain}))
        fs._write_file(out / f"{f['name']}.mzML", rng, ins, bits, rng.normal(0, 0.02))
    absent = fs._ions(rng, ABSENT, (1, 2))
    rows, truth = [], []
    for what, d in (("spiked", spiked), ("contaminant", dirt), ("absent", absent)):
        for i in range(len(d["mz"])):
            name = f"{what}{i + 1}"
            rows.append(f"{name},{_key(len(rows) + 1)},{d['mz'][i] - PROTON:.6f}")
            truth.append({"name": name, "what": what, "carried": what == "spiked" and i < CARRIED, "mz": round(float(d["mz"][i]), 6), "rt": round(float(d["rt"][i]), 4)})
    (out / "suspects.csv").write_text("name,inchikey,mass\n" + "\n".join(rows) + "\n", encoding="utf-8")
    doc = {"instrument": instrument, "seed": seed, "files": files, "suspects": truth}
    (out / "truth.json").write_text(json.dumps(doc, indent=1) + "\n", encoding="utf-8")
    return doc


def fill_samples(group: Path, files: list[dict]) -> None:
    """Writes role, matrix, batch and place of each file in `samples.json`, and its new SHA-256 in the plan."""
    path, plan = group / "samples.json", group / "mzflow.json"
    doc, by_name = json.loads(path.read_text(encoding="utf-8")), {f["name"]: (i, f) for i, f in enumerate(files)}
    for s in doc["samples"]:
        i, f = by_name[Path(s["file"]).stem]
        s.update(sample_type=f["kind"], matrix=f["matrix"], batch=f["batch"], injection_order=i + 1)
    old = hashlib.sha256(path.read_bytes()).hexdigest()
    path.write_text(json.dumps(doc), encoding="utf-8")
    text = plan.read_text(encoding="utf-8")
    plan.write_text(text.replace(old, hashlib.sha256(path.read_bytes()).hexdigest()), encoding="utf-8")


def score(truth: dict, screen: dict, table: dict) -> dict:
    """The counts of one run. `table`: row id -> area of each file (0 = no peak found), by file name."""
    best: dict[str, dict] = {}
    chance = set()
    where = {s["name"]: s for s in truth["suspects"]}
    for h in screen["hits"]:
        for c in h["candidates"]:
            s = where[c["name"]]
            if s["what"] == "absent":
                chance.add(s["name"])
            elif abs(h["rt"] - s["rt"]) <= RT_TOL and h["adduct"] == "[M+H]+":
                best.setdefault(s["name"], h)
    of = lambda what: [s for s in truth["suspects"] if s["what"] == what]  # noqa: E731
    low = lambda s: (f := best[s["name"]]["presence"]["blank_fold"]) is not None and f < FOLD  # noqa: E731
    spiked, dirt = of("spiked"), of("contaminant")
    found, dirty = [s for s in spiked if s["name"] in best], [s for s in dirt if s["name"] in best]
    left = [best[s["name"]]["presence"]["carryover"] for s in found if s["carried"]]
    areas = {f["name"]: f for f in truth["files"]}
    cells = [(s, table[str(best[s["name"]]["feature"])]) for s in found]
    per = {}
    for m in SUPPRESSION:
        mine = [n for n, f in areas.items() if f["matrix"] == m and f["spike"]]
        solvent = [n for n, f in areas.items() if f["kind"] == "std"]
        got = [(np.array([a[n] for n in mine]), np.array([a[n] for n in solvent])) for _, a in cells]
        full = [(x, y) for x, y in got if (x > 0).all() and (y > 0).all()]
        batch = {b: [i for i, n in enumerate(mine) if areas[n]["batch"] == b] for b in ("1", "2")}
        per[m] = {"recovery": round(sum((x > 0).any() for x, _ in got) / len(spiked), 4),
                  "matrix_effect": round(statistics.median(x.mean() / y.mean() for x, y in full), 4), "expected_effect": SUPPRESSION[m],
                  "cv_within_batch_pct": round(100 * statistics.median(float(np.mean([x[i].std(ddof=1) / x[i].mean() for i in batch.values()])) for x, _ in full), 2),
                  "cv_all_pct": round(100 * statistics.median(x.std(ddof=1) / x.mean() for x, _ in full), 2)}
    out = {"instrument": truth["instrument"], "seed": truth["seed"], "spiked": len(spiked), "contaminants": len(dirt), "absent": len(of("absent")), "matrices": per,
           "recovery": min(p["recovery"] for p in per.values()), "background_told": round(sum(map(low, dirty)) / len(dirt), 4),
           "spiked_as_background": round(sum(map(low, found)) / max(1, len(found)), 4), "carried": len(left), "carryover_measured": sum(c is not None for c in left),
           "carryover_error_pct": round(statistics.median(abs(c["pct"] - 100 * CARRY) for c in left if c), 3) if any(left) else None, "absent_with_a_hit": len(chance)}
    out["broken"] = [k for k, (op, x) in LIMITS.items() if out[k] is None or (out[k] < x if op == ">=" else out[k] > x)]
    return out


def read_areas(path: Path) -> dict:
    """Row id -> file name -> area of the peak found there, 0 without one (an area only filled is not a recovery)."""
    from .flow_quality import read_table
    import csv
    t = read_table(path)
    with open(path, encoding="utf-8") as f:
        ids = [r["id"] for r in csv.DictReader(f)]
    return {i: {n: float(a) if d else 0.0 for n, a, d in zip(t["files"], t["area"][k], t["detected"][k])} for k, i in enumerate(ids)}


def one(out: Path, instrument: str, seed: int, cli: Path) -> dict:
    here = out / f"suspects-{instrument}-{seed}"
    truth = generate(here / "mzml", instrument, seed)
    files = [str(here / "mzml" / f"{f['name']}.mzML") for f in truth["files"]]

    def call(*a):
        r = subprocess.run([str(cli), "flow", *a], capture_output=True, encoding="utf-8")
        if r.returncode:
            raise SystemExit(f"flow {a[0]}: exit {r.returncode}\n{r.stderr[-2000:]}")
    call("auto", *files, "--suspects", str(here / "mzml" / "suspects.csv"), "--out", str(here / "plans"), "--json")
    groups = sorted(p.parent for p in (here / "plans").rglob("mzflow.json"))
    if len(groups) != 1:
        raise SystemExit(f"expected one group, got {len(groups)}")
    fill_samples(groups[0], truth["files"])
    call("run", str(groups[0] / "mzflow.json"), "--in", str(here / "mzml"), "--in", str(groups[0]), "--out", str(here / "run"), "--fresh", "--json")
    return score(truth, json.loads((here / "run" / "sus.json").read_text(encoding="utf-8")), read_areas(here / "run" / "csv.csv"))


def table(results: list[dict]) -> str:
    out = ["| series | recovery | in the blanks, told | spiked taken for background | carry-over error, points | matrix effect river / soil | CV in / across batches | absent with a hit | limits |",
           "|---|---:|---:|---:|---:|---:|---:|---:|---|"]
    for r in results:
        m = r["matrices"]
        effect = " / ".join(f"{m[k]['matrix_effect']:.2f} ({m[k]['expected_effect']:g})" for k in m)
        cv = " / ".join(f"{max(p[k] for p in m.values()):.0f} %" for k in ("cv_within_batch_pct", "cv_all_pct"))
        out.append(f"| {r['instrument']}, seed {r['seed']} | {r['recovery']:.0%} | {r['background_told']:.0%} | {r['spiked_as_background']:.0%} | {r['carryover_error_pct']} | {effect} | {cv} | "
                   f"{r['absent_with_a_hit']} of {r['absent']} | {', '.join(r['broken']) or 'met'} |")
    return "\n".join(out)


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("out", type=Path)
    ap.add_argument("--set", choices=sorted(SEEDS), required=True, dest="which")
    ap.add_argument("--cli", type=Path, default=ROOT / "target" / "release" / "mzlab-cli")
    ap.add_argument("--jobs", type=int, default=2)
    a = ap.parse_args(argv)
    version = subprocess.run([str(a.cli), "--version"], capture_output=True, encoding="utf-8", check=True).stdout.splitlines()[0]
    with ThreadPoolExecutor(a.jobs) as pool:
        results = list(pool.map(lambda j: one(a.out, *j, a.cli), [(i, s) for i in fs.INSTRUMENTS for s in SEEDS[a.which]]))
    doc = {"format": FORMAT, "version": version, "set": a.which, "limits": {k: " ".join(map(str, v)) for k, v in LIMITS.items()}, "results": results}
    (a.out / "suspects.json").write_text(json.dumps(doc, indent=1) + "\n", encoding="utf-8")
    print(f"{version}, {a.which} seeds\n\n{table(results)}")
    return int(any(r["broken"] for r in results))


if __name__ == "__main__":
    raise SystemExit(main())
