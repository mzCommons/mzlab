"""The Flow button from the command line on a folder of files: `flow auto` (preset picked by the program, no value touched), then `flow run` of every group.

    python3 tools/bench/run_flow.py FOLDER OUT_DIR [--cli target/release/mzlab-cli] [--files NAME...] [--set INSTANCE.NAME=VALUE...]

OUT_DIR gets the plans, one run folder per group, and `flow.json`: groups, warnings, the CSV of each group, wall time and peak memory. A value given with
`--set` is a development run: it is written in `flow.json` so a tuned table is never taken for the preset."""
from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
EXTENSIONS = (".mzml", ".mzxml", ".raw", ".d", ".wiff")


def _timed(cmd: list[str], log: Path) -> dict:
    """Runs one command: exit code, seconds, processor time and peak memory of that process (None on Windows, which has no `os.wait4`), stdout. stderr goes to `log`."""
    cpu = peak = None
    t0 = time.monotonic()
    with open(log, "w", encoding="utf-8") as err:
        p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=err, encoding="utf-8")
        out = p.stdout.read()
        if hasattr(os, "wait4"):
            _, status, use = os.wait4(p.pid, 0)
            p.returncode = os.waitstatus_to_exitcode(status)
            cpu = round(use.ru_utime + use.ru_stime, 2)
            peak = round(use.ru_maxrss / (1024 * 1024 if sys.platform == "darwin" else 1024), 1)    # bytes on a Mac, kB on Linux
        else:
            p.wait()
    return {"code": p.returncode, "seconds": round(time.monotonic() - t0, 2), "cpu_s": cpu, "peak_mb": peak, "stdout": out}


def run(folder: Path, out: Path, cli: Path, names=None, sets=(), libs=()) -> dict:
    files = sorted(p for p in Path(folder).iterdir() if p.suffix.lower() in EXTENSIONS and (not names or p.name in names))
    if not files:
        raise SystemExit("no spectrometry files in the folder")
    out.mkdir(parents=True, exist_ok=True)
    a = _timed([str(cli), "flow", "auto", *map(str, files), *(x for s in sets for x in ("--set", s)), *(x for f in libs for x in ("--lib", str(f))),
                "--out", str(out / "plans"), "--json"], out / "auto.log")
    if a["code"]:
        raise SystemExit(f"flow auto: exit {a['code']}\n{a['stdout'][-2000:]}\n{(out / 'auto.log').read_text()[-2000:]}")
    (out / "auto.json").write_text(a["stdout"], encoding="utf-8")
    groups = []
    for plan in sorted((out / "plans").rglob("*mzflow.json")):
        g = plan.name.removesuffix(".mzflow.json") if plan.parent == out / "plans" else plan.parent.name
        beside = plan.with_name("samples.json")
        if not beside.is_file():                                # the plan asks for samples.json, `flow auto` may write it as GROUP.samples.json (#6302)
            beside = out / "inputs" / g / "samples.json"
            beside.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(plan.with_name(f"{g}.samples.json"), beside)
        r = _timed([str(cli), "flow", "run", str(plan), "--in", str(folder), "--in", str(beside.parent), *(x for f in libs for x in ("--in", str(f))), "--out", str(out / g), "--fresh", "--json"], out / f"{g}.log")
        (out / f"{g}.run.json").write_text(r["stdout"], encoding="utf-8")
        table = out / g / "csv.csv"
        groups.append({"group": g, "table": str(table) if table.is_file() else None, **{k: r[k] for k in ("code", "seconds", "cpu_s", "peak_mb")}})
    doc = {"files": [f.name for f in files], "set": list(sets), "auto_s": a["seconds"], "groups": groups}
    (out / "flow.json").write_text(json.dumps(doc, indent=1) + "\n", encoding="utf-8")
    return doc


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("folder", type=Path)
    ap.add_argument("out", type=Path)
    ap.add_argument("--cli", type=Path, default=ROOT / "target" / "release" / "mzlab-cli")
    ap.add_argument("--files", nargs="*")
    ap.add_argument("--set", action="append", default=[], dest="sets")
    ap.add_argument("--lib", action="append", default=[], dest="libs")
    a = ap.parse_args(argv)
    doc = run(a.folder, a.out, a.cli, a.files, a.sets, a.libs)
    print(json.dumps(doc["groups"]))
    return max((g["code"] for g in doc["groups"]), default=1)


if __name__ == "__main__":
    sys.exit(main())
