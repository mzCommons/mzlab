"""Trial only: the update as the app starts it (/P /UPDATE /R), with the program file locked for good and the watcher of the old version on guard; a picture of the screen goes into the log."""
import base64, json, os, subprocess, sys, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "crates/mzlab-desktop/tests"))
import installer_check as c  # noqa: E402

exe = c.install(Path("setup.exe").resolve()); d = Path(os.environ["APPDATA"]) / c.IDENT / "selfupdate"
found = [p for p in (Path(os.environ["APPDATA"]) / c.IDENT).rglob("*")] if (Path(os.environ["APPDATA"]) / c.IDENT).exists() else []
name = [l for l in (Path("crates/mzlab-desktop/src/selfupdate.rs").read_text(encoding="utf-8")).splitlines() if "const DIR" in l]
print("folder:", name, flush=True)
d = Path(os.environ["APPDATA"]) / c.IDENT / name[0].split('"')[1]
prev = d / "prev" / "mzlab-prev.exe"; prev.parent.mkdir(parents=True, exist_ok=True); prev.write_bytes(exe.read_bytes())
(d / "trial.json").write_text(json.dumps({"from": "1.4.0", "to": "9.9.9", "unit": str(exe), "backup": str(prev), "quit": False}))
was = exe.read_bytes(); h = c.holder(exe, 1, 400)
w = subprocess.Popen([str(prev), "--selfupdate-watch", str(d)], stdin=subprocess.PIPE); w.stdin.close()      # the app has closed
t = time.time(); p = subprocess.Popen([str(Path("fixed.exe").resolve()), "/P", "/UPDATE", "/R"])


def running():
    return subprocess.run(["tasklist", "/FI", "IMAGENAME eq mzlab.exe", "/NH"], capture_output=True, text=True).stdout.count("mzlab.exe")


def shot(n):
    f = Path(f"shot{n}.jpg").resolve()
    subprocess.run(["powershell", "-NoProfile", "-Command", "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $i=New-Object System.Drawing.Bitmap $b.Width,$b.Height; "
                    f"[System.Drawing.Graphics]::FromImage($i).CopyFromScreen(0,0,0,0,$i.Size); $i.Save('{f}',[System.Drawing.Imaging.ImageFormat]::Jpeg)"], check=False)
    text = base64.b64encode(f.read_bytes()).decode()
    for i in range(0, len(text), 900):
        print(f"SHOT{n} {text[i:i + 900]}")
    print(f"SHOT{n} end", flush=True)


def windows(when):
    import ctypes as C
    from ctypes import wintypes as W
    u = C.windll.user32
    @C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
    def each(h, _):
        if u.IsWindowVisible(h):
            t, k, r, pid = C.create_unicode_buffer(200), C.create_unicode_buffer(100), W.RECT(), W.DWORD()
            u.GetWindowTextW(h, t, 200); u.GetClassNameW(h, k, 100); u.GetWindowRect(h, C.byref(r)); u.GetWindowThreadProcessId(h, C.byref(pid))
            print("WINDOW", when, pid.value, repr(t.value[:80]), k.value, (r.left, r.top, r.right, r.bottom), "topmost" if u.GetWindowLongW(h, -20) & 8 else "", flush=True)
        return True
    u.EnumWindows(each, 0)
    who = Path(r"C:\watch\who.txt")
    print([l for l in who.read_text(errors="replace").splitlines() if "MARK" in l] if who.exists() else "no who", "installer pid", p.pid, flush=True)


time.sleep(12); shot(1)
while time.time() - t < 150 and not running():
    time.sleep(1)
print(f"mzLab runs again after {time.time() - t:.0f} s: {running()}", flush=True)
time.sleep(3); windows("+3 s"); time.sleep(22); windows("+25 s"); shot(2)
print("installer still shows its message:", p.poll() is None, "| the watcher:", w.poll(), "| program unchanged:", exe.read_bytes() == was, "| holder alive:", h.poll() is None, flush=True)
print((d / "watch.log").read_text(errors="replace") if (d / "watch.log").exists() else "no watch.log", "| files:", [x.name for x in d.iterdir()], flush=True)
print("who.txt:", Path(r"C:\watch\who.txt").read_text(errors="replace")[:1500] if Path(r"C:\watch\who.txt").exists() else "none", flush=True)
for x in (p, h):
    x.kill()
subprocess.run(["taskkill", "/F", "/T", "/IM", "mzlab.exe"])
