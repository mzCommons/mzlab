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
from pathlib import Path

import build_site
import ci_toolchain

ROOT = Path(__file__).resolve().parent.parent
CARGO_WASM = "tools/cargo_wasm.sh"      # the one cargo setup of the site .wasm (RUSTC_BOOTSTRAP); the readers script below uses it too, so one target/ never holds two
ROUTES = ("rotte", "flowcal", "ticfondo", "mobility", "dad", "isofit", "pack", "raw", "rawxic", "rawscan", "rawms2", "rawiso", "rawchecks", "rawcomp", "specpeak", "specions", "filemethod", "methodview", "rolewords", "samplepair", "textread", "reflist", "sequence", "agilentm", "estimate", "figure", "functions", "zip", "search", "cmdfuzzy", "calc", "ion", "cascadefig", "specdeconv")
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
    """The lazy modules `rotte` (statistics, molecules, Data and Flow routes, crates/mzlab-rotte-wasm), `flowcal` (api/curve) and `ticfondo` (api/tic_background) and `mobility` (api/mobility) and `isofit` (the isotope comparison, iso-fit/1) and `pack` (file pack/unpack/verify-pack) and `zip` (file unzip) and `raw` (api/rawinfo) and `rawxic` (api/rawxic) and `rawscan` (api/rawscan) and `rawms2` (api/rawms2) and `rawiso` (api/rawiso) and `rawcomp` (api/rawcomp) and `specpeak` (api/specpeak) and `filemethod` (api/filemethod, file_method/1) and `methodview` (its lc and dad views) and `rolewords` (the samples `model` op with `roles`) and `samplepair` (the samples `pair` op) and `textread` (`api/read`) and `calc` (the calculations of the search box, search/1 with calc) and `cmdfuzzy` (the command part of the search box, cmd-fuzzy/1) and `specdeconv` (spec-deconv/1) and `search` (api/search, search/1) into
    site/static/wasm-feat with their manifest entries; the rest of the manifest is the CI's."""
    mp = ROOT / "site" / "static" / "wasm-feat" / "manifest.json"
    m = json.loads(mp.read_text(encoding="utf-8")) if mp.exists() else {}
    for key in ROUTES:
        mod = mp.parent / key
        run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", str(mod), str(WASM.with_name(f"mzlab_{key}_wasm.wasm"))])
        m[key] = {"js": f"{key}/mzlab_{key}_wasm.js", "wasm": f"{key}/mzlab_{key}_wasm_bg.wasm", "sha256": hashlib.sha256((mod / f"mzlab_{key}_wasm_bg.wasm").read_bytes()).hexdigest()}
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
    run([bash_exe(), CARGO_WASM, "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-wasm", "-p", "mzlab-rotte-wasm", "-p", "mzlab-ticfondo-wasm", "-p", "mzlab-mobility-wasm", "-p", "mzlab-dad-wasm", "-p", "mzlab-isofit-wasm", "-p", "mzlab-pack-wasm", "-p", "mzlab-raw-wasm", "-p", "mzlab-rawxic-wasm", "-p", "mzlab-rawscan-wasm", "-p", "mzlab-rawms2-wasm", "-p", "mzlab-rawiso-wasm", "-p", "mzlab-rawchecks-wasm", "-p", "mzlab-rawcomp-wasm", "-p", "mzlab-specpeak-wasm", "-p", "mzlab-specions-wasm", "-p", "mzlab-filemethod-wasm", "-p", "mzlab-methodview-wasm", "-p", "mzlab-rolewords-wasm", "-p", "mzlab-samplepair-wasm", "-p", "mzlab-textread-wasm", "-p", "mzlab-reflist-wasm", "-p", "mzlab-sequence-wasm", "-p", "mzlab-agilentm-wasm", "-p", "mzlab-estimate-wasm", "-p", "mzlab-figure-wasm", "-p", "mzlab-functions-wasm", "-p", "mzlab-zip-wasm", "-p", "mzlab-search-wasm", "-p", "mzlab-cmdfuzzy-wasm", "-p", "mzlab-calc-wasm", "-p", "mzlab-ion-wasm", "-p", "mzlab-specdeconv-wasm"], build_env("wasm32-unknown-unknown", commit=False))
    # cascadefig enables mzlab-core/cascade-figure, which the engine leaves off for size: a build of its own, like flowcal.
    run([bash_exe(), CARGO_WASM, "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-cascadefig-wasm"], build_env("wasm32-unknown-unknown", commit=False))
    # flowcal enables mzlab-core/statcmp, which the engine and rotte leave off for size.
    run([bash_exe(), CARGO_WASM, "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-flowcal-wasm"], build_env("wasm32-unknown-unknown", commit=False))
    run([sys.executable, "tools/ci_tool.py", "wasm-bindgen"])      # the pinned release binary of the version of Cargo.lock; nothing when it is installed
    run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", "site/static/wasm", str(WASM)])
    add_routes()
    # its own cargo run: built with mzlab-wasm, unified features could change the engine's bytes
    run([bash_exe(), CARGO_WASM, "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-lib-wasm"], {**build_env("wasm32-unknown-unknown", commit=False), "MZLAB_WASM_CDYLIB": "1"})
    run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", "site/static/wasm-lib", str(WASM.with_name("mzlab_lib_wasm.wasm"))])
    # the readers (one .wasm per family of formats) and their manifest: without them a .wiff, .raw or .d asks the page for a file the site does not have
    run([bash_exe(), "tools/build_lettori_wasm.sh", "site/static"], build_env("wasm32-unknown-unknown", commit=False))
    run([sys.executable, "tools/build_site.py", "--build-json"])      # the .wasm is in place now: build.json names its SHA-256
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
