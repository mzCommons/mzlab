#!/usr/bin/env python3
"""Cold and warm timings of opening big files, on a disk slowed like a USB stick, without the owner's computer: in a cloud container or
in the manual workflow of the data repository. Files are paths or reference-library names (tools/library.py fetch).

    sudo python3 tools/bench_cold.py FILE|LIBRARY-NAME... [--steps read,info,index,convert,raw_times] [--mbps 40] [--iops 0]
                                     [--runs 3] [--modes cold,warm] [--cli PATH] [--raw-times PATH] [--json OUT]

Cold = the file's pages evicted from the page cache before each run (fadvise on Linux, msync(MS_INVALIDATE) on macOS, an unbuffered open on Windows; the program
stays cached); warm = the same run once untimed first. With --mbps/--iops every step runs in a cgroup that caps the reads of the file's
disk (Linux, root only: v1 blkio.throttle or v2 io.max): a low --iops is what makes the page faults of a memory map costly, as on a USB disk. Every automatic choice (no root, no
cgroup) is printed and kept in the JSON. Steps: read = SHA-256 of the file (the disk alone), info = `mzlab-cli file info`,
index = `mzlab-cli file index` into a fresh cache, convert = `mzlab-cli file convert` into a fresh folder (the mzML SHA-256 is kept, so
two builds can be compared byte for byte), raw_times = the `raw_times` example of mzlab-core. One JSON line per run on stdout; only
times, sizes, memory and hashes, never a value read from the data. Exit 0 ok, 1 a step failed, 2 usage.
"""
import argparse
import ctypes
import hashlib
import json
import mmap
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import library  # noqa: E402

GROUP = "mzlab-slow"
STEPS = ("read", "info", "index", "convert", "raw_times")
MS_INVALIDATE = 2  # <sys/mman.h> of macOS
NO_BUFFERING = 0x20000000  # FILE_FLAG_NO_BUFFERING of CreateFileW
RSS_PER_MB = 1024 * 1024 if sys.platform == "darwin" else 1024  # ru_maxrss: bytes on macOS, KiB on Linux


def log(msg: str) -> None:
    print(msg, file=sys.stderr, flush=True)


def disk_of(path: Path) -> str:
    """`major:minor` of the whole disk under `path` (throttles take the disk, not the partition)."""
    dev = os.stat(path).st_dev
    mm = f"{os.major(dev)}:{os.minor(dev)}"
    sys_dir = Path("/sys/dev/block") / mm
    if (sys_dir / "partition").exists():
        mm = (sys_dir.resolve().parent / "dev").read_text().strip()
    return mm


def slow_group(path: Path, mbps: float, iops: int) -> tuple[Path | None, str]:
    """The `cgroup.procs` of a group capping reads of the disk under `path`, or None and why."""
    if not (mbps or iops):
        return None, "no cap asked"
    if os.geteuid() != 0:
        return None, "not root: reads not capped"
    try:
        mm = disk_of(path)
    except OSError as e:
        return None, f"no block device for {path}: {e}"
    bps = int(mbps * 1024 * 1024)
    v1 = Path("/sys/fs/cgroup/blkio")
    try:
        if v1.is_dir():
            g = v1 / GROUP
            g.mkdir(exist_ok=True)
            (g / "blkio.throttle.read_bps_device").write_text(f"{mm} {bps or 0}")
            (g / "blkio.throttle.read_iops_device").write_text(f"{mm} {iops or 0}")
            return g / "cgroup.procs", f"cgroup v1 blkio on {mm}"
        top = Path("/sys/fs/cgroup")
        if (top / "cgroup.controllers").exists():
            if "io" not in (top / "cgroup.subtree_control").read_text().split():
                (top / "cgroup.subtree_control").write_text("+io")
            g = top / GROUP
            g.mkdir(exist_ok=True)
            (g / "io.max").write_text(f"{mm} rbps={bps or 'max'} riops={iops or 'max'}")
            return g / "cgroup.procs", f"cgroup v2 io.max on {mm}"
    except OSError as e:
        return None, f"cgroup not writable: {e}"
    return None, "no blkio or io cgroup controller"


