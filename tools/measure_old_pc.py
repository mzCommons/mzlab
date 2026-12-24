"""Time and peak memory of a typical mzlab-cli chain on an OLD computer, imitated on Linux: fewer cores (CPU affinity, like `taskset`), a memory
ceiling (RLIMIT_DATA, like `prlimit --data`: private writable memory, so a 64 MB malloc arena that is only reserved does not count) and a slow CPU
(the process group is stopped and continued with SIGSTOP/SIGCONT, like `cpulimit`: 4x runs it 25 % of every 100 ms). A report, not a gate: nothing
here fails on a number. Synthetic data only. Doc: docs/agenti/requirements.md; the CI test is tests/test_old_pc_limits.py.

    python3 tools/measure_old_pc.py --md OUT.md [--json OUT.json] [--cli target/release/mzlab-cli] [--size small|lab] [--configs 4c:0:1,2c:4096:1,2c:2048:1,2c:4096:4]

A configuration is CORES c : MEMORY MB (0 = no ceiling) : SLOWDOWN. The chain: index every file, XIC of three ions per low-resolution file, every
peak of every ion in one `peak table --auto`, a sample table and a high-resolution Flow run (index, detect, align, gap fill, CSV)."""
import argparse
import json
import os
import resource
import signal
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

LR_IONS = "364.4,194.2,305.3"            # parent, in-source fragment and product of tools/dati_sintetici.py
DEFAULT_CONFIGS = "4c:0:1,2c:4096:1,2c:2048:1,2c:4096:4,1c:2048:4"
PERIOD_S = 0.1


def make_data(out: Path, size: str) -> tuple[list[Path], list[Path]]:
    """Low-resolution Full Scan files and high-resolution MS1 files, all invented. `small`: 3 + 3 files of the test size; `lab`: 7 Full Scan files of
    the lab's length and 6 Orbitrap-like files of 3000 scans with 3000 compounds (tools/synthetic_data_large.py)."""
    import numpy as np
    from dati_sintetici import TIMES, full_scan, hr_series
    lr_dir, hr_dir = out / "lr", out / "hr"
    lr_dir.mkdir(parents=True, exist_ok=True); hr_dir.mkdir(parents=True, exist_ok=True)
    rng = np.random.default_rng(2026)
    times = TIMES if size == "lab" else TIMES[:3]
    for t in times:
        full_scan(lr_dir / f"LR_t{t}.mzML", t, rng)
    if size == "lab":
        subprocess.run([sys.executable, str(ROOT / "tools/synthetic_data_large.py"), str(hr_dir), "--files", "6", "--scans", "3000", "--compounds", "3000"],
                       check=True, capture_output=True)
    else:
        for i, t in enumerate((0, 10, 30)):
            par, prod = 2e6 * (0.5 ** (t / 15)), 1e6 * (1 - 0.5 ** (t / 15)) + 1e3 * (i == 0)
            hr_series(hr_dir / f"HR_t{t}.mzML", np.random.default_rng(100 + i), [(310.0678, 6.0, 0.06, par), (326.0627, 5.2, 0.06, prod), (250.1440, 8.0, 0.06, 5e5)], rt_end=10.0)
    return sorted(lr_dir.glob("*.mzML")), sorted(hr_dir.glob("*.mzML"))


def _limits(cores: int, mem_mb: int):
    """The preexec function of the child: its CPUs and its memory ceiling (Linux only)."""
    cpus = sorted(os.sched_getaffinity(0))[:cores]

    def apply():
        os.sched_setaffinity(0, cpus)
        if mem_mb:
            b = mem_mb << 20
            resource.setrlimit(resource.RLIMIT_DATA, (b, b))
    return apply


def _throttle(pgid: int, slow: float, stop: threading.Event):
    """Run the group 1/slow of every period: SIGCONT, sleep, SIGSTOP, sleep. Always leaves it running."""
    on = PERIOD_S / slow
    try:
        while not stop.is_set():
            os.killpg(pgid, signal.SIGCONT); time.sleep(on)
            if stop.is_set():
                break
            os.killpg(pgid, signal.SIGSTOP); time.sleep(PERIOD_S - on)
    except ProcessLookupError:
        return
    try:
        os.killpg(pgid, signal.SIGCONT)
    except ProcessLookupError:
        pass


