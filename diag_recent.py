import ctypes, os, pathlib, subprocess, sys, tempfile, time, winreg
def reg(root, path, name):
    try:
        with winreg.OpenKey(root, path) as k: return winreg.QueryValueEx(k, name)[0]
    except OSError as e: return f"absent ({e.winerror})"
A = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced"
P = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer"
for root, n in ((winreg.HKEY_CURRENT_USER, "HKCU"), (winreg.HKEY_LOCAL_MACHINE, "HKLM")):
    print(n, "Start_TrackDocs", reg(root, A, "Start_TrackDocs"), "Start_TrackProgs", reg(root, A, "Start_TrackProgs"), "NoRecentDocsHistory", reg(root, P, "NoRecentDocsHistory"))
rec = pathlib.Path(os.environ["APPDATA"], "Microsoft/Windows/Recent")
print("folder", rec, rec.is_dir(), sorted(p.name for p in rec.glob("*"))[:20])
print(subprocess.run(["tasklist"], capture_output=True, text=True).stdout.lower().count("explorer.exe"), "explorer running;", os.environ["USERNAME"])
def add(tag, ext):
    f = pathlib.Path(tempfile.mkdtemp(), f"diag-{tag}{ext}"); f.write_text("x")
    code = f"import ctypes;o=ctypes.windll.ole32;print('com',o.CoInitializeEx(None,2));ctypes.windll.shell32.SHAddToRecentDocs(3,ctypes.c_wchar_p({str(f)!r}));import time;time.sleep(4)"
    t = time.time(); print(subprocess.run([sys.executable, "-c", code], capture_output=True, text=True))
    while time.time() - t < 45:
        if (rec / (f.name + ".lnk")).exists(): print(tag, "link after", round(time.time() - t, 1), "s"); return
        time.sleep(0.5)
    print(tag, "NO link in 45 s", sorted(p.name for p in rec.glob("*"))[:20])
add("txt", ".txt"); add("mzml", ".mzML")
with winreg.CreateKey(winreg.HKEY_CURRENT_USER, A) as k: winreg.SetValueEx(k, "Start_TrackDocs", 0, winreg.REG_DWORD, 1)
add("after-on", ".mzML")
