#!/usr/bin/env python3
"""Times two builds of one .wasm module against each other in Node, on invented data, and checks that their outputs have the same bytes.

    python3 tools/bench_lazy.py libraries BASE_PKG VARIANT_PKG
    python3 tools/bench_lazy.py interp BASE_PKG VARIANT_PKG --hr HR_PKG [--cli target/debug/mzlab-cli]
    python3 tools/bench_lazy.py hr BASE_PKG VARIANT_PKG

A PKG is the folder wasm-bindgen --target nodejs wrote (after tools/wasm_opt.sh, to time what the site serves). The runs alternate base, variant, variant, base;
the table gives the median of each call. Exit 1 when a median is slower than --max-slowdown percent or an output differs.
"""
import argparse
import json
import random
import shutil
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
NAMES = ["SIN_blank", "SIN_dark", "SIN_t0", "SIN_t05min", "SIN_t10min", "SIN_t20min"]


def run(*a):
    return subprocess.run([str(x) for x in a], cwd=ROOT, check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout


def library_inputs(work, n):
    """An MSP of `n` invented spectra."""
    rng, out = random.Random(1), []
    for i in range(n):
        prec = round(rng.uniform(100, 900), 4)
        peaks = sorted(round(rng.uniform(40, prec), 4) for _ in range(rng.randint(3, 60)))
        out.append("\n".join([f"Name: invented {i}", f"PrecursorMZ: {prec}", "Ion_mode: P", f"Num Peaks: {len(peaks)}"]
                             + [f"{m} {rng.randint(1, 999)}" for m in peaks]))
    (work / "bench.msp").write_text("\n\n".join(out) + "\n", encoding="utf-8")
    return [work / "bench.msp"]


def interp_inputs(work, hr, cli):
    """A `flow run` of tp.generate and tp.link@2 over the synthetic identity series: the files the page calls of `tp.link` read."""
    run(sys.executable, "tools/feat_synthetic.py", work / "series", "--only", "identita")
    d = work / "run"
    (d / "work").mkdir(parents=True)
    for n in NAMES:
        shutil.copy(work / "series" / "identita" / f"{n}.mzML", d / f"{n}.mzML")
    rows = []
    for i, n in enumerate(NAMES):
        kind, t = ("blank", None) if n.endswith("blank") else ("dark", None) if n.endswith("dark") else ("t0", 0) if n.endswith("t0") else ("sample", int(n.split("_t")[1][:-3]))
        rows.append({"compound": "", "concentration": None, "file": f"{n}.mzML", "istd": False, "note": "", "injection_order": i + 1, "replicate": 1, "series": "", "sha256": "",
                     "time": t, "time_confirmed": False, "time_min": t, "kind": kind, "blank_kind": None, "concentration_unit": None, "time_unit": "min"})
    inputs = [{"name": f"{n}.mzML", "type": "raw"} for n in NAMES] + [{"name": "samples.json", "type": "samples"}, {"name": "parent.json", "type": "structure"},
                                                                      {"name": "out.csv", "type": "structure"}, {"name": "mine.csv", "type": "structure"}]
    steps = [{"id": "idx", "step": "index.mzidx@1", "in": {"source": [f"file:{n}.mzML" for n in NAMES]}},
             {"id": "det", "step": "features.detect@3", "in": {"index": ["idx.index"]}},
             {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
             {"id": "gap", "step": "features.gapfill@1", "in": {"table": "ali.table", "index": ["idx.index"]}},
             {"id": "gen", "step": "tp.generate@1", "in": {"parent": "file:parent.json", "imported": ["file:out.csv", "file:mine.csv"]}},
             {"id": "lnk", "step": "tp.link@2", "in": {"table": "gap.table", "samples": "file:samples.json", "parent": "file:parent.json", "index": ["idx.index"],
                                                        "hypotheses": "gen.hypotheses"}}]
    (d / "samples.json").write_text(json.dumps({"samples": rows, "schema": "samples/1"}), encoding="utf-8")
    (d / "parent.json").write_text(json.dumps({"formula": "C22H31N3O4S", "rt": 1.0}), encoding="utf-8")
    shutil.copy(ROOT / "tests" / "dati" / "biotransformer_output.csv", d / "out.csv")
    (d / "mine.csv").write_text("Metabolite ID,Molecular formula,Reaction,Enzyme(s),Biosystem,Precursor ID\nSYN0001,C22H26N2O5S,Oxidative deamination,CYP3A4,Human,parent\n", encoding="utf-8")
    (d / "plan.json").write_text(json.dumps({"format": "mzflow/2", "inputs": inputs, "steps": steps}), encoding="utf-8")
    run(cli, "flow", "run", d / "plan.json", "--in", d, "--out", d / "work")
    return [hr, d, *NAMES]


def hr_inputs(work):
    run(sys.executable, "tools/feat_mirato.py", "--seed", "2", "--profile", "piccolo", "--scale", "1.0", "--out", work / "series")
    return sorted((work / "series").glob("*.mzidx"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("module", choices=["libraries", "interp", "hr"])
    ap.add_argument("base")
    ap.add_argument("variant")
    ap.add_argument("--hr", help="interp: the hr pkg that makes its input table")
    ap.add_argument("--cli", default="target/debug/mzlab-cli")
    ap.add_argument("--spectra", type=int, default=20000, help="libraries: size of the invented library")
    ap.add_argument("--reps", type=int, default=7)
    ap.add_argument("--rounds", type=int, default=5)
    ap.add_argument("--max-slowdown", type=float, default=3.0)
    a = ap.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        if a.module == "libraries":
            script, args = "tools/bench_lazy.js", library_inputs(work, a.spectra)
        elif a.module == "interp":
            if not a.hr:
                ap.error("interp needs --hr")
            script, args = "tools/bench_lazy.js", interp_inputs(work, Path(a.hr).resolve(), a.cli)
        else:
            script, args = "tools/bench_hr.js", hr_inputs(work)
        runs = {"base": [], "variant": []}
        for _ in range(a.rounds):
            for k in ("base", "variant", "variant", "base"):
                pkg = Path(getattr(a, k)).resolve()
                head = [a.module, pkg] if script == "tools/bench_lazy.js" else [pkg]
                runs[k].append(json.loads(run("node", script, *head, a.reps, *args).splitlines()[-1]))
    bad = 0
    for name in runs["base"][0]["paths"]:
        med = {k: statistics.median([t for r in v for t in r["paths"][name]]) for k, v in runs.items()}
        ratio = (med["variant"] / med["base"] - 1) * 100
        same = len({r["sha"][name] for v in runs.values() for r in v}) == 1
        bad += (ratio > a.max_slowdown) + (not same)
        print(f"{name:14} base {med['base']:9.2f} ms  variant {med['variant']:9.2f} ms  {ratio:+6.1f} %  output {'identical' if same else 'DIFFERENT'}")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
