"""The recent files of the desktop app in the system's own list (recent_os.rs): what a mistake there would do to the person's other programs."""
import re
from pathlib import Path

DESK = Path(__file__).resolve().parent.parent / "crates/mzlab-desktop/src"
OS = (DESK / "recent_os.rs").read_text(encoding="utf-8")


def test_clearing_touches_only_this_app():
    calls = re.findall(r"SHAddToRecentDocs\(([^;]*)\);?", re.sub(r"//.*", "", OS))
    assert calls and all("Some(" in c and "None" not in c for c in calls), "with no path Windows empties the recent files of every program"
    assert "RemoveAllDestinations" in OS and "clearRecentDocuments" in OS


def test_portable_mode_leaves_the_system_list_alone():
    cmd = (DESK / "recent_cmd.rs").read_text(encoding="utf-8")
    gate = cmd.split("fn in_system(", 1)[1].split("\n}\n", 1)[0]
    assert "portable::active().is_none()" in gate
    used = [line for line in cmd.splitlines() if re.search(r"recent_os::(note|clear)", line)]
    assert len(used) == 2 and all("in_system(" in line for line in used), used
