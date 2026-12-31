"""The `# covers:` header lines of tests_e2e/e2e*.py (read by tools/verifica.py for --changed): the reader finds them, every prefix matches a tracked file."""
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import verifica  # noqa: E402
import verifica_aree  # noqa: E402

TRACKED = [f for f in subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True).stdout.split("\n") if f]


def test_the_reader_finds_the_declared_lines(tmp_path, monkeypatch):
    (tmp_path / "e2e_a.py").write_text('"""doc"""\n# covers: mzlab/web/a.js, tools/b\n# covers: x/\nimport os\n', encoding="utf-8")
    (tmp_path / "e2e_b.py").write_text("# nothing here\n", encoding="utf-8")
    monkeypatch.setattr(verifica_aree, "E2E", tmp_path)
    assert verifica.covers() == [("mzlab/web/a.js", "e2e_a"), ("tools/b", "e2e_a"), ("x/", "e2e_a")]


def test_a_changed_file_selects_the_tests_that_declare_it(monkeypatch):
    monkeypatch.setattr(verifica_aree, "covers", lambda: [("mzlab/web/a", "e2e_a"), ("mzlab/web/a", "e2e_b")])
    assert verifica.changed_tests({"mzlab/web/a.js"})[0] == {"e2e_a", "e2e_b", "e2e3"}
    assert verifica.changed_tests({"mzlab/web/other.js"})[0] is None            # core: all of them
    assert verifica.changed_tests({"tools/build_site.py"})[0] == {"-"}           # NO_E2E: none


def test_a_changed_helper_selects_the_tests_that_import_it(tmp_path, monkeypatch):
    for name, text in {"lib": "import lib_page\n", "lib_page": "", "lib_rows": "", "lib_table": "from lib_rows import row\n",
                       "e2e_a": "from lib import *\nfrom lib_rows import row\n", "e2e_b": "    from lib_table import table\n", "e2e_c": "from lib import *\n"}.items():
        (tmp_path / f"{name}.py").write_text(text, encoding="utf-8")
    monkeypatch.setattr(verifica_aree, "E2E", tmp_path)
    assert verifica.changed_tests({"tests_e2e/lib_rows.py"})[0] == {"e2e_a", "e2e_b"}
    assert verifica.changed_tests({"tests_e2e/lib_table.py"})[0] == {"e2e_b"}
    assert verifica.changed_tests({"tests_e2e/lib_page.py"})[0] is None      # `lib` uses it: all of them


def test_the_guided_flow_runs_on_its_own_files():
    """#10223 changed the settings of the guided Flow and a helper of its test, and the test ran only in the night."""
    for f in ("flow/lazy/flow-button-tp.js", "tests_e2e/lib_flow_reactions.py"):
        assert "e2e_flow_button" in verifica.changed_tests({f})[0], f


def test_a_browser_test_names_its_files_or_says_why_it_runs_only_at_night():
    """A test with no `# covers:` line never runs on a pull request: the defect it catches is on main before the night finds it (#10288)."""
    import ci_e2e_cambiati as ci
    named = {n for _, n in verifica.covers()} | set(verifica.SMOKE) | set(verifica.SMOKE_CHROMIUM_LINUX)
    silent = [f.stem for f in sorted(verifica_aree.E2E.glob("e2e*.py")) if f.stem not in named and not ci.needs(f.stem) & ci.ELSEWHERE
              and not any(line.startswith("# night only: ") for line in f.read_text(encoding="utf-8").split("\n")[:40])]
    assert not silent, f"add `# covers: <files>` or `# night only: <why>` in the first 40 lines of {silent}"


def test_every_declared_prefix_matches_a_tracked_file():
    table = verifica.covers()
    assert len(table) > 100
    dead = sorted({f"{n}: {p}" for p, n in table if not any(f.startswith(p) for f in TRACKED)})
    assert not dead, "prefixes in `# covers:` that match no tracked file: " + "; ".join(dead)
    dead_no = [p for p in verifica.NO_E2E if not any(f.startswith(p) for f in TRACKED)]
    assert not dead_no, f"NO_E2E prefixes that match no tracked file: {dead_no}"