def invalidate(fd: int, size: int) -> None:
    """macOS has no fadvise: msync(MS_INVALIDATE) over a mapping of the whole file drops its pages from the cache."""
    libc = ctypes.CDLL(None, use_errno=True)
    libc.mmap.restype = ctypes.c_void_p
    libc.mmap.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_longlong]
    libc.msync.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_int]
    libc.munmap.argtypes = [ctypes.c_void_p, ctypes.c_size_t]
    at = libc.mmap(None, size, mmap.PROT_READ, mmap.MAP_SHARED, fd, 0)
    if at == ctypes.c_void_p(-1).value:
        raise OSError(ctypes.get_errno(), "mmap failed")
    try:
        if libc.msync(at, size, MS_INVALIDATE):
            raise OSError(ctypes.get_errno(), "msync failed")
    finally:
        libc.munmap(at, size)


def purge(path: Path) -> None:
    """Windows has neither, and its fsync refuses a file open for reading: an open with no buffering flushes the file and drops its pages when nothing else holds it."""
    k = ctypes.WinDLL("kernel32", use_last_error=True)
    k.CreateFileW.restype = ctypes.c_void_p
    k.CreateFileW.argtypes = [ctypes.c_wchar_p, ctypes.c_uint32, ctypes.c_uint32, ctypes.c_void_p, ctypes.c_uint32, ctypes.c_uint32, ctypes.c_void_p]
    k.CloseHandle.argtypes = [ctypes.c_void_p]
    h = k.CreateFileW(str(path), 0x80000000, 7, None, 3, NO_BUFFERING, None)      # GENERIC_READ, every share mode, OPEN_EXISTING
    if h == ctypes.c_void_p(-1).value:
        raise ctypes.WinError(ctypes.get_last_error())
    k.CloseHandle(h)


def evict(path: Path) -> None:
    """Cold = the run's own pages out of the page cache after an fsync: any user can do it, and the program and its libraries stay
    cached, so a cold run times the data file and not the start of the interpreter. A `.wiff` brings its `.wiff.scan`, a folder
    (`.d`) every file in it."""
    files = sorted(p for p in path.rglob("*") if p.is_file()) if path.is_dir() else [path, path.with_name(path.name + ".scan")]
    for f in files:
        if f.is_file():
            if os.name == "nt":
                purge(f)
                continue
            fd = os.open(f, os.O_RDONLY)
            try:
                os.fsync(fd)
                if hasattr(os, "posix_fadvise"):
                    os.posix_fadvise(fd, 0, 0, os.POSIX_FADV_DONTNEED)
                elif size := os.fstat(fd).st_size:
                    invalidate(fd, size)
            finally:
                os.close(fd)


def run(cmd: list[str], procs: Path | None, env: dict | None = None) -> dict:
    """Wall time, exit code and peak resident memory of one command, placed in the slow group before it starts."""
    def enter():
        if procs:
            procs.write_text(str(os.getpid()))
    t = time.perf_counter()
    p = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, preexec_fn=enter, env=env)
    err = p.stderr.read()
    _, status, use = os.wait4(p.pid, 0)
    s = time.perf_counter() - t
    code = os.waitstatus_to_exitcode(status)
    out = {"s": round(s, 3), "exit": code, "max_rss_mb": round(use.ru_maxrss / RSS_PER_MB, 1)}
    if code:
        out["stderr_tail"] = err.decode(errors="replace").strip().splitlines()[-3:]
    return out


def tree_sha(folder: Path) -> str:
    h = hashlib.sha256()
    for f in sorted(p for p in folder.rglob("*") if p.is_file()):
        h.update(f.relative_to(folder).as_posix().encode() + b"\0" + library.sha256_of(f).encode())
    return h.hexdigest()


def command(step: str, f: Path, a, work: Path) -> list[str]:
    if step == "read":
        return [sys.executable, "-I", "-c", "import hashlib,sys,pathlib\nr=pathlib.Path(sys.argv[1])\nh=hashlib.sha256()\n"
                "for p in sorted(r.rglob('*')) if r.is_dir() else [r]:\n if p.is_file():\n  f=open(p,'rb')\n"
                "  while b:=f.read(8<<20): h.update(b)", str(f)]
    if step == "info":
        return [a.cli, "file", "info", str(f)]
    if step == "index":
        return [a.cli, "--cache", str(work / "cache"), "file", "index", str(f)]
    if step == "convert":
        return [a.cli, "file", "convert", str(f), "--out", str(work / "out")]
    return [a.raw_times, str(f), "--no-cen", "--no-mzml", "--sha"]


