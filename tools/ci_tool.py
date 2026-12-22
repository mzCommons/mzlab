"""Installs a CI tool (wasm-bindgen, cargo-machete, tauri-cli) from its pinned release binary into ~/.cargo/bin:  python3 tools/ci_tool.py <tool> [--version X].
The one script of every workflow, so no job compiles a tool from source (70-300 s each). The SHA-256 of each archive is pinned in tools/ci_tools.json; a wrong hash is an error,
never a fallback. A version or platform with no pinned archive falls back to `cargo install` with a warning (tests/test_ci_tool.py fails on a Cargo.lock bump without new hashes).
wasm-bindgen takes the version of Cargo.lock; the other two need --version. Nothing is done when the right version is already installed (a cache hit)."""
import argparse
import hashlib
import io
import json
import platform
import re
import subprocess
import sys
import tarfile
import time
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PINS = ROOT / "tools" / "ci_tools.json"
CRATE = {"wasm-bindgen": "wasm-bindgen-cli", "cargo-machete": "cargo-machete", "tauri-cli": "tauri-cli"}
VERSION_CMD = {"wasm-bindgen": ["wasm-bindgen", "--version"], "cargo-machete": ["cargo-machete", "--version"], "tauri-cli": ["cargo", "tauri", "--version"]}


def platform_key() -> str:
    arch = {"x86_64": "x86_64", "amd64": "x86_64", "arm64": "aarch64", "aarch64": "aarch64"}.get(platform.machine().lower(), platform.machine().lower())
    os_ = {"linux": "linux", "darwin": "macos", "win32": "windows"}.get(sys.platform, sys.platform)
    return f"{os_}-{arch}"


def lock_version(crate: str) -> str:
    m = re.search(rf'name = "{crate}"\nversion = "([^"]+)"', (ROOT / "Cargo.lock").read_text(encoding="utf-8"))
    return m.group(1) if m else ""


def installed(tool: str, version: str) -> bool:
    try:
        out = subprocess.run(VERSION_CMD[tool], capture_output=True, text=True, timeout=60).stdout
    except (OSError, subprocess.SubprocessError):
        return False
    return re.search(rf"(?<![\d.]){re.escape(version)}(?![\d.])", out) is not None


WAITS = (0, 3, 10, 30, 60)      # seconds before each try: a 502 of the release server lasts longer than three tries in a row


def fetch(url: str, sha: str) -> bytes:
    last = None
    for wait in WAITS:
        time.sleep(wait)
        try:
            with urllib.request.urlopen(url, timeout=120) as r:
                data = r.read()
            break
        except OSError as e:
            last = e
    else:
        raise SystemExit(f"::error::{url} could not be downloaded: {last}")
    got = hashlib.sha256(data).hexdigest()
    if got != sha:
        raise SystemExit(f"::error::SHA-256 mismatch for {url}: got {got}, expected {sha}")
    return data


def extract(data: bytes, url: str, member: str, dest: Path) -> None:
    """Writes the one file named `member` (any folder of the archive) to `dest`."""
    if url.endswith(".zip"):
        with zipfile.ZipFile(io.BytesIO(data)) as z:
            name = next(n for n in z.namelist() if Path(n).name == member)
            body = z.read(name)
    else:
        with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as t:
            info = next(m for m in t.getmembers() if m.isfile() and Path(m.name).name == member)
            body = t.extractfile(info).read()
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(body)
    dest.chmod(0o755)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("tool", choices=sorted(CRATE))
    ap.add_argument("--version", help="needed for cargo-machete and tauri-cli (wasm-bindgen: the version of Cargo.lock)")
    a = ap.parse_args()
    version = a.version or (lock_version("wasm-bindgen") if a.tool == "wasm-bindgen" else "")
    if not version:
        ap.error("--version is required")
    if installed(a.tool, version):
        print(f"{a.tool} {version} already installed")
        return 0
    pins = json.loads(PINS.read_text(encoding="utf-8")).get(a.tool, {}).get(version, {})
    # Windows on ARM runs the x64 build of a tool (emulated), so the x64 pin serves it too; a cargo install there would take minutes
    pin = pins.get(platform_key()) or (pins.get("windows-x86_64") if platform_key() == "windows-aarch64" else None)
    if not pin:
        print(f"::warning::no pinned {a.tool} {version} binary for {platform_key()}: compiling it with cargo install")
        r = subprocess.run(["cargo", "install", CRATE[a.tool], "--version", f"={version}", "--locked", "--force"])
        return r.returncode
    exe = ".exe" if sys.platform == "win32" else ""
    member = pin["member"] + exe
    dest = Path.home() / ".cargo" / "bin" / member
    extract(fetch(pin["url"], pin["sha256"]), pin["url"], member, dest)
    print(f"{a.tool} {version} installed from the pinned release ({pin['sha256'][:12]})")
    return 0 if installed(a.tool, version) else (print(f"::error::{a.tool} {version} does not run after the install") or 1)


if __name__ == "__main__":
    raise SystemExit(main())
