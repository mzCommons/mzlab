"""Cargo helpers shared by the tests that drive the Rust binaries and .wasm: `run` reports the stderr of a failed command, `build` / `cli` / `example` / `build_example` build once per machine
(several xdist workers may ask at the same time) or, when MZLAB_PREBUILT names the folder of the `prebuilt` jobs of test.yml (tools/ci_prebuilt.py), install the file that CI already built;
without the variable, or for a build that folder does not list, cargo runs exactly as before. `wasm_module` gives a .wasm build its own copy (see there)."""
import filecmp
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
from ci_prebuilt import WASM, canon, directory, manifest, outputs  # noqa: E402
from flock_util import lock_exclusive  # noqa: E402

_manifest: dict[str, str] | None = None
_cli_copy: Path | None = None   # the private copy of the release mzlab-cli of this process (`cli_bin`)
_native: set[str] = set()   # native files installed by this process (a .wasm is installed again: other builds of the same crate write the same path)


CI = bool(os.environ.get("GITHUB_ACTIONS") or os.environ.get("CI"))


def tools_missing(*extra):
    """The tools of a wasm leg (cargo, wasm-bindgen, node, plus EXTRA) that are not on PATH."""
    return [x for x in ("cargo", "wasm-bindgen", "node", *extra) if not shutil.which(x)]


def wasm_leg(*extra):
    """`(mark, canary)` of a test file whose wasm leg needs cargo, wasm-bindgen and node (plus EXTRA). The mark skips only a machine without the tools and never in CI, where a missing tool
    must fail; the canary is the test that says so in CI (bind it to a `test_*` name of the module). Use: `pytestmark, test_the_tools_are_there_in_ci = wasm_leg()`. A failed cargo or wasm-bindgen
    run is never turned into a skip: `run` raises."""
    missing = tools_missing(*extra)
    mark = pytest.mark.skipif(bool(missing) and not CI, reason=f"{', '.join(missing)} not available")

    def canary():
        assert not missing or not CI, f"{', '.join(missing)} must be installed in CI: the wasm leg of this file would not run"
    return mark, canary


class CommandError(subprocess.CalledProcessError):
    """A CalledProcessError whose message carries the tail of stdout and stderr (the default one hides both)."""

    def __str__(self):
        tail = lambda s: (s or "")[-4000:]
        return f"{super().__str__()}\n--- stdout ---\n{tail(self.stdout)}\n--- stderr ---\n{tail(self.stderr)}"


def run(*a):
    p = subprocess.run(a, cwd=ROOT, capture_output=True, encoding="utf-8")
    if p.returncode:
        raise CommandError(p.returncode, a, p.stdout, p.stderr)
    return p


def installed(*cargo_args):
    """True when the file of every package of `cargo build ARGS` was installed from MZLAB_PREBUILT; a build that is not listed there is recorded in MZLAB_PREBUILT_MISSES."""
    global _manifest
    d, keys = directory(), canon(["build", *cargo_args])
    if d is None or not keys:
        return False
    if _manifest is None:
        _manifest = manifest(d)
    missing = [k for k in keys if k not in _manifest]
    if missing:
        if os.environ.get("MZLAB_PREBUILT_MISSES"):
            with open(os.environ["MZLAB_PREBUILT_MISSES"], "a", encoding="utf-8") as f:
                f.writelines(f"{k}\n" for k in missing)
        return False
    for k in keys:
        dst = ROOT / outputs(k)[0]
        if k in _native and dst.exists():
            continue
        dst.parent.mkdir(parents=True, exist_ok=True)
        tmp = dst.with_name(f"{dst.name}.{os.getpid()}.tmp")   # replaced atomically: a worker that runs the old file keeps it
        shutil.copyfile(d / _manifest[k], tmp)
        tmp.chmod(0o755)
        os.replace(tmp, dst)
        if not dst.name.endswith(".wasm"):
            _native.add(k)
    return True


def build(*cargo_args, runner=run):
    """`cargo build --release --locked -q ARGS` (ARGS as in the command line), or the prebuilt file. `runner` is the `run` of a test file that has its own."""
    if installed(*cargo_args):
        return None
    return runner("cargo", "build", "--release", "--locked", "-q", *cargo_args)


def _prebuilt_cli() -> Path | None:
    """Run the artifact itself. A concurrent Cargo family build can mirror an older CLI over target/release."""
    if not installed("-p", "mzlab-cli"):
        return None
    folder = directory()
    assert folder is not None and _manifest is not None
    path = folder / _manifest["host|mzlab-cli|||"]
    path.chmod(0o755)  # Downloaded artifacts lose their executable bit.
    return path