def one(step: str, f: Path, mode: str, a, procs: Path | None) -> dict:
    if step == "convert" and f.suffix.lower() == ".mzml":
        return {"skipped": "an mzML is not converted"}
    with tempfile.TemporaryDirectory(dir=a.work) as tmp:
        work = Path(tmp)
        cmd = command(step, f, a, work)
        if mode == "warm":
            run(cmd, None)
            for d in ("cache", "out"):
                shutil.rmtree(work / d, ignore_errors=True)
        else:
            evict(f)
        r = run(cmd, procs)
        if step == "convert" and r["exit"] == 0 and (work / "out").is_dir():
            r["out_sha256"] = tree_sha(work / "out")
        return r


def runs_of(item: dict) -> list[Path]:
    """What a person would open from a fetched item: its top-level entries (a file, a `.d` folder), without the `.wiff.scan` companion."""
    root = Path(item["dir"])
    tops = sorted({root / Path(f).relative_to(root).parts[0] for f in item["files"]})
    return [t for t in tops if not t.name.lower().endswith(".wiff.scan")]


def files_of(keys: list[str]) -> list[Path]:
    out = []
    for k in keys:
        p = Path(k)
        if p.exists():
            out.append(p)
            continue
        r = subprocess.run([sys.executable, str(ROOT / "tools" / "library.py"), "fetch", k, "--json"], stdout=subprocess.PIPE)
        if r.returncode:
            raise SystemExit(f"{k}: neither a file nor a library item")
        out += [x for item in json.loads(r.stdout) for x in runs_of(item)]
    return out


def default_bin(*names: str) -> str:
    target = Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "target")
    return next((str(target / n) for n in names if (target / n).exists()), str(target / names[0]))


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("files", nargs="+")
    ap.add_argument("--steps", default="read,info,index,convert")
    ap.add_argument("--modes", default="cold,warm")
    ap.add_argument("--mbps", type=float, default=0, help="read cap in MiB/s (0: none); a USB 2 stick is about 30, a USB 3 SSD 360")
    ap.add_argument("--iops", type=int, default=0, help="read operations per second cap (0: none): makes random reads costly")
    ap.add_argument("--runs", type=int, default=3)
    ap.add_argument("--cli", default=default_bin("cli/mzlab-cli", "release/mzlab-cli"))
    ap.add_argument("--raw-times", default=default_bin("release/examples/raw_times"))
    ap.add_argument("--work", default=None, help="scratch folder for indexes and mzML (default: the system temp)")
    ap.add_argument("--json", help="also write all the lines here")
    a = ap.parse_args(argv)
    steps, modes = a.steps.split(","), a.modes.split(",")
    if set(steps) - set(STEPS) or set(modes) - {"cold", "warm"}:
        ap.error(f"steps among {','.join(STEPS)}; modes among cold,warm")
    for b in (a.cli, a.raw_times):  # the programs start from the page cache in every run, cold ones too
        if Path(b).is_file():
            Path(b).read_bytes()
    lines, failed = [], False
    for f in files_of(a.files):
        procs, why = slow_group(f, a.mbps, a.iops)
        size = sum(x.stat().st_size for x in f.rglob("*") if x.is_file()) if f.is_dir() else f.stat().st_size
        log(f"{f.name}: {size / 1e6:.1f} MB; read cap: {why}")
        head = {"file": f.name, "bytes": size, "mbps": a.mbps, "iops": a.iops, "cap": why if procs else f"none ({why})"}
        for step in steps:
            for mode in modes:
                for i in range(a.runs):
                    r = {**head, "step": step, "mode": mode, "run": i + 1, **one(step, f, mode, a, procs)}
                    failed |= bool(r.get("exit"))
                    lines.append(r)
                    print(json.dumps(r), flush=True)
                    log(f"  {step:9} {mode:4} #{i + 1}: {r.get('s', '-')} s, {r.get('max_rss_mb', '-')} MB, exit {r.get('exit', r.get('skipped'))}")
    if a.json:
        Path(a.json).write_text("".join(json.dumps(x) + "\n" for x in lines), encoding="utf-8")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
