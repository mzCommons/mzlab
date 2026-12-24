"""Time and peak memory of the DESKTOP APP (the Linux binary and its WebKitGTK processes) on an old computer imitated on Linux, with the limits of
tools/measure_old_pc.py: cores by CPU affinity, a slow CPU by stopping and continuing the whole process tree (SIGSTOP/SIGCONT) and a memory ceiling,
by default a memory cgroup (the RAM the app and its WebKit processes really use, like a computer with that much RAM and no swap; needs root) or, with
`--memory rlimit`, RLIMIT_DATA as for the CLI (WebKit reserves tens of GB of address space it never touches, so that ceiling stops it early). The window runs under xvfb and is driven through WebDriver (tauri-driver and
WebKitWebDriver), as a user would: open the files, extract the ions, run a Flow. A report, not a gate. Synthetic data only. Doc: docs/agenti/requirements.md.

    python3 tools/measure_old_pc_app.py --md OUT.md [--json OUT.json] [--app target/desktop/mzlab] [--size small|lab] [--memory cgroup|rlimit] [--configs 4c:0:1,2c:4096:1]

Needs: the app built with `--features app` (`cargo build --profile desktop -p mzlab-desktop --features app`, after tools/build_site.py and
crates/mzlab-desktop/prepare.py), `cargo install tauri-driver`, WebKitWebDriver (Debian/Ubuntu package webkit2gtk-driver) and xvfb-run.
Session 1 (low resolution): start, open every LR file, one XIC of three ions over all of them. Session 2 (high resolution): start, open every HR
file, run the default Flow (Import data, Find features: index, detect, align, gap fill). Each session starts from an empty profile."""
import argparse
import json
import os
import resource
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
from measure_old_pc import DEFAULT_CONFIGS, PERIOD_S, label, parse_configs  # noqa: E402

DRIVER_PORT = 4444
SAMPLE_S = 0.25
IONS = ("364.4", "194.2", "305.3")      # parent, in-source fragment and product of tools/dati_sintetici.py


