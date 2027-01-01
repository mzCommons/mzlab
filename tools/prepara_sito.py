"""Builds the site WITHOUT Pyodide and its Rust engine (.wasm) into site/, the page the e2e tests of tests_e2e/lib.py `Run` serve.

    python3 tools/prepara_sito.py

`tools/build_site.py`, then `tools/cargo_wasm.sh build` of mzlab-wasm for wasm32 and `wasm-bindgen` into site/static/wasm (the same two commands the site
tests run when the engine is missing), the library engine mzlab-lib-wasm into site/static/wasm-lib and the reader modules with their manifest into
site/static/wasm-lettori (tools/build_lettori_wasm.sh, the script of pages.yml) as the published site has them. Nothing is done when site/ is newer than its sources; cargo skips what is up to date; the wasm-bindgen version must be the one of Cargo.lock.
"""
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import build_site
import ci_toolchain
import moduli

ROOT = Path(__file__).resolve().parent.parent
CARGO_WASM = "tools/cargo_wasm.sh"      # the one cargo setup of the site .wasm (RUSTC_BOOTSTRAP); the readers script below uses it too, so one target/ never holds two
ROUTES = ("rotte", "flowcal", "spectrum", "pack", "publink", "peptide", "peppanel", "pepsearch", "proteins", "pepdia", "raw", "filemethod", "figure", "search")     # names of tools/moduli
WASM = ROOT / "target" / "wasm32-unknown-unknown" / "release" / "mzlab_wasm.wasm"


def build_env(target: str, commit: bool) -> dict[str, str]:
    """The identity of the build for `option_env!` (`flow::build_agent`): rustc, SHA-256 of Cargo.lock, target and, for a native build, the full commit.
    The .wasm is built WITHOUT the commit: it would change its bytes at every commit (the desktop updater and the cache would download it again);
    the commit of the site is in version.js and static/build.json."""
    env = {"MZLAB_TARGET": target}
    for k, v in (("MZLAB_RUSTC", build_site.rustc_version()), ("MZLAB_CARGO_LOCK_SHA256", build_site.lock_sha256()), ("MZLAB_COMMIT", build_site.git_commit() if commit else None)):
        if v and v != "dev":
            env[k] = v
    return env


def bash_exe() -> str:
    """`bash` on a Windows runner can be C:\\Windows\\System32\\bash.exe, the WSL launcher, which exits 1 without a distribution: use the bash of Git for Windows."""
    if os.name != "nt":
        return "bash"
    git = shutil.which("git")
    near = [Path(git).resolve().parents[i] / "bin" / "bash.exe" for i in (1, 2)] if git else []      # Git\\cmd\\git.exe or Git\\mingw64\\bin\\git.exe
    on_path = [Path(d) / "bash.exe" for d in os.environ.get("PATH", "").split(os.pathsep) if d and "system32" not in d.lower()]
    pf = [Path(os.environ.get(v, "")) / "Git" / "bin" / "bash.exe" for v in ("ProgramFiles", "ProgramW6432")]
    return next((str(c) for c in near + pf + on_path if c.is_file()), "bash")


def run(cmd: list[str], env: dict[str, str] | None = None) -> None:
    subprocess.run(cmd, cwd=ROOT, check=True, env={**os.environ, **env} if env else None)


def start_readers() -> tuple[subprocess.Popen, object]:
    """The readers (one .wasm per family of formats) and their manifest, started beside the engine builds: they have target directories of their own (target/lane/),
    and one after the other the two took 23 minutes of the browser job of a pull request. Their output goes to a file, printed whole by `wait_readers`."""
    log = tempfile.TemporaryFile()
    return subprocess.Popen([bash_exe(), "tools/build_lettori_wasm.sh", "site/static"], cwd=ROOT, env={**os.environ, **build_env("wasm32-unknown-unknown", commit=False)}, stdout=log, stderr=subprocess.STDOUT), log


def wait_readers(started: tuple[subprocess.Popen, object]) -> int:
    proc, log = started
    rc = proc.wait()
    log.seek(0)
    sys.stdout.flush()
    sys.stdout.buffer.write(log.read())
    sys.stdout.flush()
    return rc


def up_to_date() -> bool:
    """site/ and its .wasm exist and nothing they are made from is newer (a site built with mzFinder's Pyodide, as the site tests do, is kept)."""
    out = ROOT / "site" / "static" / "wasm" / "mzlab_wasm_bg.wasm"
    st = ROOT / "site" / "static"
    if not out.exists() or not (ROOT / "site" / "index.html").exists() or not (st / "wasm-lib" / "mzlab_lib_wasm.js").exists() or not (st / "wasm-lettori" / "manifest.json").exists():
        return False
    if not (st / "wasm-feat" / "flowcal" / "mzlab_flowcal_wasm_bg.wasm").is_file():
        return False
    t = out.stat().st_mtime
    sources = [ROOT / "Cargo.lock", *(ROOT / "mzlab" / "web").rglob("*"), *(ROOT / "TP_Mine").rglob("*"), *(ROOT / "flow").rglob("*"), *(ROOT / "crates").rglob("*.rs")]   # TP_Mine and flow/: the mzFinder and Flow scripts that build_site.py copies
    # a test that imports from TP_Mine/tests leaves a fresh __pycache__ there: bytecode is no source of the site
    return all(f.stat().st_mtime <= t for f in sources if f.is_file() and "__pycache__" not in f.parts)


