"""Diagnosis only: `diag_dead_page.py SETUP MINUTES`. Starts the installed app again and again, each time right after the last one ended, and writes what a dead page saw."""
import json
import os
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

sys.path.insert(0, "crates/mzlab-desktop/tests")
from e2e_smoke import write_lr  # noqa: E402
from installer_check import install  # noqa: E402

LOOK = """JSON.stringify({i18n: typeof I18N, tags: document.scripts.length, now: performance.now(),
  bad: performance.getEntriesByType('resource').filter(r => r.responseStatus !== 200).map(r => [r.name.split('/').pop(), r.responseStatus, Math.round(r.startTime), Math.round(r.responseEnd)]),
  good: performance.getEntriesByType('resource').filter(r => r.responseStatus === 200).map(r => [r.name.split('/').pop(), Math.round(r.startTime), Math.round(r.responseEnd)])})"""


def page():
    import websocket
    tabs = json.load(urllib.request.urlopen("http://127.0.0.1:9333/json", timeout=5))
    ws = websocket.create_connection(next(t for t in tabs if t["type"] == "page")["webSocketDebuggerUrl"], timeout=10, suppress_origin=True)
    ws.send(json.dumps({"id": 1, "method": "Runtime.evaluate", "params": {"expression": LOOK}}))
    while True:
        m = json.loads(ws.recv())
        if m.get("id") == 1:
            return json.loads(m["result"]["result"]["value"])


app = install(Path(sys.argv[1]))
tmp = Path(tempfile.mkdtemp())
lr, report = tmp / "Full scan 1.mzML", tmp / "report.json"
write_lr(lr)
end, n, dead = time.monotonic() + 60 * float(sys.argv[2]), 0, 0
with open("diag.jsonl", "w", encoding="utf-8") as out:
    while time.monotonic() < end:
        n += 1
        report.unlink(missing_ok=True)
        debug, shell = n % 2 == 0, n % 4 > 1
        env = os.environ | {"MZLAB_SMOKE": str(report), "MZLAB_SMOKE_TIMEOUT": "25", "MZLAB_SMOKE_FILES": "1"}
        if debug:
            env["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"] = "--remote-debugging-port=9333 --remote-allow-origins=*"
        t0, seen, p = time.monotonic(), None, None
        if shell:
            for k in ("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",):
                os.environ.pop(k, None)
            os.environ.update(env)
            os.startfile(lr)
        else:
            p = subprocess.Popen([str(app), str(lr)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        while not report.exists() and time.monotonic() - t0 < 60:
            time.sleep(0.05)
            if seen is None and debug and time.monotonic() - t0 > 15:
                try:
                    seen = page()
                except Exception as e:  # noqa: BLE001
                    seen = {"no look": repr(e)}
        took = time.monotonic() - t0
        if p:
            try:
                p.wait(30)
            except subprocess.TimeoutExpired:
                subprocess.run(["taskkill", "/T", "/F", "/PID", str(p.pid)], check=False, capture_output=True)
        else:
            for _ in range(200):
                if b"mzlab.exe" not in subprocess.run(["tasklist", "/FI", "IMAGENAME eq mzlab.exe"], capture_output=True, check=False).stdout:
                    break
                time.sleep(0.05)
        try:
            r = json.loads(report.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            r = {"ok": False, "none": True}
        ok = bool(r.get("ok"))
        row = {"n": n, "ok": ok, "s": round(took, 2), "debug": debug, "shell": shell}
        if not ok:
            dead += 1
            row |= {"seen": seen, "report": r}
            print(json.dumps(row)[:3000], flush=True)
        out.write(json.dumps(row) + "\n")
        out.flush()
        if n % 25 == 0:
            print(f"{n} starts, {dead} dead", flush=True)
print(f"END {n} starts, {dead} dead")
