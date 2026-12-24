"""pytest plugin of the CI (`-p ci_pytest_hang` with PYTHONPATH=tools): a Node program started by a test and still alive after LIMIT seconds is described in the
log (test, command, open pipes, what each thread waits for, native stacks: gdb is installed at the first hang) and then ended, so its test fails with a name instead of holding
the job until its time limit (#6823: three jobs stopped after 30 minutes, each with one Node process left). Linux only: it reads /proc."""
import os
import shutil
import signal
import subprocess
import threading
import time
from pathlib import Path

LIMIT = float(os.environ.get("MZLAB_NODE_LIMIT", 300))     # seconds; the longest Node run of the suite takes well under a minute
PROC = Path("/proc")
NAMES = ("node", "MainThread")                             # Node 24 names its main thread
_test = "outside a test"


def _read(path: Path) -> str:
    try:
        return path.read_bytes().replace(b"\0", b" ").decode("utf-8", "replace").strip()
    except OSError:
        return "?"


def _stat(pid: int) -> tuple[str, int]:
    """(name, parent) of a process, ("", 0) when it is gone."""
    row = _read(PROC / str(pid) / "stat")
    if ")" not in row:
        return "", 0
    return row[row.index("(") + 1:row.rindex(")")], int(row[row.rindex(")") + 2:].split()[1])


def node_children(root: int) -> list[int]:
    """The Node processes below ROOT."""
    table = {int(p.name): _stat(int(p.name)) for p in PROC.iterdir() if p.name.isdigit()}
    below, new = {root}, {root}
    while new:
        new = {p for p, (_name, parent) in table.items() if parent in new} - below
        below |= new
    return sorted(p for p in below - {root} if table[p][0] in NAMES)


def describe(pid: int) -> str:
    """What a hung process is doing, for the log."""
    d = PROC / str(pid)
    out = [f"command: {_read(d / 'cmdline')[:600]}"]
    for fd in ("0", "1", "2"):
        try:
            out.append(f"fd {fd}: {os.readlink(d / 'fd' / fd)}")
        except OSError:
            pass
    for t in sorted((d / "task").glob("*")):
        state = next((x.split(None, 1)[1] for x in _read(t / "status").splitlines() if x.startswith("State:")), "?")
        out.append(f"thread {t.name} {_read(t / 'comm')}: {state}, waits in {_read(t / 'wchan')}, syscall {_read(t / 'syscall').split(' ')[0]}")
    try:
        if os.environ.get("GITHUB_ACTIONS") and LIMIT > 60 and not shutil.which("gdb"):       # only for a real hang: the stacks name the compiler that holds the exit
            subprocess.run(["sudo", "-n", "apt-get", "install", "-y", "-q", "gdb"], stdin=subprocess.DEVNULL, capture_output=True, timeout=120)
        gdb = ["gdb", "-p", str(pid), "-batch", "-ex", "thread apply all bt 20"]
        r = subprocess.run(["sudo", "-n", *gdb] if os.geteuid() else gdb, stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace", timeout=60)
        out.append(r.stdout[-12000:])
    except (OSError, subprocess.SubprocessError) as e:
        out.append(f"no native stacks: {type(e).__name__}")
    return "\n".join(out)


def watch(root: int, limit: float, say, stop: threading.Event, step: float = 5.0) -> None:
    """Looks at the Node processes below ROOT every STEP seconds until STOP is set."""
    seen: dict[int, float] = {}
    while not stop.wait(step):
        now, alive = time.monotonic(), node_children(root)
        seen = {p: seen.get(p, now) for p in alive}
        for p in [p for p in alive if now - seen[p] >= limit]:
            say(f"\n::error::Node still running after {limit:.0f} s in {_test}: ended (tools/ci_pytest_hang.py)\n{describe(p)}\n")
            try:
                os.kill(p, signal.SIGKILL)
            except ProcessLookupError:
                pass


def pytest_runtest_logstart(nodeid):
    global _test
    _test = nodeid


def pytest_configure(config):
    # the controller of xdist runs no test: each worker watches its own children
    if not PROC.is_dir() or (config.getoption("numprocesses", None) and not hasattr(config, "workerinput")):
        return
    log = os.fdopen(os.dup(2), "w", encoding="utf-8", errors="replace")     # taken before the capture of a test replaces it

    def say(text: str) -> None:
        log.write(text)
        log.flush()

    config._node_stop = threading.Event()
    threading.Thread(target=watch, args=(os.getpid(), LIMIT, say, config._node_stop), daemon=True).start()


def pytest_unconfigure(config):
    if hasattr(config, "_node_stop"):
        config._node_stop.set()
