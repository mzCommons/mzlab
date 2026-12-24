"""The desktop app starts no console program of Windows without CREATE_NO_WINDOW: a black window would flash over the app (#7952)."""
import re
from pathlib import Path

SRC = Path(__file__).resolve().parents[1] / "crates" / "mzlab-desktop" / "src"
CONSOLE = {"cmd", "icacls", "net", "powershell", "pwsh", "reg", "sc", "schtasks", "taskkill", "tasklist", "where", "wmic"}


def started(text, at):
    """The argument of the `Command::new(` that opens at `at`: up to its own closing bracket."""
    depth, end = 1, at
    while depth and end < len(text):
        depth += {"(": 1, ")": -1}.get(text[end], 0)
        end += 1
    return text[at:end]


def shown(text):
    """The console programs that `text` starts with no flag in the same statement."""
    out = []
    for m in re.finditer(r"Command::new\(", text):
        names = {n.lower().removesuffix(".exe") for n in re.findall(r'"([^"]+)"', started(text, m.end()))}
        statement = text[m.start():text.find(";", m.start())]
        out += sorted(n for n in names & CONSOLE if "creation_flags" not in statement)
    return out


def test_no_console_window():
    bad = {p.name: s for p in sorted(SRC.rglob("*.rs")) if not p.stem.endswith("_tests") and (s := shown(p.read_text(encoding="utf-8")))}
    assert not bad, f"start these with CREATE_NO_WINDOW (see `console` in selfupdate_procs.rs): {bad}"


def test_the_check_sees_a_start_without_the_flag():
    assert shown('let _ = Command::new("taskkill").args(["/F"]).status();') == ["taskkill"]
    assert shown('Command::new(Path::new(&root).join("System32").join("icacls.exe"))\n    .args(a)\n    .status();') == ["icacls"]
    assert shown('Command::new("tasklist").creation_flags(NO_WINDOW).output();') == []
    assert shown('Command::new("kill").status();') == []