class Driver:
    """The few W3C WebDriver calls used here, over plain HTTP (no client library)."""

    def __init__(self, port: int):
        self.base, self.sid = f"http://127.0.0.1:{port}", None

    def call(self, method: str, path: str, body=None, timeout: float = 600):
        data = json.dumps(body).encode() if body is not None else None
        req = urllib.request.Request(self.base + path, data=data, method=method, headers={"Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=timeout) as r:
                return json.loads(r.read() or b"{}").get("value")
        except urllib.error.HTTPError as e:
            raise RuntimeError(e.read()[:400].decode(errors="replace")) from None

    def start(self, argv: list[str]):
        caps = {"tauri:options": {"application": argv[0], "args": argv[1:]}}
        self.sid = self.call("POST", "/session", {"capabilities": {"alwaysMatch": caps}}, timeout=900)["sessionId"]

    def js(self, script: str, *args, timeout: float = 600):
        return self.call("POST", f"/session/{self.sid}/execute/sync", {"script": script, "args": list(args)}, timeout)

    def js_async(self, script: str, *args, timeout: float = 600):
        self.call("POST", f"/session/{self.sid}/timeouts", {"script": int(timeout * 1000)})
        return self.call("POST", f"/session/{self.sid}/execute/async", {"script": script, "args": list(args)}, timeout + 30)

    def wait(self, cond: str, timeout: float):
        """Poll a JavaScript condition until it holds; a call that fails while the page reloads is tried again."""
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            try:
                if self.js(f"return !!({cond})", timeout=max(30.0, end - time.monotonic())):
                    return
            except (RuntimeError, OSError):
                pass
            time.sleep(0.2)
        raise TimeoutError(cond)

    def quit(self):
        try:
            self.call("DELETE", f"/session/{self.sid}", timeout=60)
        except (RuntimeError, OSError):
            pass


def _tree(root: int) -> list[int]:
    """The pid and every descendant (the app and the WebKit processes it starts), from the ppid of /proc/*/stat."""
    kids: dict[int, list[int]] = {}
    for d in os.listdir("/proc"):
        if d.isdigit():
            try:
                ppid = int(Path(f"/proc/{d}/stat").read_text().rsplit(")", 1)[1].split()[1])
            except (OSError, IndexError, ValueError):
                continue
            kids.setdefault(ppid, []).append(int(d))
    out, todo = [], [root]
    while todo:
        p = todo.pop()
        out.append(p)
        todo.extend(kids.get(p, []))
    return out


def _mem(pid: int) -> tuple[str, int, int]:
    """(process name, PSS kB, RSS kB); PSS shares the common libraries between the processes, so their sum is not counted twice."""
    try:
        name = Path(f"/proc/{pid}/comm").read_text().strip()
        pss = rss = 0
        for line in Path(f"/proc/{pid}/smaps_rollup").read_text().splitlines():
            if line.startswith("Pss:"):
                pss = int(line.split()[1])
            elif line.startswith("Rss:"):
                rss = int(line.split()[1])
        return name, pss, rss
    except (OSError, ValueError):
        return "", 0, 0


class Watch:
    """Samples the memory of the app's tree every SAMPLE_S and, when slow > 1, runs the tree 1/slow of every period."""

    def __init__(self, driver_pid: int, app: str, slow: float):
        self.driver_pid, self.app, self.slow = driver_pid, app, slow
        self.stop, self.root = threading.Event(), None
        self.peak_pss = self.peak_rss = 0
        self.by_name: dict[str, int] = {}
        self.threads = [threading.Thread(target=self._sample, daemon=True)]
        if slow > 1:
            self.threads.append(threading.Thread(target=self._throttle, daemon=True))
        for t in self.threads:
            t.start()

    def _find(self):
        if self.root is None:
            for p in _tree(self.driver_pid):
                try:
                    if os.readlink(f"/proc/{p}/exe") == self.app:
                        self.root = p
                except OSError:
                    pass
        return _tree(self.root) if self.root else []

    def reset(self):
        self.peak_pss = self.peak_rss = 0

    def _sample(self):
        while not self.stop.is_set():
            tot_pss = tot_rss = 0
            for p in self._find():
                name, pss, rss = _mem(p)
                tot_pss, tot_rss = tot_pss + pss, tot_rss + rss
                self.by_name[name] = max(self.by_name.get(name, 0), pss)
            self.peak_pss, self.peak_rss = max(self.peak_pss, tot_pss), max(self.peak_rss, tot_rss)
            time.sleep(SAMPLE_S)

    def _signal(self, sig):
        for p in self._find():
            try:
                os.kill(p, sig)
            except ProcessLookupError:
                pass

    def _throttle(self):
        on = PERIOD_S / self.slow
        while not self.stop.is_set():
            self._signal(signal.SIGCONT)
            time.sleep(on)
            if self.stop.is_set():
                break
            self._signal(signal.SIGSTOP)
            time.sleep(PERIOD_S - on)
        self._signal(signal.SIGCONT)

    def close(self):
        self.stop.set()
        for t in self.threads:
            t.join()


READY = "location.search.includes('riparti') && typeof E !== 'undefined' && typeof window.upload === 'function' && window.MZLAB_RUST && document.querySelector('#drop')"
OPEN = """const done = arguments[arguments.length - 1];
window.__TAURI__.core.invoke('register_paths', { paths: arguments[0] }).then(r => { window.upload(r.map(window.MZLAB_TOFILE), 'data'); done(r.length); }, e => done('ERR ' + e));"""
# one row per file in the side list (plus the group's box), no row still loading or indexing; E.files counts MS1 and MS2 of a file apart
OPENED = ("document.querySelectorAll('#flst input[type=checkbox]').length > {n} && E.pending.length === 0 && document.querySelector('.pnl.chrom canvas') "
          "&& !document.querySelector('#flst').innerText.includes('%')")
XIC_FILL = """document.querySelector('#xic-add').click();
const f = [...document.querySelectorAll('#xicdlg input.mzf')]; arguments[0].forEach((v, i) => { f[i].value = v; f[i].dispatchEvent(new Event('input', { bubbles: true })); });
document.querySelector('#xic-go').click();"""
XIC_DONE = "E.panels.some(q => q.type === 'xic' && q.traces.length === {n} && q._a && q._a.ymax != null)"
FLOW_STATE = "return [...document.querySelectorAll('.fln')].filter(n => !/^(import$|file:|view:)/.test(n.dataset.key)).map(n => n.innerText.includes('done in') ? 'done' : /err|fail/i.test(n.className) ? 'error' : 'run')"


def _step(name: str, w: Watch, fn) -> dict:
    w.reset()
    t0, err = time.perf_counter(), None
    try:
        fn()
    except Exception as e:  # noqa: BLE001  (a report: the failure is written down, the next configuration still runs)
        err = f"{type(e).__name__}: {str(e)[:300]}"
    time.sleep(SAMPLE_S * 2)
    return {"step": name, "ok": err is None, "error": err, "wall_s": round(time.perf_counter() - t0, 2),
            "peak_mb": round(w.peak_pss / 1024), "peak_rss_mb": round(w.peak_rss / 1024)}


def _flow(d: Driver, timeout: float):
    d.js("document.querySelector('#nav button[data-v=\"flow\"]').click()")
    d.js("document.querySelector('#flow-advanced').click()")
    d.wait("document.querySelector('#flx-run')", timeout)
    d.js("document.querySelector('#flx-run').click()")
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        st = d.js(FLOW_STATE, timeout=timeout)
        if "error" in st:
            raise RuntimeError(f"flow nodes {st}")
        if st and all(s == "done" for s in st):
            return
        time.sleep(0.5)
    raise TimeoutError("flow run")


def session(kind: str, files: list[Path], cfg: tuple[int, int, float], app: str, driver: str, home: Path, memory: str) -> tuple[list[dict], dict]:
    """One app start under the limits: the steps of `kind` (lr or hr), and the peak PSS of each process name (plus `oom_kill`, with a cgroup)."""
    cores, mem, slow = cfg
    cg = make_cgroup(f"mzlab-oldpc-{os.getpid()}-{kind}", mem) if mem and memory == "cgroup" else None
    timeout = 300 * slow
    env = dict(os.environ, HOME=str(home), XDG_DATA_HOME=str(home / "data"), XDG_CACHE_HOME=str(home / "cache"), XDG_CONFIG_HOME=str(home / "config"),
               MZLAB_TEST_DROPPED=os.pathsep.join(str(f) for f in files))  # the app takes only dropped paths (src/dropped.rs): these count as dropped
    drv = subprocess.Popen([driver, "--port", str(DRIVER_PORT)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    time.sleep(1.5)
    w, d, steps = Watch(drv.pid, os.path.realpath(app), slow), Driver(DRIVER_PORT), []
    try:
        launch = [sys.executable, __file__, "--exec-limited", str(cores), str(mem), str(cg or ""), "--", app]

        def start():
            d.start(launch)
            d.wait(READY, timeout)
        steps.append(_step(f"start, {kind.upper()} session (window, page and engine ready)", w, start))
        if not steps[-1]["ok"]:
            return steps, w.by_name
        n = len(files)

        def open_files():
            r = d.js_async(OPEN, [str(f) for f in files], timeout=timeout)
            if r != n:
                raise RuntimeError(f"register_paths: {r}")
            d.wait(OPENED.format(n=n), timeout)
            time.sleep(0.5)                  # still true half a second later: not a gap between two files
            d.wait(OPENED.format(n=n), timeout)
        steps.append(_step(f"open {n} {kind.upper()} files", w, open_files))
        if not steps[-1]["ok"]:
            return steps, w.by_name
        if kind == "lr":
            def xic():
                d.js("const c = document.querySelector('#flst input[type=checkbox]'); if (!c.checked) c.click()")   # every file shown
                d.js("openXic(null, {})")
                d.wait("document.querySelector('#xic-mz') && document.querySelector('#xic-mz').offsetParent", timeout)
                d.js(XIC_FILL, list(IONS))
                d.wait(XIC_DONE.format(n=len(IONS)), timeout)
            steps.append(_step(f"XIC of {len(IONS)} ions over the {n} files", w, xic))
        else:
            steps.append(_step("Flow run (Import data, Find features)", w, lambda: _flow(d, timeout)))
            shown = d.js("return (document.querySelector('.flx-res') || {}).innerText || ''")
            if "error." in shown:            # a raw error key in the results block: the run ended, but its table did not open
                steps[-1]["note"] = shown[shown.index("error."):][:60].split()[0]
        return steps, w.by_name
    finally:
        d.quit()
        w.close()
        os.killpg(drv.pid, signal.SIGKILL)
        drv.wait()
        if cg:
            w.by_name["oom_kill"] = cgroup_oom(cg)
            for _ in range(50):
                try:
                    cg.rmdir()
                    break
                except OSError:
                    time.sleep(0.2)


def exec_limited(cores: int, mem_mb: int, cgroup: str, argv: list[str]):
    """The launcher WebKitWebDriver starts: CPUs and memory ceiling (both inherited by the WebKit processes), then the app itself."""
    os.sched_setaffinity(0, sorted(os.sched_getaffinity(0))[:cores])
    if mem_mb and cgroup:
        Path(cgroup, "cgroup.procs").write_text(str(os.getpid()))
    elif mem_mb:
        resource.setrlimit(resource.RLIMIT_DATA, (mem_mb << 20, mem_mb << 20))
    os.execv(argv[0], argv)


def make_cgroup(name: str, mem_mb: int) -> Path:
    """A memory cgroup of mem_mb (v2 `memory.max`, else v1 `memory.limit_in_bytes`), swap off where the file exists."""
    v2 = Path("/sys/fs/cgroup/cgroup.controllers")
    if v2.exists() and "memory" in v2.read_text():
        d = Path("/sys/fs/cgroup", name)
        d.mkdir()
        (d / "memory.max").write_text(str(mem_mb << 20))
        if (d / "memory.swap.max").exists():
            (d / "memory.swap.max").write_text("0")
    else:
        d = Path("/sys/fs/cgroup/memory", name)
        d.mkdir()
        (d / "memory.limit_in_bytes").write_text(str(mem_mb << 20))
    return d


def cgroup_oom(d: Path) -> int:
    """How many processes the kernel killed for the ceiling (`oom_kill` of memory.events or memory.oom_control)."""
    for f in ("memory.events", "memory.oom_control"):
        try:
            for line in (d / f).read_text().splitlines():
                if line.startswith("oom_kill "):
                    return int(line.split()[1])
        except OSError:
            pass
    return 0


def to_md(results: list[dict], meta: dict) -> str:
    cols = [label(*r["config"]) for r in results]
    names = list(dict.fromkeys(s["step"] for r in results for s in r["steps"]))
    lines = [f"Machine: {meta['machine']}; WebKitGTK {meta['webkit']}; memory ceiling: {meta['memory']}; data: `--size {meta['size']}` ({meta['files']}). Cells: wall seconds / peak MB "
             "(PSS summed over the app and its WebKit processes); `failed` = the step did not finish.", "",
             "| step | " + " | ".join(cols) + " |", "|---|" + "---|" * len(cols)]
    for n in names:
        cells = []
        for r in results:
            s = next((x for x in r["steps"] if x["step"] == n), None)
            cells.append("-" if s is None else (f"{s['wall_s']} / {s['peak_mb']}" + (f" ({s['note']})" if s.get("note") else "")) if s["ok"] else "failed")
        lines.append(f"| {n} | " + " | ".join(cells) + " |")
    lines.append("| **peak of each process (MB)** | " + " | ".join(", ".join(f"{k} {round(v / 1024)}" for k, v in sorted(r["processes"].items()) if v and k != "oom_kill")
                                                         for r in results) + " |")
    lines.append("| processes killed by the ceiling (cgroup `oom_kill`) | " + " | ".join(str(r["processes"].get("oom_kill", "-")) for r in results) + " |")
    lines.append("| disk written (profile, indexes, Flow results; MB) | " + " | ".join(str(r["disk_mb"]) for r in results) + " |")
    return "\n".join(lines) + "\n"


def _webkit() -> str:
    try:
        return subprocess.run(["pkg-config", "--modversion", "webkit2gtk-4.1"], capture_output=True, text=True).stdout.strip() or "?"
    except OSError:
        return "?"


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--app", default=str(ROOT / "target/desktop/mzlab"))
    ap.add_argument("--driver", default=shutil.which("tauri-driver") or str(Path.home() / ".cargo/bin/tauri-driver"))
    ap.add_argument("--size", choices=("small", "lab"), default="lab")
    ap.add_argument("--configs", default=DEFAULT_CONFIGS)
    ap.add_argument("--md")
    ap.add_argument("--json")
    ap.add_argument("--memory", choices=("cgroup", "rlimit"), default="cgroup")
    ap.add_argument("--exec-limited", nargs=3, help=argparse.SUPPRESS)
    ap.add_argument("rest", nargs="*", help=argparse.SUPPRESS)
    a = ap.parse_args(argv)
    if a.exec_limited:
        exec_limited(int(a.exec_limited[0]), int(a.exec_limited[1]), a.exec_limited[2], a.rest)
    if not sys.platform.startswith("linux"):
        sys.exit("measure_old_pc_app.py needs Linux (CPU affinity, RLIMIT_DATA, /proc, WebKitGTK)")
    if not os.environ.get("DISPLAY"):
        os.execvp("xvfb-run", ["xvfb-run", "-a", "-s", "-screen 0 1500x1000x24", sys.executable, __file__, *(argv if argv is not None else sys.argv[1:])])
    for need in (a.app, a.driver):
        if not os.access(need, os.X_OK):
            sys.exit(f"not found or not executable: {need} (see the module docstring)")
    with tempfile.TemporaryDirectory(prefix="mzlab-oldpc-app-") as tmp:
        tmp = Path(tmp)
        print(f"writing synthetic data ({a.size})...", file=sys.stderr)
        subprocess.run([sys.executable, str(ROOT / "tools/measure_old_pc.py"), "--write-data", str(tmp / "data"), "--size", a.size], check=True)
        lr, hr = sorted((tmp / "data/lr").glob("*.mzML")), sorted((tmp / "data/hr").glob("*.mzML"))
        mb = sum(f.stat().st_size for f in lr + hr) / 1e6
        meta = {"machine": f"{os.cpu_count()} CPUs, {os.sysconf('SC_PAGE_SIZE') * os.sysconf('SC_PHYS_PAGES') >> 30} GB", "size": a.size, "webkit": _webkit(), "memory": a.memory,
                "files": f"{len(lr)} LR + {len(hr)} HR mzML, {mb:.0f} MB"}
        results = []
        for i, cfg in enumerate(parse_configs(a.configs)):
            print(f"[{i + 1}] {label(*cfg)}", file=sys.stderr)
            steps, procs = [], {}
            for kind, files in (("lr", lr), ("hr", hr)):
                s, p = session(kind, files, cfg, a.app, a.driver, tmp / f"home{i}{kind}", a.memory)
                steps += s
                procs.update({k: (v + procs.get(k, 0)) if k == "oom_kill" else max(v, procs.get(k, 0)) for k, v in p.items()})
            disk = sum(f.stat().st_size for h in tmp.glob(f"home{i}*") for f in h.rglob("*") if f.is_file()) / 1e6
            results.append({"config": list(cfg), "steps": steps, "processes": procs, "disk_mb": round(disk, 1)})
            bad = [s for s in steps if not s["ok"]]
            print(f"    {'FAILED: ' + bad[0]['step'] + ' ' + str(bad[0]['error']) if bad else 'ok'}, {sum(s['wall_s'] for s in steps):.1f} s", file=sys.stderr)
            md = to_md(results, meta)               # written after every configuration: a long run stopped halfway keeps what it measured
            if a.md:
                Path(a.md).write_text(md, encoding="utf-8")
            if a.json:
                Path(a.json).write_text(json.dumps({"meta": meta, "results": results}, indent=1), encoding="utf-8")
    print(md)


if __name__ == "__main__":
    main()