def run_one(argv: list[str], cores: int, mem_mb: int, slow: float, stdout: Path, cwd: Path) -> dict:
    """Run one command under the limits: wall seconds, peak resident MB (ru_maxrss of this child), exit code (negative = killed by that signal) and
    the stderr tail."""
    err = stdout.with_suffix(stdout.suffix + ".err")
    with open(stdout, "wb") as o, open(err, "wb") as e:
        t0 = time.perf_counter()
        p = subprocess.Popen(argv, stdout=o, stderr=e, cwd=cwd, preexec_fn=_limits(cores, mem_mb), start_new_session=True)
        stop = threading.Event()
        th = threading.Thread(target=_throttle, args=(p.pid, slow, stop), daemon=True) if slow > 1 else None
        if th:
            th.start()
        _, status, ru = os.wait4(p.pid, 0)
        stop.set()
        wall = time.perf_counter() - t0
        p.returncode = os.waitstatus_to_exitcode(status)
        if th:
            th.join()
    # the child's ru_maxrss also holds this launcher's own peak (exec keeps the high-water mark of the image it replaces): a value not above it
    # says only "at most that", and is written with a leading "≤"
    floor = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    peak = round(ru.ru_maxrss / 1024, 1)
    return {"code": p.returncode, "wall_s": round(wall, 2), "peak_mb": peak, "peak_at_most": ru.ru_maxrss <= floor,
            "stderr_tail": err.read_text(encoding="utf-8", errors="replace")[-600:]}


def _plan(hr: list[Path]) -> str:
    names = [f.name for f in hr]
    src = ",".join(f'"file:{n}"' for n in names)
    inputs = ",".join(f'{{"name":"{n}","type":"raw"}}' for n in names)
    return ('{"format":"mzflow/2","inputs":[' + inputs + ',{"name":"samples.json","type":"samples"}],"steps":['
            f'{{"id":"idx","step":"index.mzidx@1","in":{{"source":[{src}]}}}},'
            '{"id":"det","step":"features.detect@3","in":{"index":["idx.index"]}},'
            '{"id":"ali","step":"features.align@1","in":{"peaks":["det.peaks"]}},'
            '{"id":"gap","step":"features.gapfill@1","in":{"table":"ali.table","index":["idx.index"]}},'
            '{"id":"exp","step":"export.table_csv@1","in":{"table":"gap.table","samples":"file:samples.json"}}]}')


def run_chain(cli: list[str], lr: list[Path], hr: list[Path], work: Path, cores: int, mem_mb: int, slow: float) -> list[dict]:
    """The typical chain under one configuration; every step is a record {step, code, wall_s, peak_mb, ...}. It stops at the first step that fails
    (the next ones need its output)."""
    work.mkdir(parents=True, exist_ok=True)
    cache = work / "cache"
    steps: list[tuple[str, list[str], Path]] = [("file index (all files)", [*cli, "--cache", str(cache), "file", "index", *map(str, lr + hr)], work / "index.out")]
    for i, f in enumerate(lr):
        steps.append((f"trace xic ({f.name})", [*cli, "--cache", str(cache), "trace", "xic", str(f), "--mz", LR_IONS, "--da", "0.3", "--out", str(work / f"xic_{i}.json")], work / f"xic_{i}.out"))
    traces = [a for i in range(len(lr)) for a in ("--traces", str(work / f"xic_{i}.json"))]
    steps.append(("peak table --auto (LR)", [*cli, "peak", "table", *traces, "--auto"], work / "peaks.json"))
    hr_dir = hr[0].parent
    steps.append(("sample table (HR)", [*cli, "sample", "table", *map(str, hr)], hr_dir / "samples.json"))
    plan = work / "plan.json"
    plan.write_text(_plan(hr), encoding="utf-8")
    steps.append(("flow run (HR: index, detect, align, gap fill, CSV)", [*cli, "flow", "run", str(plan), "--in", str(hr_dir), "--out", str(work / "run"), "--json"], work / "flow.json"))
    out = []
    for name, argv, stdout in steps:
        r = {"step": name, **run_one(argv, cores, mem_mb, slow, stdout, work)}
        out.append(r)
        if r["code"] != 0:
            break
    return out


def parse_configs(text: str) -> list[tuple[int, int, float]]:
    out = []
    for c in text.split(","):
        cores, mem, slow = c.strip().split(":")
        out.append((int(cores.rstrip("c")), int(mem), float(slow)))
    return out


