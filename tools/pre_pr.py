#!/usr/bin/env python3
"""Checks to run before opening a PR, in the order of the CI, stopping at the first failure (about 3 minutes, plus clippy when `crates/` changed).

    python3 tools/pre_pr.py            # locally: all the steps; in the cloud (no browser, CLAUDE_CODE_REMOTE or no Playwright): same as --fast
    python3 tools/pre_pr.py --ui     # local presentation edits only: guards and targeted Chromium, otherwise the usual round
    python3 tools/pre_pr.py --full   # all the steps even in the cloud
    python3 tools/pre_pr.py --no-e2e  # skip `verifica.py --changed` (the e2e of the changed files)
    python3 tools/pre_pr.py --fast     # only the cheap checks (about 2 minutes, never clippy or e2e): adds the CSP hash and prints which e2e would run

When the diff against origin/main touches only documents (the list of tools/ci_solo_doc.py) it runs just code map, size limits, the documents' tests and prints «solo documenti».
Steps: code map, size limits, i18n, JS syntax (only when `mzlab/web/` differs from origin/main), generated globals, tsc, the quick tests (tools/ci_quick_tests.py: the pytest files that need no Rust
build, the ones most red pull requests fail; a red found here costs a minute, in the CI a whole round), Rust format, clippy and machete (only when the Rust paths of the CI differ from origin/main), e2e of the changed files.
Every step prints its name before it starts, so a long one is never silent. Exit 0 = green; with --fast (also the cloud default) the e2e and clippy are not run and the output says the CI will run them. With --full, e2e skipped for lack of a browser give exit 2.
Merge `origin/main` first (`git merge origin/main`): the checks compare with the files as the merge leaves them.
On a release/* branch the changed files (claim check included) are those of the new push (agent_checkpoint.base_ref).
"""
from __future__ import annotations

import importlib.util
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PY = sys.executable
sys.path.insert(0, str(ROOT / "tools"))
import agent_checkpoint  # noqa: E402
import ci_solo_doc  # noqa: E402
import verifica_aree  # noqa: E402


# the paths that switch on the Rust jobs in .github/workflows/rust.yml
RUST = ["crates/", "Cargo.*", "rust-toolchain.toml", ".cargo/", "tools/controlla_rust.py", "tools/clippy_base.json"]
JS_SYNTAX = [PY, "-c", "import sys; sys.path.insert(0, 'tools'); import verifica as v; v.LOG.mkdir(parents=True, exist_ok=True); r = []; v.js_syntax(r); "
             "print(r[0][3]); sys.exit(r[0][1] == 'FAIL')"]


def changed(*prefixes: str) -> bool:
    """True when something under a `prefisso` differs from the base (committed, staged or not); True too when the base is unknown (better a check too many)."""
    r = subprocess.run(["git", "diff", "--name-only", agent_checkpoint.base_ref(ROOT), "--", *prefixes], cwd=ROOT, capture_output=True, text=True)
    return r.returncode != 0 or bool(r.stdout.strip())


# the variables that tell git which repository to use: a hook run from a worktree sets GIT_DIR, and a `git init` of a test then re-initialises the real one (GIT-BARE-FLIP)
GIT_LOCATION = ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_PREFIX", "GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_NAMESPACE")


def clean_env() -> dict[str, str]:
    """The environment of the steps, without the git location variables."""
    return {k: v for k, v in os.environ.items() if k not in GIT_LOCATION}


def bare_flag() -> str:
    """The `core.bare` of the shared config ('' when unset), read with a clean environment."""
    r = subprocess.run(["git", "config", "--get", "core.bare"], cwd=ROOT, capture_output=True, text=True, env=clean_env())
    return r.stdout.strip()


def in_cloud() -> bool:
    """True in a cloud container or wherever Playwright is missing: there the e2e cannot run and the CI does them."""
    return os.environ.get("CLAUDE_CODE_REMOTE") == "true" or importlib.util.find_spec("playwright") is None


def files_cambiati() -> list[str]:
    """Paths that differ from the base (committed, staged, unstaged or untracked); empty when the base is unknown."""
    d = subprocess.run(["git", "diff", "--name-only", "--no-renames", agent_checkpoint.base_ref(ROOT)], cwd=ROOT, capture_output=True, text=True)
    u = subprocess.run(["git", "ls-files", "--others", "--exclude-standard"], cwd=ROOT, capture_output=True, text=True)
    return [f for f in (d.stdout + u.stdout).split("\n") if f] if d.returncode == 0 else []


CHANGELOG = [PY, "tools/changelog_fragment.py", "--check"]


