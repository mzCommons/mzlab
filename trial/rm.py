"""Trial only: the question the installer of Tauri asks before it writes (Restart Manager: who has mzlab.exe open?), with the names it never shows.
rm.py look: start the program, then ask for 12 s and write every answer. rm.py shut: start the program, ask once and close them all by force, as the installer does."""
import ctypes as C, faulthandler, subprocess, sys, time
from ctypes import wintypes as W
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "crates/mzlab-desktop/tests"))
import installer_check as c  # noqa: E402

R = C.WinDLL("rstrtmgr")
KIND = {0: "unknown", 1: "main window", 2: "other window", 3: "SERVICE", 4: "explorer", 5: "console", 1000: "CRITICAL"}


class Info(C.Structure):
    _fields_ = [("pid", W.DWORD), ("start", W.FILETIME), ("app", W.WCHAR * 256), ("service", W.WCHAR * 64), ("kind", C.c_int), ("status", W.ULONG), ("session", W.DWORD), ("restart", W.BOOL)]


def ask(exe, shut=False):
    h, key = W.DWORD(), C.create_unicode_buffer(33)
    R.RmStartSession(C.byref(h), 0, key)
    try:
        R.RmRegisterResources(h, 1, (W.LPCWSTR * 1)(str(exe)), 0, None, 0, None)
        need, n, why, arr = W.UINT(), W.UINT(64), W.DWORD(), (Info * 64)()
        code = R.RmGetList(h, C.byref(need), C.byref(n), arr, C.byref(why))
        got = [(i.pid, i.app, i.service, KIND.get(i.kind, i.kind), f"session {i.session}") for i in arr[:n.value]]
        if shut and need.value:
            print("closes", got, flush=True)
            print("RmShutdown:", R.RmShutdown(h, 1, None), flush=True)
        return code, why.value, got
    finally:
        R.RmEndSession(h)


faulthandler.dump_traceback_later(100, exit=True)
tmp = Path(r"C:\watch"); exe = Path((tmp / "exe.txt").read_text())
bad = c.start("start", exe, tmp / "Full scan 1.mzML", tmp / "home", tmp / "report.json", 60)[1]
t, old, seen = time.time(), None, set()
if sys.argv[1] == "shut":
    print("ANSWER", ask(exe, True))
else:
    while time.time() - t < 12 or (old and old[2] and time.time() - t < 60):
        now = ask(exe)
        if now != old:
            print(f"ANSWER after {time.time() - t:.2f} s: {now}", flush=True)
            for pid in {p[0] for p in now[2]} - seen:
                print(subprocess.run(["tasklist", "/SVC", "/FO", "LIST", "/FI", f"PID eq {pid}"], capture_output=True, text=True).stdout, flush=True); seen.add(pid)
            old = now
        time.sleep(0.03)
raise SystemExit(1 if bad else 0)
