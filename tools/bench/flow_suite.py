"""Quality bench of the Flow presets on the synthetic series: generates them, runs `flow auto` + `flow run`, measures. Nothing is tuned here.

    python3 tools/bench/flow_suite.py OUT_DIR --set dev|test [--cli PATH] [--param INSTANCE.NAME=VALUE...]

`dev` (seeds 1-3) may be looked at and used to choose values. `test` (seeds 7, 11, 13) is only run to report: `--param` is refused there. OUT_DIR/report.json
(`flow-quality/1`) has every measure with the program version; the medians over the seeds go to stdout as a Markdown table."""
from __future__ import annotations

import argparse
import json
import statistics
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
    __package__ = "tools.bench"
from . import flow_quality, flow_series, run_flow  # noqa: E402

SEEDS = {"dev": (1, 2, 3), "test": (7, 11, 13)}
SERIES = [(k, i) for k in ("dilution", "yeast") for i in ("orbitrap", "qtof")]


def one(out: Path, kind: str, instrument: str, seed: int, cli: Path, params) -> dict:
    name = f"{kind}-{instrument}-{seed}"
    truth = flow_series.generate(out / name / "mzml", kind, instrument, seed)
    # a process of its own, without numpy: the peak memory of a child starts from the size of the process that launches it
    subprocess.run([sys.executable, run_flow.__file__, str(out / name / "mzml"), str(out / name / "flow"), "--cli", str(cli), *(x for p in params for x in ("--set", p))],
                   check=False, stdout=subprocess.DEVNULL)
    doc = json.loads((out / name / "flow" / "flow.json").read_text(encoding="utf-8"))
    if len(doc["groups"]) != 1 or not doc["groups"][0]["table"]:
        return {"series": name, "error": "expected one group with a table", "groups": doc["groups"]}
    g = doc["groups"][0]
    return {"series": name, **flow_quality.measure(truth, flow_quality.read_table(g["table"])), "run": {k: g[k] for k in ("seconds", "cpu_s", "peak_mb")}}


def table(results: list[dict]) -> str:
    """Medians over the seeds, one line per kind and instrument."""
    out = ["| series | coverage | linear, of all | 12C/13C pairs | rows | unexplained |", "|---|---:|---:|---:|---:|---:|"]
    for kind, ins in SERIES:
        rs = [r for r in results if r.get("kind") == kind and r.get("instrument") == ins]
        if not rs:
            continue
        med = lambda f: statistics.median(f(r) for r in rs)  # noqa: E731
        lin = f"{med(lambda r: r['linearity']['linear'] / r['compounds']):.0%}" if kind == "dilution" else ""
        pairs = f"{med(lambda r: r['pairs']['share']):.0%}" if kind == "yeast" else ""
        out.append(f"| {kind}, {ins} | {med(lambda r: r['coverage']['share']):.0%} | {lin} | {pairs} | {med(lambda r: r['rows']['rows']):g} | {med(lambda r: r['rows']['unexplained']):g} |")
    return "\n".join(out)


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("out", type=Path)
    ap.add_argument("--set", choices=sorted(SEEDS), required=True, dest="which")
    ap.add_argument("--cli", type=Path, default=run_flow.ROOT / "target" / "release" / "mzlab-cli")
    ap.add_argument("--param", action="append", default=[])
    ap.add_argument("--jobs", type=int, default=2)
    a = ap.parse_args(argv)
    if a.param and a.which == "test":
        ap.error("--param is for the development seeds: the test seeds measure the preset as it is")
    version = subprocess.run([str(a.cli), "--version"], capture_output=True, encoding="utf-8", check=True).stdout.splitlines()[0]
    with ThreadPoolExecutor(a.jobs) as pool:
        results = list(pool.map(lambda j: one(a.out, *j, a.cli, a.param), [(k, i, s) for k, i in SERIES for s in SEEDS[a.which]]))
    doc = {"format": "flow-quality/1", "version": version, "set": a.which, "param": a.param, "results": results}
    (a.out / "report.json").write_text(json.dumps(doc, indent=1) + "\n", encoding="utf-8")
    print(f"{version}, {a.which} seeds {', '.join(map(str, SEEDS[a.which]))}\n\n{table(results)}")
    return int(any("error" in r for r in results))


if __name__ == "__main__":
    raise SystemExit(main())