def doc_only_steps() -> list[tuple[str, list[str]]]:
    """The checks a documents-only diff needs."""
    p = [("code map", [PY, "tools/indice.py", "--verify"]), ("size limits", [PY, "tools/controlla.py"]),
         ("paths in the docs", [PY, "tools/check_link_docs.py"]), ("step lines", [PY, "tools/controlla_passi.py"]),
         ("changelog entry", CHANGELOG),
         ("document tests (pytest)", [PY, "tools/ci_quick_tests.py", "--run", "--docs"])]
    return p


# prints the e2e that `verifica.py --changed` would run, without running them
SELECTION_E2E = [PY, "-c", "import sys; sys.path.insert(0, 'tools'); import verifica as v; sel, why = v.changed_tests(); print(why)"]


# Most web JS is also scientific or shared runtime code. Add presentation
# modules deliberately. A new JS module does not qualify just by location.
UI_JS = {"panel-menu.js", "panel-reveal.js", "toolbar-groups.js", "tooltip.js",
         "menu-sotto.js", "lista-file-menu.js", "spectrum-list.js", "icons-modi.js"}
UI_GUARDS = ["tests/test_" + name + ".py" for name in (
    "comandi", "app_wasm_guard", "css_areas", "i18n", "import_e2e", "csp_hash", "controlla_tsc", "tipi_noany")]


def ui_path(name: str) -> bool:
    path = Path(name)
    if ".." in path.parts or path.as_posix() != name:
        return False
    if path.parent == Path("tests_e2e"):
        return path.stem.startswith("e2e") and path.suffix == ".py"
    if path.parent == Path("mzlab/web"):
        return path.name in UI_JS or (path.suffix in {".css", ".html"} and path.name not in {"index.html", "app.css"})
    return name.startswith("mzlab/web/lang/") and path.suffix in {".js", ".json"}


def ui_selection(args: list[str]) -> list[str]:
    """Compare the branch plus local edits, including both sides of renames.
    A moving main must neither widen the selection nor mask a mixed change."""
    if args != ["--ui"] or os.environ.get("CI") or os.environ.get("GITHUB_ACTIONS"):
        return []

    def git(*args: str) -> str:
        return subprocess.check_output(["git", *args], cwd=ROOT, text=True)

    try:
        base = git("merge-base", agent_checkpoint.base_ref(ROOT), "HEAD").strip()
        # A local revert must not hide a committed or staged core change.
        tracked = "".join(git("diff", "--name-only", "--no-renames", "-z", *refs, "--")
                          for refs in ((base, "HEAD"), ("--cached", "HEAD"), ()))
        other = git("ls-files", "--others", "--exclude-standard", "-z")
    except (subprocess.CalledProcessError, UnicodeError):
        return []
    files = set((tracked + other).split("\0")) - {""}
    if not files or not all(ui_path(f) and (ROOT / f).is_file() for f in files):
        return []
    tests, _ = verifica_aree.changed_tests(files)
    return sorted(tests) if tests and "-" not in tests else []


def steps(con_e2e: bool, veloce: bool = False, ui: list[str] | None = None) -> list[tuple[str, list[str]]]:
    p = [
        ("code map", [PY, "tools/indice.py", "--verify"]),
        ("size limits", [PY, "tools/controlla.py"]),
        ("paths in the docs", [PY, "tools/check_link_docs.py"]), ("step lines", [PY, "tools/controlla_passi.py"]),
        ("changelog entry", CHANGELOG),
        ("languages (i18n)", [PY, "tools/controlla_i18n.py"]),
        ("caps of the .wasm modules against the base", [PY, "tools/moduli.py", "--verify", "--base", "origin/main"]),
        ("entries of the .wasm cap log", [PY, "tools/wasm_caps_log.py", "--verify"]),
    ]
    if ui or (shutil.which("node") and changed("mzlab/web/")):
        p.append(("JS syntax (javascript job)", JS_SYNTAX))
    p += [
        ("type globals", [PY, "tools/tipi/genera_globali.py", "--verify"]),
        ("tsc", [PY, "tools/tipi/controlla_tsc.py"]),
    ]
    if (ROOT / "tools" / "check_import.py").exists():
        p.append(("e2e imports", [PY, "tools/check_import.py"]))
    if ui:
        p += [("UI guards", [PY, "-m", "pytest", "-q", "-rs", *UI_GUARDS]),
              ("hash CSP", [PY, "tools/csp_hash.py", "--check"]),
              ("UI Chromium", [PY, "tools/verifica.py", "--browser", "chromium", "--only", ",".join(ui), "--show-ok"])]
        return p
    p.append(("quick tests (pytest, no Rust build)", [PY, "tools/ci_quick_tests.py", "--run"]))
    if shutil.which("cargo") and changed("crates/vendor/opentfraw/"):  # the crate is out of the workspace: no CI job runs its own tests
        p.append(("opentfraw lib tests", ["cargo", "test", "-q", "--manifest-path", "crates/vendor/opentfraw/Cargo.toml", "--lib"]))
    if veloce:
        p.append(("hash CSP", [PY, "tools/csp_hash.py", "--check"]))
        if changed(*RUST):
            p.append(("cargo fmt against the base", [PY, "tools/controlla_rust.py", "--only-fmt"]))
        p.append(("e2e that would run", SELECTION_E2E))
        return p
    if changed(*RUST):
        p += [("fmt and clippy against the base", [PY, "tools/controlla_rust.py"])]
        if shutil.which("cargo-machete"):
            p.append(("unused dependencies (cargo machete)", ["cargo", "machete"]))
    if con_e2e:
        p.append(("e2e of the changed files", [PY, "tools/verifica.py", "--changed"]))
    return p


