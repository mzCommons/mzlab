"""Child-process side of tools/verifica.py: run one command with its output straight into a log file, in a process group of its own,
and kill the whole group on a timeout (a browser outlives a script killed alone). No pipe exists for an orphan to hold open."""
from __future__ import annotations

import os
import signal
import subprocess
import sys
import time
from pathlib import Path


def kill_tree(p: subprocess.Popen) -> None:
    """Kill the child and everything it started, then reap it with a bounded wait."""
    try:
        if os.name == "nt":
            subprocess.run(["taskkill", "/F", "/T", "/PID", str(p.pid)], capture_output=True, timeout=30)
        else:
            os.killpg(p.pid, signal.SIGKILL)
    except (ProcessLookupError, PermissionError, subprocess.TimeoutExpired):
        pass
    try:
        p.kill()
        p.wait(timeout=10)
    except (ProcessLookupError, subprocess.TimeoutExpired):
        pass


def say_where(p: subprocess.Popen, fh) -> None:
    """Before a hung e2e is killed (Linux): the line of the test it waits at (tests_e2e/lib_stuck.py), then whether the main thread of each page process works or sleeps.
    A loop of the page keeps it busy; a page that sleeps and does not answer a one-line script is a stuck browser."""
    if not Path("/proc/self/task").is_dir():
        return
    try:
        if b"tests_e2e" not in Path(f"/proc/{p.pid}/cmdline").read_bytes():
            return
        parent = {}
        for d in Path("/proc").glob("[0-9]*"):
            try:
                parent[int(d.name)] = int((d / "stat").read_text().rsplit(")", 1)[1].split()[1])
            except (OSError, ValueError, IndexError):
                continue
        below = {p.pid}
        for _ in range(8):
            below |= {c for c, up in parent.items() if up in below}
        ticks = lambda pid: sum(map(int, Path(f"/proc/{pid}/task/{pid}/stat").read_text().rsplit(")", 1)[1].split()[11:13]))
        pages = [c for c in below if b"--type=renderer" in Path(f"/proc/{c}/cmdline").read_bytes()]
        before = {c: ticks(c) for c in pages}
        time.sleep(1)
        lines = [f"PAGE PROCESS {c}: main thread {ticks(c) - before[c]} of {os.sysconf('SC_CLK_TCK')} ticks in 1 s" for c in pages]
        fh.write(("\n" + "\n".join(lines) + "\n").encode())
        fh.flush()
        os.kill(p.pid, signal.SIGUSR1)
        time.sleep(1)
    except OSError:      # a process ended meanwhile
        pass


def run_logged(cmd, log: Path, timeout: float, env, cwd, beat: float, t_zero: float | None) -> tuple[int, bool]:
    """(exit code, timed out). With `t_zero` (start of the whole run) a long step prints a line to stderr every `beat` seconds, so a silent build names itself."""
    log.parent.mkdir(parents=True, exist_ok=True)
    own = {"creationflags": subprocess.CREATE_NEW_PROCESS_GROUP} if os.name == "nt" else {"start_new_session": True}
    t0 = time.time()
    if t_zero is not None:      # the name is out BEFORE the command runs: a hang names its script
        print(f"[{t0 - t_zero:5.0f} s] start {log.stem} (cap {timeout} s)", file=sys.stderr, flush=True)
    with open(log, "wb") as fh:
        p = subprocess.Popen(cmd, cwd=cwd, env=env, stdin=subprocess.DEVNULL, stdout=fh, stderr=subprocess.STDOUT, **own)
        while True:
            left = timeout - (time.time() - t0)
            try:
                return p.wait(timeout=max(0.01, min(beat, left))), False
            except subprocess.TimeoutExpired:
                if left <= beat:
                    say_where(p, fh)
                    kill_tree(p)
                    return 124, True
                if t_zero is not None:
                    print(f"[{time.time() - t_zero:5.0f} s] still running {log.stem} ({time.time() - t0:.0f} s of {timeout} s)", file=sys.stderr, flush=True)


def prepare_feat(root: Path, log: Path, env, sh):
    """Build the shared modules once, then seal the cache before starting any browser."""
    for name, cmd, filename, timeout in (
        ("build mzFinder", ["bash", "tools/build_feat_wasm.sh", "site/static"], "precompila_feat.log", 3600),
        ("seal mzFinder", [sys.executable, str(root / "tools" / "build_site.py"), "--build-json"], "reseal.log", 300),
    ):
        rc, _, dt = sh(cmd, log / filename, timeout, env=env)
        print(f"{name} before the e2e: rc {rc}, {dt:.0f} s", file=sys.stderr, flush=True)
        if rc:
            # A manifest alone would make the next run skip the failed step.
            (root / "site/static/wasm-feat/manifest.json").unlink(missing_ok=True)
            return name, "FAIL", dt, [f"see .verifica/log/{filename}"]
    return None