def cli_bin() -> Path:
    """The release `mzlab-cli`, built, as a file that no later cargo run rewrites: the path to give to `subprocess`. On macOS cargo deletes target/release/mzlab-cli and copies
    it again at every `cargo build` or `cargo run` of the package, also when nothing changed (it does not hard-link there), so a worker that starts the binary while another
    worker runs cargo finds no file (night of 2026-12-07, three macOS halves). The copy under target/test-bin/ is taken while holding cargo's own lock of target/release
    (no cargo is writing the binary then) and replaced atomically. Windows hard-links (the file is never removed) and CI runs its prebuilt artifact directly: no copy there."""
    global _cli_copy
    src = ROOT / "target/release" / ("mzlab-cli.exe" if os.name == "nt" else "mzlab-cli")
    if (artifact := _prebuilt_cli()) is not None:
        return artifact
    if os.name == "nt":
        if not src.exists():
            build("-p", "mzlab-cli")
        return src
    if _cli_copy is None:
        run("cargo", "build", "--release", "--locked", "-q", "-p", "mzlab-cli")
        dst = ROOT / "target/test-bin/mzlab-cli"
        dst.parent.mkdir(parents=True, exist_ok=True)
        tmp = dst.with_name(f"{dst.name}.{os.getpid()}.tmp")
        with open(ROOT / "target/release/.cargo-lock", "a") as lock:
            lock_exclusive(lock)
            shutil.copyfile(src, tmp)
        tmp.chmod(0o755)
        os.replace(tmp, dst)   # a worker that runs the previous copy (the same bytes) keeps it
        _cli_copy = dst
    return _cli_copy


def cli_argv(*args):
    """The command line of `mzlab-cli ARGS` (release): the installed binary, else `cargo run`."""
    if (artifact := _prebuilt_cli()) is not None:
        return [str(artifact), *args]
    return ["cargo", "run", "--release", "--locked", "-q", "-p", "mzlab-cli", "--", *args]


def example_argv(package, name, *args, features=None):
    """The command line of `cargo run --release -p PACKAGE [--features F] --example NAME -- ARGS`: the installed example, else `cargo run`."""
    sel = ["-p", package, *(["--features", features] if features else []), "--example", name]
    if installed(*sel):
        return [str(ROOT / "target/release/examples" / name), *args]
    return ["cargo", "run", "--release", "--locked", "-q", *sel, "--", *args]


def cli(*args, runner=run):
    return runner(*cli_argv(*args))


def example(package, name, *args, features=None, runner=run):
    return runner(*example_argv(package, name, *args, features=features))


def build_example(package, example):
    """`cargo build --release --locked -p PACKAGE --example EXAMPLE`, serialised across processes by a lock file so that a cold cache is filled by one worker while the others wait."""
    with open(Path(tempfile.gettempdir()) / f"mzlab-cargo-{package}-{example}.lock", "w") as lock:
        lock_exclusive(lock)
        if not installed("-p", package, "--example", example):
            run("cargo", "build", "--release", "--locked", "-q", "-p", package, "--example", example)


def wasm_module(*cargo_args, runner=run) -> Path:
    """The .wasm of `cargo build --target wasm32-unknown-unknown ARGS` (one package) as a copy of its own under target/wasm-variants/, keyed by ARGS.
    Builds of one crate with other features (the reader families, the mzFinder and attributio modules) all write the same target/ path: a worker that read that
    path after its own build could pack the module another worker had just built or installed there. Build and copy run under one lock per target/ path."""
    keys = canon(["build", *cargo_args])
    if len(keys) != 1 or not keys[0].startswith(WASM + "|"):
        raise ValueError(f"wasm_module(): one package built for {WASM} expected, not {cargo_args}")
    src = ROOT / outputs(keys[0])[0]
    dst = ROOT / "target/wasm-variants" / hashlib.sha1(keys[0].encode()).hexdigest()[:12] / src.name
    tag = hashlib.sha1(str(src).encode()).hexdigest()[:12]   # one lock per output file of this checkout
    with open(Path(tempfile.gettempdir()) / f"mzlab-wasm-{tag}.lock", "w") as lock:
        lock_exclusive(lock)
        build(*cargo_args, runner=runner)
        dst.parent.mkdir(parents=True, exist_ok=True)
        if dst.exists() and filecmp.cmp(src, dst, shallow=False):
            return dst                                         # the same build again: the copy stays untouched (on Windows a replace makes a reader of it fail)
        tmp = dst.with_name(f"{dst.name}.{os.getpid()}.tmp")   # replaced atomically: a worker that packs the previous copy keeps it
        shutil.copyfile(src, tmp)
        for left in range(49, -1, -1):
            try:
                os.replace(tmp, dst); break
            except PermissionError:          # Windows: another worker is reading the previous copy right now; it closes it in a moment
                if not left: raise
                time.sleep(0.1)
    return dst


_SCIEX_NODE: dict = {}


def with_sciex(work: Path) -> Path:
    """Builds the `sciex` readers module for Node once (under `work`) and makes every Node child of this test run register it on the engine .wasm (tests/sciex_preload.js):
    the engine has no `.wiff` reader of its own (core feature `wiff-reader` off), the site opens a pair on this module. Returns the package directory."""
    if "dir" not in _SCIEX_NODE or not (_SCIEX_NODE["dir"] / "mzlab_lettori_wasm.js").exists():
        wasm = wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-lettori-wasm", "--no-default-features", "--features", "sciex")
        out = Path(tempfile.mkdtemp(prefix="sciex-node-", dir=work))
        run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(out), str(wasm))
        _SCIEX_NODE["dir"] = out
    os.environ["MZLAB_TEST_SCIEX"] = str(_SCIEX_NODE["dir"])
    preload = f"--require={ROOT / 'tests' / 'sciex_preload.js'}"
    opts = os.environ.get("NODE_OPTIONS", "")
    if preload not in opts:
        os.environ["NODE_OPTIONS"] = f"{opts} {preload}".strip()
    return _SCIEX_NODE["dir"]
