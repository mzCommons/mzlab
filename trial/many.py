"""Trial only: the message of an update that gives up, many times: is it on top of the program that was opened again? many.py ROUNDS"""
import ctypes as C, os, subprocess, sys, time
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


exe = c.install(Path("setup.exe").resolve()); bad = 0
for n in range(int(sys.argv[1])):
    h = c.holder(exe, 1, 300)
    p = subprocess.Popen([str(Path("fixed.exe").resolve()), "/P", "/UPDATE", "/R"]); t = time.time(); seen = []
    while time.time() - t < 45:
        time.sleep(1)
        box = [d for d in dialogs(p.pid) if d[4]]          # the message has an owner: the installer's window
        app = "mzlab.exe" in subprocess.run(["tasklist", "/FI", "IMAGENAME eq mzlab.exe", "/NH"], capture_output=True, text=True).stdout
        if box:
            r = box[0][2]; top = u.GetAncestor(u.WindowFromPoint(W.POINT((r[0] + r[2]) // 2, r[3] - 20)), 2)
            seen.append((round(time.time() - t), "ON TOP" if top == box[0][0] else f"COVERED by {top}", "topmost" if box[0][3] else "not topmost", "app" if app else "no app"))
            if len(seen) > 14:
                break
    short = [s for i, s in enumerate(seen) if i == 0 or s[1:] != seen[i - 1][1:]]
    ok = bool(seen) and seen[-1][1] == "ON TOP"; bad += not ok
    print(f"MESSAGE {n + 1}: {'ok' if ok else 'BAD'} {short} {[] if seen else dialogs(p.pid)}", flush=True)
    for x in (p, h):
        x.kill(); x.wait()
    subprocess.run(["taskkill", "/F", "/T", "/IM", "mzlab.exe"], capture_output=True); time.sleep(3)
print(f"MESSAGES bad: {bad}", flush=True)
