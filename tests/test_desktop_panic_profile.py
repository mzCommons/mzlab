"""The desktop app unwinds on a panic, so that the web view library can catch the exceptions of macOS (crates/mzlab-desktop/src/panic_exit.rs);
the other builds abort, the packages of Linux and Windows too."""
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def test_only_the_desktop_app_unwinds():
    p = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["profile"]
    assert p["desktop"]["panic"] == "unwind" and p["release"]["panic"] == "abort"


def test_the_packages_of_linux_and_windows_carry_no_unwinding():
    flow = (ROOT / ".github/workflows/desktop.yml").read_text(encoding="utf-8")
    step = flow[flow.index("- name: Installer\n"):]
    assert "CARGO_PROFILE_DESKTOP_PANIC: ${{ runner.os == 'macOS' && 'unwind' || 'abort' }}" in step[:step.index("run: cargo tauri build")]


def test_a_panic_of_our_code_still_ends_the_app():
    main = (ROOT / "crates/mzlab-desktop/src/main.rs").read_text(encoding="utf-8")
    body = main[main.index("\nfn main() {"):]
    assert body.index("panic_exit::install()") < body.index("dispatch_env()")


def test_the_closing_app_never_waits_on_the_shared_threads():
    """On macOS an answer to the page waits for the main thread: a main thread that waits for those same threads never ends."""
    quit_rs = (ROOT / "crates/mzlab-desktop/src/selfupdate_quit.rs").read_text(encoding="utf-8")
    assert "async_runtime::block_on" not in quit_rs and "pending::any(d)" in quit_rs
