"""Path filters of the `changes` jobs of rust.yml and sito-rust.yml and of the `plan` job of desktop.yml, derived from the code so a file a check depends on can never leave it out.
`python3 tools/ci_inputs.py rust BASE HEAD` prints `rust=` and `core=`, `... jobs BASE HEAD` prints `feat=`, `... site BASE HEAD` prints `run=`, `... shim BASE HEAD` prints `shim=`,
`... mac BASE HEAD` prints `mac_tests=` (true|false);
the workflows append the lines to $GITHUB_OUTPUT. `jobs`, the desktop exception of `site` and `shim` narrow a pull request only: any other event prints true (main and the night run everything).
A git failure or any error prints every flag true (the check runs). The diff uses --no-renames, so a moved file counts at its old and its new path.
Rust inputs: the crates, lockfile, toolchain, vendor, cargo config, a few tools, the files the crates embed (include_str!/include_bytes!/include!) and every repository path a crate source
names in a string literal (tests/golden, tests/dati, tests/data, mzlab/web, docs/schemi, tools/...). `core` is the same for the crates that rust-core tests only.
`feat` is the same for mzlab-feat with the crates it depends on (the job `rust`): a change no such crate can see skips the job.
Shim (the page against the native engine): on a pull request only when the app's own crate, desktop.yml or a page script its tests read by name changed.
Site inputs: the crates (they become .wasm; the native sources of the desktop app do not: no crate depends on it and the site steps read none of them), the web interface and its data, the tools the sito-wasm-* and sito-e2e steps call (read from sito-rust.yml, then their imports and script
calls), tools/moduli/, the toolchain files, docs/schemi/ (build_site.py copies it) and the same crate inputs."""
import os
import re
import subprocess
import sys
from functools import cache
from pathlib import Path

import ci_pytest_aree as aree

ROOT = Path(__file__).resolve().parents[1]
CORE_CRATES = ("mzlab-core", "mzlab-lettori", "mzlab-lib", "mzlab-mol", "mzlab-rawsynth")
BUILD_INPUTS = r"Cargo\.|rust-toolchain\.toml$|crates/vendor/|\.cargo/"
RUST_STATIC = re.compile(
    r"(crates/|" + BUILD_INPUTS + r"|\.github/workflows/rust\.yml$|deny\.toml$"
    r"|tools/(controlla_rust|ci_binari_test|ci_tests_ran|ci_cargo_mtime|ci_cache_fresca|ci_inputs|ci_pytest_aree|feat_mirato)\.py$|tools/clippy_base\.json$)"
)
CORE_STATIC = re.compile(
    r"(crates/(" + "|".join(c.replace("-", r"\-") for c in CORE_CRATES) + r")/|" + BUILD_INPUTS + r"|\.github/workflows/rust\.yml$"
    r"|tools/(ci_binari_test|ci_tests_ran|ci_cargo_mtime|ci_inputs|ci_pytest_aree)\.py$)"
)
# the workspace crates `cargo test -p mzlab-feat` is built from (tests/test_ci_inputs.py compares them with the manifests)
FEAT_CRATES = ("mzlab-feat", "mzlab-core", "mzlab-lib", "mzlab-mol", "mzlab-picchi", "mzlab-rawsynth")
# the app is a leaf of the workspace: its native sources reach only the jobs that build it. Its manifest, tauri.conf.json, DESKTOP_MIN, shim/ and prepare.py are read by the site tools and stay site inputs
DESKTOP_NATIVE = aree.DESKTOP_NATIVE
SHIM_STATIC = re.compile(r"(crates/mzlab-desktop/|tools/ci_inputs\.py$|\.github/workflows/desktop\.yml$)")
SITE_STATIC = re.compile(
    r"(crates/|" + BUILD_INPUTS + r"|mzlab/(?!proxy/)|flow/|TP_Mine/|tests_e2e/|tests/golden/|tools/moduli/|tools/ci_cargo/cargo$|docs/schemi/|\.github/workflows/sito-rust\.yml$)"
)
LITERAL = re.compile(r'"((?:[^"\\\n]|\\.)*)"')
TRAILING = ").,;:'"  # punctuation that follows a path in a message
SCRIPT = re.compile(r"\b([\w-]+\.(?:py|sh))\b")


def tops() -> list[str]:
    """Top-level folders a crate can name by path (everything but the crates themselves and build output)."""
    skip = {"crates", "target", "site", "node_modules", "graphify-out"}
    return sorted(p.name for p in ROOT.iterdir() if p.is_dir() and not p.name.startswith(".") and p.name not in skip)


