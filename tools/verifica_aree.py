"""Which browser tests `verifica.py --changed` (and the CI job e2e-cambiati) runs for a set of changed files: each tests_e2e/e2e*.py declares what it covers
in a header line `# covers: <prefix>, <prefix>`; this module reads those lines. verifica.py re-exports `changed_tests`."""
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
E2E = ROOT / "tests_e2e"

# --changed: which e2e cover which files. Each browser test declares its own areas in a header line `# covers: <prefix>, <prefix>` of
# tests_e2e/e2e*.py (a prefix is a file, a folder or a name stem); a new test edits only its own file. A changed file that matches no
# prefix (the core: explore.js, index.html, app.py, ...) means "all of them". Documents and the NO_E2E prefixes: no e2e.
NO_E2E = ("tools/build_site.py", "tools/controlla_i18n.py", "tools/genera_", "tools/metriche", "tools/prova_hr.py", "tests/", "tools/bench/speed_study.py",
          "tools/speed_synthetic.py", "tools/rawsynth_msconvert.py", "tools/raw_layout_check.py", "tools/tamper_guard.py", "tools/reference_diff.py",
          "tools/pr_")
COVERS = re.compile(r"(?:^|\s)# covers: *(.+?) *$", re.M)


def covers() -> list[tuple[str, str]]:
    """(prefix, e2e name) for every `# covers:` line in the first 40 lines of the tests_e2e/e2e*.py scripts."""
    out = []
    for f in sorted(E2E.glob("e2e*.py")):
        head = "\n".join(f.read_text(encoding="utf-8").split("\n", 40)[:40])
        out += [(p.strip(), f.stem) for m in COVERS.finditer(head) for p in m.group(1).split(",") if p.strip()]
    # the app style sheet is split by area (app-<area>.css, tests/test_css_areas.py): a test that covers app.css covers all its parts
    parts = [p.relative_to(ROOT).as_posix() for p in sorted((ROOT / "mzlab" / "web").glob("app-*.css"))]
    return out + [(part, n) for pre, n in out if pre == "mzlab/web/app.css" for part in parts]

DOCS = (".md", ".txt", "LICENSE", ".github/", ".gitignore", ".gitattributes", "pyproject.toml")


def users(helper: str) -> set[str]:
    """The tests_e2e scripts that import a helper (`lib_flow_files`), also through another helper; `lib` among them means all of them."""
    scripts = {f.stem: f.read_text(encoding="utf-8") for f in E2E.glob("*.py")}
    found, new = set(), {helper}
    while new:
        wanted = re.compile(r"^\s*(?:from|import) +(?:" + "|".join(map(re.escape, sorted(new))) + r")\b", re.M)
        new = {n for n, text in scripts.items() if n not in found and n != helper and wanted.search(text)}
        found |= new
    return found


def named_tests(files: set[str]) -> tuple[set[str], list[str]]:
    """(the e2e the files name: every changed tests_e2e/e2e*.py, every e2e that imports a changed tests_e2e/lib_*.py and every e2e whose `# covers:` matches a changed file; the changed files that are core, sorted).
    A core file is a shared e2e helper or a file no prefix covers: it cannot say which tests it needs, the others still can."""
    tests: set[str] = set()
    core: list[str] = []
    table = covers()
    for f in sorted(files):
        if f in {".coderabbit.yaml", "tools/rabbit.py", "tools/pr_queue.py", "tools/agent_merge.py"} or f.endswith(DOCS) or any(f.startswith(d) for d in DOCS if d.endswith("/")):
            continue
        if f.startswith("tests_e2e/"):
            n = Path(f).stem
            if n in ("lib", "lib_hr", "synth"):
                core.append(f)
            elif n.startswith("e2e"):
                tests.add(n)
            elif n.startswith("lib_"):      # a helper of some tests: those tests, or all of them when `lib` itself uses it
                by = users(n)
                if "lib" in by: core.append(f)
                else: tests |= {u for u in by if u.startswith("e2e")}
            continue
        hit = {n for pre, n in table if f.startswith(pre)}
        if not hit and not f.startswith(NO_E2E):
            core.append(f)
        tests |= hit
    return tests, core


def changed_tests(files: set[str] | None = None) -> tuple[set[str] | None, str]:
    """E2E to run for the files changed against origin/main (committed or not; a release/* branch: the files of the push): (names, explanation); None = all; {"-"} = none."""
    import agent_checkpoint  # lazy: only this function needs tools/ on the path
    def git(*a):
        p = subprocess.run(["git", *a], cwd=ROOT, capture_output=True, text=True)
        return p.stdout.split("\n") if p.returncode == 0 else []
    if files is None:
        files = {f for f in git("diff", "--name-only", agent_checkpoint.base_ref(ROOT) + "...HEAD") + [l[3:] for l in git("status", "--porcelain")] if f.strip()}
    if not files:
        return {"-"}, "no file changed against origin/main: no e2e"
    tests, core = named_tests(files)
    if core:
        return None, f"{core[0]} is a shared helper: all e2e" if core[0].startswith("tests_e2e/") else f"{core[0]} is core: all e2e"
    if not tests:
        return {"-"}, "only docs or files without e2e: no e2e"
    return tests | ({"e2e3"} if any(f.startswith("mzlab/") for f in files) else set()), "e2e: " + ", ".join(sorted(tests))
