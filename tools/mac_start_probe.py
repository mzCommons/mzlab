"""Scratch: starts the Mac app many times (fresh folder, then the same folder again) and prints the stacks of a start that hangs."""
import json, os, subprocess, sys, tempfile, time
from pathlib import Path
sys.path.insert(0, "crates/mzlab-desktop/tests")
from e2e_smoke import write_lr

app = next((Path(sys.argv[1]) / "Contents/MacOS").glob("*")).resolve()
end = time.monotonic() + 60 * int(sys.argv[2]) - 300
count = {"ok": 0, "hang": 0, "died": 0, "bad": 0}
shown = 0
n = 0
while time.monotonic() < end:
    tmp = Path(tempfile.mkdtemp(prefix="probe-")); lr = tmp / "FullScan-0.mzML"; write_lr(lr, 7)
    for second in (False, True):
        n += 1
        report = tmp / "report.json"; report.unlink(missing_ok=True)
        home = tmp / "home"
        if second and (f := next(iter(home.rglob("window.json")), None)):
            s = json.loads(f.read_text()); s["normal"].update(w=900, h=640); s.update(maximized=False, fullscreen=False); f.write_text(json.dumps(s))
        env = dict(os.environ, HOME=str(home), MZLAB_SMOKE=str(report), MZLAB_SMOKE_TIMEOUT="60", MZLAB_SMOKE_FILES="1")
        log = open(tmp / "err.txt", "w+b"); t0 = time.monotonic()
        p = subprocess.Popen([str(app), str(lr)], env=env, stdout=log, stderr=log)
        try:
            p.wait(45); hung = False
        except subprocess.TimeoutExpired:
            hung = True
        took = time.monotonic() - t0
        log.seek(0); err = log.read().decode(errors="replace")[-1500:]
        if hung:
            count["hang"] += 1; shown += 1
            print(f"== start {n} (second={second}) HANG, report there: {report.exists()}\n{err}", flush=True)
            if shown <= 3:
                subprocess.run(["sudo", "sample", str(p.pid), "2", "-file", str(tmp / "s.txt")], capture_output=True)
                print((tmp / "s.txt").read_text(errors="replace")[:60000] if (tmp / "s.txt").exists() else "no sample", flush=True)
            p.kill(); p.wait()
        elif not report.exists():
            count["died"] += 1; print(f"== start {n} (second={second}) DIED code {p.returncode} after {took:.1f} s\n{err}", flush=True)
        else:
            r = json.loads(report.read_text()); k = "ok" if r.get("ok") else "bad"; count[k] += 1
            print(f"start {n} second={second} {k} {took:.1f} s" + ("" if k == "ok" else json.dumps(r)[:600]), flush=True)
print("RESULT (both fixes)", app, json.dumps(count), "starts", n)