def literal_paths(text: str, names: list[str]) -> set[str]:
    """Repository paths named in the string literals of a Rust source, cut where a `{}` placeholder starts. A path inside another crate's folder (`mzlab-feat/tests/x`) is not one;
    `../tests/x` (one level up) is the crate's own folder, `../../tests/x` and `tests/x` are the repository's."""
    rx = re.compile(r"((?:\.\./)*)(" + "|".join(map(re.escape, names)) + r")/([^\s\"{}\\]*)")
    out = set()
    for lit in LITERAL.findall(text):
        for m in rx.finditer(lit):
            before = lit[: m.start()]
            if re.search(r"[\w-]/$", before) or re.search(r"[\w-]$", before) or m.group(1).count("../") == 1:
                continue
            out.add(m.group(2) + "/" + m.group(3).rstrip(TRAILING))
    return out


@cache
def crate_inputs(crates: tuple[str, ...] = ()) -> tuple[frozenset[str], frozenset[str]]:
    """(embedded files, path prefixes read from string literals) of the given crates (every crate by default: an empty tuple)."""
    names = tops()
    embedded: set[str] = set()
    reads: set[str] = set()
    for c in crates or [p.parent.name for p in sorted((ROOT / "crates").glob("*/Cargo.toml"))]:
        embedded |= aree.embedded(f"crates/{c}")
        for rs in (ROOT / "crates" / c).rglob("*.rs"):
            reads |= literal_paths(aree.read(rs), names)
    return frozenset(embedded), frozenset(reads)


def crates_reading(files: list[str]) -> set[str]:
    """Folder names of the crates that embed or read one of these files (what ci_crates_toccati.py adds to the crates whose own folder changed)."""
    out = set()
    for c in (p.parent.name for p in sorted((ROOT / "crates").glob("*/Cargo.toml"))):
        emb, reads = crate_inputs((c,))
        if any(hits(f, emb, reads) for f in files):
            out.add(c)
    return out


def hits(f: str, embedded: frozenset[str], reads: frozenset[str]) -> bool:
    return f in embedded or any(f.startswith(p) for p in reads if p)


def tool_closure() -> set[str]:
    """Every tools/ file the sito-rust.yml steps run, with the tools they import or call (transitively)."""
    wf = aree.read(ROOT / ".github/workflows/sito-rust.yml")
    todo = set(re.findall(r"tools/([\w.-]+\.(?:py|sh))", wf))
    todo |= {f"{m}.py" for m in re.findall(r"\bimport (\w+)", wf) if (ROOT / "tools" / f"{m}.py").is_file()}
    seen: set[str] = set()
    while todo:
        n = todo.pop()
        if n in seen or not (ROOT / "tools" / n).is_file():
            continue
        seen.add(n)
        text = aree.read(ROOT / "tools" / n)
        todo |= {f"{m}.py" for m in re.findall(r"^\s*(?:from|import)\s+(\w+)", text, re.M)}
        todo |= set(SCRIPT.findall(text))
    return {f"tools/{n}" for n in seen}


def rust_flags(files: list[str]) -> dict[str, str]:
    emb, reads = crate_inputs()
    core_emb, core_reads = crate_inputs(CORE_CRATES)
    rust = any(RUST_STATIC.match(f) or hits(f, emb, reads) for f in files)
    core = any(CORE_STATIC.match(f) or hits(f, core_emb, core_reads) for f in files)
    return {"rust": str(rust).lower(), "core": str(core).lower()}


def crates_static(crates: tuple[str, ...]) -> re.Pattern:
    """The static part of a filter narrowed to some crates: their folders, the build inputs, rust.yml and the tools its test jobs run."""
    return re.compile(
        r"(crates/(" + "|".join(map(re.escape, crates)) + r")/|" + BUILD_INPUTS + r"|\.github/workflows/rust\.yml$|deny\.toml$"
        r"|tools/(ci_binari_test|ci_tests_ran|ci_cargo_mtime|ci_cache_fresca|ci_inputs|ci_pytest_aree)\.py$)"
    )


def job_flags(files: list[str], pr: bool) -> dict[str, str]:
    """`feat`: the job `rust` (tests of mzlab-feat) runs on a pull request when the diff reaches its crates, and always outside one."""
    emb, reads = crate_inputs(FEAT_CRATES)
    static = crates_static(FEAT_CRATES)
    feat = not pr or any(static.match(f) or hits(f, emb, reads) for f in files)
    return {"feat": str(feat).lower()}


