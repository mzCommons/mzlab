"""Trial only: one phase of a round, one step of the workflow each, so that GitHub itself shows where a machine stands still. phase.py NAME"""
import faulthandler, os, sys, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "crates/mzlab-desktop/tests"))
import installer_check as c  # noqa: E402

faulthandler.dump_traceback_later(100, exit=True)
name, tmp = sys.argv[1], Path(r"C:\watch"); home = tmp / "home"; home.mkdir(parents=True, exist_ok=True)
lr, report, exe, setup = tmp / "Full scan 1.mzML", tmp / "report.json", tmp / "exe.txt", Path("fixed.exe" if Path("fixed.exe").exists() else "setup.exe").resolve()
(tmp / "beat").write_text(name)
t, bad = time.time(), []
if name == "prepare":
    c.write_lr(lr); c.raw_owner(c.FOREIGN)
elif name == "install":
    exe.write_text(str(c.install(setup, str(Path(os.environ["LOCALAPPDATA"]) / "Chosen" / "mzLab"))))
elif name == "again":
    exe.write_text(str(c.install(setup)))
elif name == "start":
    bad = c.start("start", Path(exe.read_text()), lr, home, report, 60)[1]
elif name == "click":
    bad = c.double_click(lr, home, report, 60)
elif name == "uninstall":
    c.uninstall(Path(exe.read_text())); c.forget_folder()
who = tmp / "who.txt"
if who.exists():
    print("HELD at", name, "\n" + who.read_text(errors="replace"), flush=True); who.unlink()
print(name, f"{time.time() - t:.1f} s", bad or "ok", flush=True)
raise SystemExit(1 if bad else 0)
