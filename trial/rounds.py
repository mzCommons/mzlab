"""Trial only: one round of the installer check in phases, each one marked before and after. rounds.py SETUP MODE FOLDER; MODE: full, noapp (no start of the program), nouninstall"""
import faulthandler, os, sys, tempfile, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "crates/mzlab-desktop/tests"))
import installer_check as c  # noqa: E402

setup, mode, d = Path(sys.argv[1]).resolve(), sys.argv[2], Path(sys.argv[3])
faulthandler.dump_traceback_later(150, repeat=True)
bad = []


def phase(name, f, *a):
    for when in ("begins", "over"):
        line = f"{time.strftime('%H:%M:%S')} {name} {when}"
        with open(d / "phases", "a", encoding="utf-8") as o:
            print(line, file=o)
            o.flush(); os.fsync(o.fileno())
        print(line, flush=True)
        if when == "begins":
            r = f(*a)
    return r


def app(name, f, *a):
    if mode != "noapp":
        bad.extend(phase(name, f, *a) or [])


with tempfile.TemporaryDirectory(prefix="mzlab-installer-", ignore_cleanup_errors=True) as t:
    tmp = Path(t).resolve(); home = tmp / "home"; home.mkdir()
    lr, report = tmp / "Full scan 1.mzML", tmp / "report.json"
    c.write_lr(lr)
    phase("other owner of .raw", c.raw_owner, c.FOREIGN)
    exe = phase("install", c.install, setup, str(Path(os.environ["LOCALAPPDATA"]) / "Chosen" / "mzLab"))
    app("start and close, old", lambda: c.start("old version", exe, lr, home, report, 60)[1])
    exe = phase("install over it", c.install, setup)
    app("start and close, new", lambda: c.start("new version", exe, lr, home, report, 60)[1])
    app("double click and close", c.double_click, lr, home, report, 60)
    if mode != "nouninstall":
        phase("uninstall", c.uninstall, exe)
        phase("forget the folder", c.forget_folder)
print("round:", bad or "ok")
raise SystemExit(1 if bad else 0)