def label(cores: int, mem_mb: int, slow: float) -> str:
    return f"{cores} cores / {f'{mem_mb} MB' if mem_mb else 'no ceiling'} / {slow:g}×"


def to_md(results: list[dict], meta: dict) -> str:
    cols = [label(*r["config"]) for r in results]
    names = [s["step"] for s in max(results, key=lambda r: len(r["steps"]))["steps"]]
    lines = [f"Machine: {meta['machine']}; data: `--size {meta['size']}` ({meta['files']}). Cells: wall seconds / peak resident MB of the step; "
             "`exit N` = the step failed.", "", "| step | " + " | ".join(cols) + " |", "|---|" + "---|" * len(cols)]
    for n in names:
        cells = []
        for r in results:
            s = next((x for x in r["steps"] if x["step"] == n), None)
            cells.append("-" if s is None else (f"{s['wall_s']} / {'≤ ' if s.get('peak_at_most') else ''}{s['peak_mb']}" if s["code"] == 0 else f"exit {s['code']}"))
        lines.append(f"| {n} | " + " | ".join(cells) + " |")
    tot = [f"{sum(s['wall_s'] for s in r['steps']):.1f} / {max(s['peak_mb'] for s in r['steps'])}" for r in results]
    lines.append("| **whole chain** | " + " | ".join(tot) + " |")
    lines.append("| disk written (index cache and outputs, MB) | " + " | ".join(str(r.get("disk_mb", "-")) for r in results) + " |")
    return "\n".join(lines) + "\n"


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--cli", default=str(ROOT / "target/release/mzlab-cli"))
    ap.add_argument("--size", choices=("small", "lab"), default="lab")
    ap.add_argument("--configs", default=DEFAULT_CONFIGS)
    ap.add_argument("--md"); ap.add_argument("--json")
    ap.add_argument("--write-data", help=argparse.SUPPRESS)
    a = ap.parse_args(argv)
    if a.write_data:
        make_data(Path(a.write_data), a.size)
        return
    if not sys.platform.startswith("linux"):
        sys.exit("measure_old_pc.py needs Linux (CPU affinity, RLIMIT_DATA, process groups)")
    with tempfile.TemporaryDirectory(prefix="mzlab-oldpc-") as tmp:
        tmp = Path(tmp)
        print(f"writing synthetic data ({a.size})...", file=sys.stderr)
        # numpy stays out of this process: a smaller launcher gives a lower "≤" floor (see run_one)
        subprocess.run([sys.executable, __file__, "--write-data", str(tmp / "data"), "--size", a.size], check=True)
        lr, hr = sorted((tmp / "data/lr").glob("*.mzML")), sorted((tmp / "data/hr").glob("*.mzML"))
        mb = sum(f.stat().st_size for f in lr + hr) / 1e6
        meta = {"machine": f"{os.cpu_count()} CPUs, {os.sysconf('SC_PAGE_SIZE') * os.sysconf('SC_PHYS_PAGES') >> 30} GB", "size": a.size,
                "files": f"{len(lr)} LR + {len(hr)} HR mzML, {mb:.0f} MB"}
        results = []
        for i, (cores, mem, slow) in enumerate(parse_configs(a.configs)):
            print(f"[{i + 1}] {label(cores, mem, slow)}", file=sys.stderr)
            steps = run_chain([a.cli], lr, hr, tmp / f"run{i}", cores, mem, slow)
            disk = sum(f.stat().st_size for f in (tmp / f"run{i}").rglob("*") if f.is_file()) / 1e6
            results.append({"config": [cores, mem, slow], "steps": steps, "disk_mb": round(disk, 1)})
            bad = [s for s in steps if s["code"]]
            print(f"    {'FAILED: ' + bad[0]['step'] + ' exit ' + str(bad[0]['code']) if bad else 'ok'}, {sum(s['wall_s'] for s in steps):.1f} s", file=sys.stderr)
    md = to_md(results, meta)
    if a.md:
        Path(a.md).write_text(md, encoding="utf-8")
    if a.json:
        Path(a.json).write_text(json.dumps({"meta": meta, "results": results}, indent=1), encoding="utf-8")
    print(md)


if __name__ == "__main__":
    main()
