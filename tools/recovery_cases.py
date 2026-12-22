#!/usr/bin/env python3
"""Recovery cases: what the CLI does with a broken file, a stale index or a stopped call, on a synthetic Thermo `.raw` (invented numbers).

    python3 tools/recovery_cases.py run [--cli PATH] [--synth PATH] [--work DIR] [--scans N] [--only PREFIX] [--json]
    python3 tools/recovery_cases.py table [--work DIR]

One bench for the open items of RAW-OPEN (#4770), WASM-PERF-AUDIT (#5457) and DESIGN-RECORD-PERFORMANCE (#5743): «a clear recoverable error and no
poisoned cache». `run` writes the clean file once (`thermo_synthetic`), reads it with `file items --cache` (the reference), then applies one damage
per case to a copy: a cut at a fraction of the file, junk bytes, a replaced file of the same name, an entry of the index cache that is cut, empty,
junk or another file's, a call stopped half way (SIGKILL), a cache folder that cannot be written. Each case is read, read again with the same
cache (the answer must not change), repaired (the whole file put back under the same name, same size and time when the case says so) and read a
third time: that answer must equal the reference, byte for byte.
Outcome per case: `same` (exit 0, the reference), `partial` (exit 3, fewer scans than the reference), `refused` (a non-zero exit with its `err.*`
key), and the bad ones, which fail the bench: `silent` (exit 0, other data), `crash` (a signal or exit 7), `poisoned` (the answer changed on the
second read or the repaired file does not give the reference), `unnamed` (a refusal without a key). One JSON line per case in WORK/recovery.jsonl.
Native CLI only: the site (OPFS quota, cancel in a worker) needs a browser and is not covered. Standard library only; a dev tool.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
JUNK = b"\xab"
OPS = ("info", "items", "convert")                                   # the reads of every case: counts and headers, what the page learns, the mzML written
BAD = {"silent", "crash", "poisoned", "unnamed"}
# Reads that end with exit 0 and other data, found by this bench and not fixed: (case, read) -> why. A new `silent` outside this table fails the bench.
# None now: a cut file and junk in the scan trailer say so with exit 3 (RAW-SILENT-READS, #6105); the table stays for the next finding.
KNOWN_SILENT: dict[tuple[str, str], str] = {}
KEY = re.compile(r"\b((?:err|warn)\.[A-Za-z]+\.[A-Za-z]+)\b")


# One case: (name, what it does, damage). A damage is applied by `damage()` to the copy of the file or to the cache.
CASES = [
    ("C1", "file cut at 90 %", ("cut", 0.90)),
    ("C2", "file cut at 50 %", ("cut", 0.50)),
    ("C3", "file cut at 10 %", ("cut", 0.10)),
    ("C4", "file cut to 4 KB (the head and nothing else)", ("cut_bytes", 4096)),
    ("C5", "file cut to zero bytes", ("cut_bytes", 0)),
    ("J1", "4 KB of junk at 97 %", ("junk", 0.97, 4096)),
    ("J2", "4 KB of junk at 50 %", ("junk", 0.50, 4096)),
    ("J3", "4 KB of junk at 10 %", ("junk", 0.10, 4096)),
    ("J4", "64 bytes of junk at 2 %", ("junk", 0.02, 64)),
    ("J5", "the head of the file is junk", ("junk", 0.0, 512)),
    ("J6", "4 KB of junk at 85 % (the scan events)", ("junk", 0.85, 4096)),
    ("J7", "4 KB of junk over the run header", ("junk_run_header", 4096)),
    ("J8", "4 KB of zeros over the last entries of the scan index", ("zeros_scan_index", 4096)),
    ("R1", "same name, other content, same size and time", ("swap_same_stat",)),
    ("R2", "same name, other content, other size", ("swap_other_size",)),
    ("I1", "index entry cut to half", ("entry_cut", 0.5)),
    ("I2", "index entry empty", ("entry_cut", 0.0)),
    ("I3", "index entry with junk in the middle", ("entry_junk",)),
    ("I4", "index entry of another file under this key", ("entry_foreign",)),
    ("I5", "index entry without its completeness record", ("entry_no_sum",)),
    ("K1", "call stopped (SIGKILL) while it builds the index", ("kill", 0.35)),
    ("K2", "call stopped (SIGKILL) at once", ("kill", 0.0)),
    ("U1", "cache folder is a file (cannot be written)", ("cache_is_file",)),
]


def run_cli(cli, args, timeout=300):
    """(exit code, stdout, stderr); a negative code is a signal."""
    r = subprocess.run([str(cli), *args], capture_output=True, text=True, errors="replace", timeout=timeout)
    return r.returncode, r.stdout, r.stderr


DROP = {"sha256", "file", "source_path", "partial"}


def norm(stdout: str):
    """The JSON answer without what changes with the bytes of the file (hash, path); None when it is not JSON."""
    try:
        doc = json.loads(stdout)
    except ValueError:
        return None

    def clean(v):
        if isinstance(v, dict):
            return {k: clean(x) for k, x in v.items() if k not in DROP}
        if isinstance(v, list):
            return [clean(x) for x in v]
        return v
    return clean(doc)


ITEM = re.compile(r'<(spectrum|chromatogram) [^>]*?id="([^"]*)"[^>]*>(.*?)</\1>', re.S)
SHIFTING = re.compile(r' (?:index|defaultArrayLength)="\d+"')


def mzml_items(folder: Path) -> dict:
    """id -> body of every spectrum and chromatogram of the mzML in `folder` (the `index` and `defaultArrayLength` attributes shift when one is left out)."""
    out = {}
    for p in sorted(folder.glob("*.mzML")):
        text = SHIFTING.sub("", p.read_text(encoding="utf-8", errors="replace"))
        out.update({m.group(2): m.group(3) for m in ITEM.finditer(text)})
    return out


def error_key(text: str) -> str:
    m = KEY.search(text)
    return m.group(1) if m else ""


def entries(cache: Path):
    return sorted(cache.glob("*.mzidx")) if cache.is_dir() else []


def read(cli, raw: Path, cache: Path | None, op: str, scratch: Path):
    """One read of `raw`: (exit code, error key, what it gave). `op` is `info`, `items` (JSON, normalized) or `convert` (the mzML items)."""
    cache_args = ["--cache", str(cache)] if cache else []
    if op == "convert":
        shutil.rmtree(scratch, ignore_errors=True)
        code, _, err = run_cli(cli, ["file", "convert", str(raw), "--out", str(scratch), "--fresh", "--json"])
        return code, error_key(err), mzml_items(scratch) if scratch.is_dir() else {}
    code, out, err = run_cli(cli, ["file", op, str(raw), *cache_args, "--json"])
    return code, error_key(err), norm(out)


def judge(op, got, ref):
    """The outcome of one read against the reference (the answer for the content the file has): see the module text."""
    code, key, data = got
    if code < 0 or code == 7:
        return {"outcome": "crash", "code": code, "key": key}
    if code == 0:
        if data == ref:
            return {"outcome": "same", "code": 0}
        return {"outcome": "silent", "code": 0, **diff(op, data, ref)}
    if code == 3:                                                      # items left out or read with less known are said by the exit code and a `warn.*` key
        return {"outcome": "partial", "code": 3, "key": key, **diff(op, data, ref)} if key else {"outcome": "unnamed", "code": 3}
    return {"outcome": "refused", "code": code, "key": key} if key else {"outcome": "unnamed", "code": code}


def diff(op, data, ref):
    """What differs: for the mzML items the number of items changed and left out; for a JSON answer only that it differs."""
    if op == "convert" and isinstance(data, dict) and isinstance(ref, dict):
        return {"changed": sum(1 for k, v in data.items() if k in ref and ref[k] != v), "missing": sum(1 for k in ref if k not in data)}
    return {}


WORST = ["crash", "poisoned", "silent", "unnamed", "refused", "partial", "same"]


def worst(results):
    return min(results, key=lambda r: WORST.index(r["outcome"]))


RUN_HEADER_OWN = 7472                                                 # where a run header of version 66 holds its own address (u64)


def run_header_at(data: bytes) -> int:
    """The byte where the run header of a synthetic file starts: scans numbered from 1 (at 8) and its own address."""
    i = data.find(b"\x01\0\0\0", 8)
    while i >= 0:
        at = i - 8
        if data[at + RUN_HEADER_OWN:at + RUN_HEADER_OWN + 8] == at.to_bytes(8, "little"):
            return at
        i = data.find(b"\x01\0\0\0", i + 1)
    raise SystemExit("no run header found in the synthetic file")


def damage_file(path: Path, spec, other: bytes):
    """Apply a damage to the file at `path`; `other` is a second whole file (another content) for the swaps."""
    data = path.read_bytes()
    kind = spec[0]
    if kind == "cut":
        path.write_bytes(data[: int(len(data) * spec[1])])
    elif kind == "cut_bytes":
        path.write_bytes(data[: spec[1]])
    elif kind == "junk_run_header":
        at = run_header_at(data)
        path.write_bytes(data[:at] + JUNK * spec[1] + data[at + spec[1]:])
    elif kind == "zeros_scan_index":                                  # the index ends where the run header starts
        at = run_header_at(data)
        path.write_bytes(data[:at - spec[1]] + bytes(spec[1]) + data[at:])
    elif kind == "junk":
        at = min(int(len(data) * spec[1]), max(0, len(data) - spec[2]))
        path.write_bytes(data[:at] + JUNK * spec[2] + data[at + spec[2]:])
    elif kind in ("swap_same_stat", "swap_other_size"):
        st = path.stat()
        path.write_bytes(other[: len(data)] if kind == "swap_same_stat" else other[: len(other) * 3 // 4])
        if kind == "swap_same_stat":
            os.utime(path, ns=(st.st_atime_ns, st.st_mtime_ns))


def damage_entry(cache: Path, spec, foreign: Path | None):
    """Apply a damage to the cache entry that the first read made."""
    for e in entries(cache):
        kind = spec[0]
        if kind == "entry_cut":
            with open(e, "r+b") as f:
                f.truncate(int(e.stat().st_size * spec[1]))
        elif kind == "entry_junk":
            data = bytearray(e.read_bytes())
            mid = len(data) // 2
            data[mid:mid + 64] = JUNK * 64
            e.write_bytes(bytes(data))
        elif kind == "entry_foreign" and foreign is not None:
            e.write_bytes(foreign.read_bytes())
        elif kind == "entry_no_sum":
            for s in cache.glob(e.name + ".sum"):
                s.unlink()


def reference(cli, raw: Path, scratch: Path):
    """The answers of a whole file for every read: {op: data}. Stops when the whole file does not read."""
    ref = {}
    for op in OPS:
        code, key, data = read(cli, raw, None, op, scratch)
        if code != 0:
            raise SystemExit(f"the whole file does not read: file {op}: exit {code} {key}")
        ref[op] = data
    return ref


def run_case(cli, work: Path, case, spec, clean: Path, other: bytes, refs: dict):
    d = work / case
    shutil.rmtree(d, ignore_errors=True)
    d.mkdir(parents=True)
    raw, cache, scratch = d / "x.raw", d / "cache", d / "out"
    shutil.copyfile(clean, raw)
    kind = spec[0]
    file_damage = kind in ("cut", "cut_bytes", "junk", "junk_run_header", "zeros_scan_index", "swap_same_stat", "swap_other_size")
    ops = OPS if file_damage else ("info", "items")
    expect = refs["other"] if kind.startswith("swap") else refs["clean"]
    if file_damage:
        damage_file(raw, spec, other)
    elif kind == "cache_is_file":
        cache.write_text("not a folder")
    elif kind.startswith("entry_"):
        for op in ops:
            read(cli, raw, cache, op, scratch)                         # the first reads make the entry that the damage then hits
        foreign = None
        if kind == "entry_foreign":
            fo = d / "other" / "x.raw"
            fo.parent.mkdir()
            fo.write_bytes(other)
            read(cli, fo, d / "cache2", "items", scratch)
            foreign = entries(d / "cache2")[0]
        damage_entry(cache, spec, foreign)
    elif kind == "kill":
        t0 = time.time()
        read(cli, raw, d / "timing", "items", scratch)                 # one whole read: the stop comes at a fraction of its time
        whole = time.time() - t0
        proc = subprocess.Popen([str(cli), "file", "items", str(raw), "--cache", str(cache), "--json"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(whole * spec[1])
        if proc.poll() is None:
            proc.kill()                                                # SIGKILL; TerminateProcess on Windows, where signal has no SIGKILL
        proc.wait()
    outcomes = []
    for op in ops:
        # what the damaged file gives with no cache, then with the cache, then with the cache again
        bare = read(cli, raw, None, op, scratch)
        first = read(cli, raw, cache, op, scratch)
        second = read(cli, raw, cache, op, scratch)
        res = judge(op, first, expect[op])
        res["op"] = op
        if (first[0], first[2]) != (bare[0], bare[2]):
            res = {"outcome": "poisoned", "op": op, "code": first[0], "detail": "the cache changes the answer"}
        elif (second[0], second[2]) != (first[0], first[2]):
            res = {"outcome": "poisoned", "op": op, "code": second[0], "detail": "the second read gives another answer"}
        outcomes.append(res)
    shutil.copyfile(clean, raw)                                        # repaired: the whole file back under the same name (and its time)
    st = clean.stat()
    os.utime(raw, ns=(st.st_atime_ns, st.st_mtime_ns))
    for op in ops:
        code, key, data = read(cli, raw, cache if cache.is_dir() else d / "cache3", op, scratch)
        if code != 0 or data != refs["clean"][op]:
            outcomes.append({"outcome": "poisoned", "op": op, "code": code, "detail": "the repaired file does not give the reference"})
    shutil.rmtree(d, ignore_errors=True)
    res = worst(outcomes)
    res["by_op"] = {o["op"]: o["outcome"] for o in outcomes if "op" in o}
    res["counts"] = {o["op"]: {k: o[k] for k in ("changed", "missing") if k in o} for o in outcomes if o.get("op") == "convert" and "changed" in o}
    return res


def make_fixtures(args, work: Path):
    flags = ["--scans", str(args.scans), "--ms2", "4", "--dda", "--peaks", "120", "--bins", "4", "--ms2-peaks", "30", "--trailer", "64"]
    paths = []
    for name, seed in (("clean.raw", 1), ("other.raw", 2)):
        out = work / name
        r = subprocess.run([args.synth, str(out), *flags, "--seed", str(seed)], capture_output=True, text=True)
        if r.returncode != 0:
            raise SystemExit(f"thermo_synthetic failed: {r.stderr[-300:]}")
        paths.append(out)
    return paths


def run(args) -> int:
    for what, p in (("the CLI", args.cli), ("thermo_synthetic", args.synth)):
        if not Path(p).exists():
            print(f"SKIPPED: {what} not built ({p})", file=sys.stderr)
            return 0
    work = Path(args.work)
    work.mkdir(parents=True, exist_ok=True)
    clean, other = make_fixtures(args, work)
    refs = {}
    for tag, src in (("clean", clean), ("other", other)):               # the answer carries the file name: the references have the name the cases use
        named = work / f"ref-{tag}" / "x.raw"
        named.parent.mkdir(exist_ok=True)
        shutil.copyfile(src, named)
        refs[tag] = reference(args.cli, named, work / f"ref-{tag}-out")
    rows = []
    for case, what, spec in CASES:
        if args.only and not case.startswith(args.only):
            continue
        print(f"[{case}] {what}", file=sys.stderr)
        res = run_case(args.cli, work, case, spec, clean, other.read_bytes(), refs)
        rows.append({"case": case, "what": what, **res})
    with open(work / "recovery.jsonl", "w") as f:
        for d in rows:
            f.write(json.dumps(d) + "\n")
    bad = [d["case"] for d in rows if unexpected(d)]
    if args.json:
        print(json.dumps({"schema": "recovery-cases/1", "scans": args.scans, "cases": rows, "bad": bad}))
    else:
        for d in rows:
            print(f"{d['case']}\t{d['outcome']}\t{d.get('code', '')}\t{d.get('key', d.get('detail', ''))}\t{d['what']}\t{d.get('by_op', '')}")
    return 1 if bad else 0


def unexpected(row) -> bool:
    """A case fails the bench when a read crashed, poisoned the cache or gave no key, or ended with exit 0 and other data and is not in KNOWN_SILENT."""
    by_op = row.get("by_op", {})
    if any(v in ("crash", "poisoned", "unnamed") for v in by_op.values()) or row["outcome"] in ("crash", "poisoned", "unnamed"):
        return True
    return any(v == "silent" and (row["case"], op) not in KNOWN_SILENT for op, v in by_op.items())


def table(args) -> int:
    path = Path(args.work) / "recovery.jsonl"
    if not path.exists():
        print("SKIPPED: no run (run first)", file=sys.stderr)
        return 0
    rows = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
    print("| case | damage | outcome | exit | key or detail | by read |\n|---|---|---|---|---|---|")
    for d in rows:
        ops = ", ".join(f"{k} {v}" for k, v in d.get("by_op", {}).items())
        print(f"| {d['case']} | {d['what']} | {d['outcome']} | {d.get('code', '')} | {d.get('key', d.get('detail', ''))} | {ops} |")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    tdir = os.environ.get("CARGO_TARGET_DIR") or str(ROOT / "target")
    r = sub.add_parser("run", help="apply every damage, read, read again, repair, read a third time")
    r.add_argument("--cli", default=os.environ.get("MZLAB_CLI", str(Path(tdir) / "release" / "mzlab-cli")))
    r.add_argument("--synth", default=os.environ.get("MZLAB_THERMO_SYNTH", str(Path(tdir) / "release" / "examples" / "thermo_synthetic")))
    r.add_argument("--work", default=str(Path(tempfile.gettempdir()) / "mzlab-recovery"))
    r.add_argument("--scans", type=int, default=3000)
    r.add_argument("--only", default="", help="cases whose name starts with this (C, J, R, I, K, U)")
    r.add_argument("--json", action="store_true")
    t = sub.add_parser("table", help="print the table of the last run")
    t.add_argument("--work", default=str(Path(tempfile.gettempdir()) / "mzlab-recovery"))
    a = ap.parse_args()
    return run(a) if a.cmd == "run" else table(a)


if __name__ == "__main__":
    sys.exit(main())