def add_routes() -> None:
    """The lazy modules of ROUTES (the routes of the page the engine does not carry) into site/static/wasm-feat, with a manifest entry for each key of
    their tools/moduli file; the rest of the manifest is the CI's."""
    mp = ROOT / "site" / "static" / "wasm-feat" / "manifest.json"
    m = json.loads(mp.read_text(encoding="utf-8")) if mp.exists() else {}
    data = moduli.load_manifests()
    for name in ROUTES:
        mod = mp.parent / name
        run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", str(mod), str(WASM.with_name(f"mzlab_{name}_wasm.wasm"))])
        entry = {"js": f"{name}/mzlab_{name}_wasm.js", "wasm": f"{name}/mzlab_{name}_wasm_bg.wasm", "sha256": hashlib.sha256((mod / f"mzlab_{name}_wasm_bg.wasm").read_bytes()).hexdigest()}
        m |= dict.fromkeys(data[name]["chiavi"], entry)
    mp.write_text(json.dumps(m, indent=1), encoding="utf-8")


def main() -> int:
    # before the tests that call cargo side by side (tools/verifica.py gives them RUSTUP_AUTO_INSTALL=0): one install, checked
    why = ci_toolchain.ensure()
    if why:
        print(f"Rust toolchain of rust-toolchain.toml is not usable: {why}")
        return 1
    if up_to_date():
        print("site/ is up to date")
        return 0
    if not shutil.which("cargo"):
        print("cargo not found: the e2e tests need the Rust toolchain (rustup show)")
        return 1
    run([sys.executable, "tools/build_site.py"])
    run([sys.executable, "tools/ci_tool.py", "wasm-bindgen"])      # the pinned release binary of the version of Cargo.lock; nothing when it is installed
    readers = start_readers()      # without them a .wiff, .raw or .d asks the page for a file the site does not have
    try:
        build_engine_and_libraries()
    finally:
        rc = wait_readers(readers)      # also after a failed engine build: no cargo is left running
    if rc:
        raise subprocess.CalledProcessError(rc, "tools/build_lettori_wasm.sh")
    run([sys.executable, "tools/build_site.py", "--build-json"])      # the .wasm is in place now: build.json names its SHA-256
    return 0


def build_engine_and_libraries() -> None:
    """The engine, the lazy modules of ROUTES and the library engine, one cargo call after another in target/."""
    run([bash_exe(), CARGO_WASM, "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-wasm", "-p", "mzlab-rotte-wasm", "-p", "mzlab-pack-wasm", "-p", "mzlab-raw-wasm", "-p", "mzlab-filemethod-wasm", "-p", "mzlab-search-wasm", "-p", "mzlab-peptide-wasm", "-p", "mzlab-peppanel-wasm", "-p", "mzlab-pepsearch-wasm", "-p", "mzlab-proteins-wasm", "-p", "mzlab-pepdia-wasm"], build_env("wasm32-unknown-unknown", commit=False))
    # figure and spectrum enable features of mzlab-core the engine leaves off for size (cascade-figure, ms2annot): a build of their own, like flowcal.
    run([bash_exe(), CARGO_WASM, "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-figure-wasm", "-p", "mzlab-spectrum-wasm"], build_env("wasm32-unknown-unknown", commit=False))
    # publink builds mzlab-core at opt-level "z" (tools/cargo_wasm.sh)
    run([bash_exe(), CARGO_WASM, "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-publink-wasm"], build_env("wasm32-unknown-unknown", commit=False))
    # flowcal enables mzlab-core/statcmp, which the engine and rotte leave off for size.
    run([bash_exe(), CARGO_WASM, "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-flowcal-wasm"], build_env("wasm32-unknown-unknown", commit=False))
    run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", "site/static/wasm", str(WASM)])
    add_routes()
    # its own cargo run: built with mzlab-wasm, unified features could change the engine's bytes
    run([bash_exe(), CARGO_WASM, "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-lib-wasm"], {**build_env("wasm32-unknown-unknown", commit=False), "MZLAB_WASM_CDYLIB": "1"})
    run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", "site/static/wasm-lib", str(WASM.with_name("mzlab_lib_wasm.wasm"))])


if __name__ == "__main__":
    raise SystemExit(main())