def chromium_complete(expected: list[str], output: str) -> bool:
    """Require a positive --show-ok result per script, even when the runner exits zero."""
    passed = {parts[2] for line in output.splitlines()
              if len(parts := line.split()) >= 3 and parts[:2] == ["-", "OK"]}
    return bool(expected) and passed.issuperset(expected)


def main() -> int:
    print('Verify branch, head and ownership against [HANDOFF]. Coordinator triage: python3 tools/pr_digest.py', flush=True)
    info = agent_checkpoint.snapshot()
    agent_checkpoint.record(info, "started")
    skipped = False
    bare = bare_flag()
    veloce = "--fast" in sys.argv or (in_cloud() and "--full" not in sys.argv)
    ui = ui_selection(sys.argv[1:])
    if "--ui" in sys.argv:
        print("UI Chromium: " + ", ".join(ui) if ui else "UI shortcut unavailable, using normal checks")
    solo_doc = not ui and ci_solo_doc.solo(files_cambiati())
    if solo_doc:
        print("solo documenti: only the checks the documents need")
    listing = doc_only_steps() if solo_doc else steps("--no-e2e" not in sys.argv and not veloce, veloce, ui)
    for i, (name, cmd) in enumerate(listing, 1):
        print(f"...  [{i}/{len(listing)}] {name}", flush=True)
        t0 = time.time()
        r = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, encoding="utf-8", errors="replace", env=clean_env())
        dt = time.time() - t0
        if bare_flag() != bare:
            print(f"FAIL {name}: core.bare changed from '{bare}' to '{bare_flag()}' during the step. Repair it with: git config core.bare {bare or 'false'}")
            agent_checkpoint.record(info, "core.bare changed " + name)
            return 1
        if r.returncode:
            print(f"FAIL {name} ({dt:.0f} s): {' '.join(cmd)}")
            print((r.stdout + r.stderr)[-3000:])
            agent_checkpoint.record(info, "failed " + name)
            return 1
        if name == "UI guards" and any(line.startswith("SKIPPED") for line in r.stdout.splitlines()):
            print(r.stdout[-1500:])
            agent_checkpoint.record(info, "skipped UI guards")
            return 2
        if name == "UI Chromium" and not chromium_complete(ui, r.stdout):
            print(r.stdout[-1500:])
            skipped = True
        elif "verifica.py" in " ".join(cmd) and "SKIP e2e" in r.stdout:
            skipped = True
            print(f"SKIP {name} ({dt:.0f} s)")
        else:
            print(f"ok   {name} ({dt:.0f} s)" + (f": {r.stdout.strip()[:300]}" if veloce and "e2e" in name else ""), flush=True)
    if agent_checkpoint.snapshot() != info:
        agent_checkpoint.record(info, "checkout changed")
        print("Checkout changed during checks. Verify the current worktree and rerun.")
        return 1
    if skipped:
        agent_checkpoint.record(info, "skipped e2e")
        print("E2E SKIPPED: no browser, or a script did not run its checks (see the SKIP lines; in CI a SKIP outside tools/skip_ammessi.txt fails) (the other steps are green, but this is NOT \"all green\").")
        return 2
    if ui:
        print("UI guards and selected Chromium tests passed. Full quick tests remain in CI.")
        agent_checkpoint.record(info, "passed selected checks")
        return 0
    if veloce and not solo_doc:
        print("All green (fast round): clippy and e2e were not run, the CI runs them.")
    agent_checkpoint.record(info, "passed fast" if veloce else "passed selected checks")
    print("Check the live PR head and review status before admission.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