def reaches(files: list[str], packages: tuple[str, ...], test: str) -> bool:
    """Can the diff change what these packages build, or the test itself with the node script beside it (tests/test_x.py, tests/x_node.js)?"""
    crates = tuple(sorted(aree.closure(set(packages)) or ()))
    if not crates:
        return True
    emb, reads = crate_inputs(crates)
    static = crates_static(crates)
    own = {test, re.sub(r"test_(\w+)\.py$", r"\1_node.js", test)}
    return any(f in own or static.match(f) or hits(f, emb, reads) for f in files)


def site_flags(files: list[str], pr: bool = False) -> dict[str, str]:
    emb, reads = crate_inputs()
    tools = tool_closure()
    native = DESKTOP_NATIVE if pr else None
    run = any(not (native and native.match(f)) and (SITE_STATIC.match(f) or f in tools or hits(f, emb, reads)) for f in files)
    return {"run": str(run).lower()}


@cache
def shim_scripts() -> frozenset[str]:
    """The page scripts whose objects the desktop browser tests read by name (`TICPROV.scan()` -> the file with `TICPROV =`): a change there can break those tests, or what they show."""
    names = {n for t in (ROOT / "crates/mzlab-desktop/tests").glob("*.py") for n in re.findall(r"\b([A-Z][A-Z0-9_]{3,})\.[a-zA-Z]", aree.read(t))}
    made = re.compile(r"(?:\b(?:W|window)\.|^(?:const|let|var) )(?:" + "|".join(sorted(names)) + r")\s*=(?!=)", re.M)
    return frozenset(p.relative_to(ROOT).as_posix() for d in ("mzlab/web", "flow", "TP_Mine") for p in (ROOT / d).rglob("*.js") if "vendor" not in p.parts and made.search(aree.read(p)))


def shim_flags(files: list[str], pr: bool) -> dict[str, str]:
    """The page against the native engine: on a pull request only when the app itself or a page script its tests read changed; main (app-main.yml), the night and `app-gate` of pages.yml try everything else."""
    return {"shim": str(not pr or any(SHIM_STATIC.match(f) or f in shim_scripts() for f in files)).lower()}


MAC_FILES = re.compile(r"(crates/mzlab-chem/|\.github/workflows/desktop\.yml$|crates/mzlab-desktop/(Info\.plist$|tauri\.macos\.conf\.json$|.*_mac[^/]*\.rs$))")
MAC_LINE = re.compile(r"^[-+](?![-+]{2} ).*(macos|objc2)", re.M)


def mac_flags(files: list[str], pr: bool, app_diff: str) -> dict[str, str]:
    """The Rust tests of the app and of the chemistry on macOS: on a pull request only when Mac code changed, by its file or by a changed line of the app that names `macos` or `objc2`
    (`app_diff`). They were seen on main only, and #10305 turned it red. Elsewhere false: the macOS build of main and of the night runs the same tests."""
    return {"mac_tests": str(pr and (any(MAC_FILES.match(f) for f in files) or bool(MAC_LINE.search(app_diff)))).lower()}


def app_diff(base: str, head: str) -> str:
    """The changed lines of the app's Rust sources and manifest."""
    return subprocess.run(["git", "diff", "-U0", "--no-renames", base, head, "--", "crates/mzlab-desktop/*.rs", "crates/mzlab-desktop/Cargo.toml"],
                          check=True, capture_output=True, encoding="utf-8", errors="replace").stdout


def changed(base: str, head: str) -> list[str]:
    out = subprocess.run(["git", "diff", "--name-only", "--no-renames", "-z", base, head], check=True, capture_output=True, encoding="utf-8").stdout
    return [f for f in out.split("\0") if f]


def main(argv: list[str]) -> int:
    kind = argv[0] if argv else ""
    flags = {"rust": {"rust": "true", "core": "true"}, "jobs": {"feat": "true"}, "site": {"run": "true"}, "shim": {"shim": "true"}, "mac": {"mac_tests": "true"}}.get(kind)
    if flags is None:
        print("usage: ci_inputs.py rust|jobs|site|shim|mac BASE HEAD", file=sys.stderr)
        return 2
    pr = os.environ.get("GITHUB_EVENT_NAME") == "pull_request"
    try:
        files = changed(argv[1], argv[2])
        flags = rust_flags(files) if kind == "rust" else mac_flags(files, pr, app_diff(argv[1], argv[2])) if kind == "mac" else {"jobs": job_flags, "site": site_flags, "shim": shim_flags}[kind](files, pr)
    except (subprocess.CalledProcessError, OSError, IndexError) as e:
        print(f"ci_inputs: {e!r}; every check runs", file=sys.stderr)
    for k, v in flags.items():
        print(f"{k}={v}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
