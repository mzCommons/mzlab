"""Trial only: the message of an update that gives up, many times: is it on top of the program that was opened again? many.py ROUNDS"""
import ctypes as C, json, os, shutil, subprocess, sys, time
from ctypes import wintypes as W
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "crates/mzlab-desktop/tests"))
import installer_check as c  # noqa: E402
u = C.windll.user32
u.WindowFromPoint.argtypes, u.WindowFromPoint.restype = [W.POINT], W.HWND
u.GetAncestor.argtypes, u.GetAncestor.restype = [W.HWND, W.UINT], W.HWND
u.GetWindowLongW.argtypes = [W.HWND, C.c_int]
u.GetWindow.argtypes, u.GetWindow.restype = [W.HWND, W.UINT], W.HWND


def dialogs(pid):
    got = []
    @C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
    def each(h, _):
        q = W.DWORD(); u.GetWindowThreadProcessId(W.HWND(h), C.byref(q))
        if q.value == pid and u.IsWindowVisible(W.HWND(h)):
            t, r = C.create_unicode_buffer(200), W.RECT(); u.GetWindowTextW(W.HWND(h), t, 200); u.GetWindowRect(W.HWND(h), C.byref(r))
            got.append((h, t.value, (r.left, r.top, r.right, r.bottom), bool(u.GetWindowLongW(h, -20) & 8), bool(u.GetWindow(h, 4))))
        return True
    u.EnumWindows(each, 0)
    return got


def everything():
    @C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
    def each(h, _):
        if u.IsWindowVisible(W.HWND(h)):
            t, k, r, q = C.create_unicode_buffer(200), C.create_unicode_buffer(100), W.RECT(), W.DWORD()
            u.GetWindowTextW(W.HWND(h), t, 200); u.GetClassNameW(W.HWND(h), k, 100); u.GetWindowRect(W.HWND(h), C.byref(r)); u.GetWindowThreadProcessId(W.HWND(h), C.byref(q))
            if r.right - r.left > 20 and "Dwm" not in k.value and "DWM" not in k.value:
                print("  WINDOW", h, q.value, ascii(t.value[:60]), k.value, (r.left, r.top, r.right, r.bottom), "topmost" if u.GetWindowLongW(h, -20) & 8 else "", "owner", u.GetWindow(h, 4), flush=True)
        return True
    u.EnumWindows(each, 0)


exe = c.install(Path("setup.exe").resolve()); bad = 0; cfg = Path(os.environ["APPDATA"]) / c.IDENT; local = Path(os.environ["LOCALAPPDATA"]) / c.IDENT
line = [l for l in Path("crates/mzlab-desktop/src/selfupdate.rs").read_text(encoding="utf-8").splitlines() if "const DIR" in l][0]
who = Path(r"C:\watch\who.txt"); who.parent.mkdir(exist_ok=True)
for n in range(int(sys.argv[1])):
    for x in (cfg, local):                                   # a cold start, as the first one after an install
        shutil.rmtree(x, ignore_errors=True)
    d = cfg / line.split('"')[1]; prev = d / "prev" / "mzlab-prev.exe"; prev.parent.mkdir(parents=True, exist_ok=True); prev.write_bytes(exe.read_bytes())
    (d / "trial.json").write_text(json.dumps({"from": "1.4.0", "to": "9.9.9", "unit": str(exe), "backup": str(prev), "quit": False}))
    who.unlink(missing_ok=True); h = c.holder(exe, 1, 400)
    w = subprocess.Popen([str(prev), "--selfupdate-watch", str(d)], stdin=subprocess.PIPE); w.stdin.close()
    p = subprocess.Popen([str(Path("fixed.exe").resolve()), "/P", "/UPDATE", "/R"]); t = time.time(); seen = []; app = None
    while time.time() - t < 125 and (app is None or time.time() - app < 30):
        time.sleep(0.5)
        if app is None:
            if time.time() - t > 55 and "mzlab.exe" in subprocess.run(["tasklist", "/FI", "IMAGENAME eq mzlab.exe", "/NH"], capture_output=True, text=True).stdout:
                app = time.time()
            else:
                continue
        box = [x for x in dialogs(p.pid) if x[1] == "mzLab Setup"]      # the window of the installer itself has a space more
        if not box:
            now = ("no message",)
        else:
            r = box[0][2]; top = u.GetAncestor(u.WindowFromPoint(W.POINT((r[0] + r[2]) // 2, r[3] - 20)), 2)
            now = ("ON TOP" if top == box[0][0] else f"COVERED by {top}", "topmost" if box[0][3] else "not topmost", "active" if u.GetForegroundWindow() == box[0][0] else "not active")
        if not seen or seen[-1][1] != now:
            seen.append((round(time.time() - app, 1), now))
    ok = bool(seen) and seen[-1][1][0] == "ON TOP"; bad += not ok
    print(f"MESSAGE {n + 1}: {'ok' if ok else 'BAD'} app after {app and round(app - t)} s {seen}", flush=True)
    if not ok:
        everything(); print("  ", [l for l in who.read_text(errors="replace").splitlines() if "MARK" in l], "installer", p.pid, p.poll(), flush=True)
    for x in (p, h, w):
        x.kill(); x.wait()
    subprocess.run(["taskkill", "/F", "/T", "/IM", "mzlab.exe"], capture_output=True); time.sleep(3)
print(f"MESSAGES bad: {bad}", flush=True)
