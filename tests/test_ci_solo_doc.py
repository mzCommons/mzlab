"""tools/ci_solo_doc.py: only a pull request whose files are ALL documents gets the reduced checks of test.yml; any other file, even one, or no file, does not."""
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import ci_solo_doc as ci  # noqa: E402

DOCS = [".claude/CLAUDE.md", "CHANGELOG.md", "docs/agenti/ci-fast.md", "docs/studies/ottimizza/x.md", ".claude/settings.json", ".claude/agents/finder.md"]
OTHER = ["tools/x.py", "tests/test_x.py", "docs/schemi/tools-1.json", "docs/agenti/mappa.png", "docs/agenti/ci-fast.md.py", "docs/../tools/x.md", "x/CLAUDE.md",
         "tools/lab/fixtures/a.md", "crates/mzlab-x/README.md", "mzlab/web/index.html", ".github/workflows/test.yml",
         "docs", ".claudeX/a.md", "Cargo.toml", "mzlab/web/lang/en.js", "doc/a.md"]


def test_only_documents_is_solo():
    assert ci.solo(DOCS) and ci.solo(["CLAUDE.md"])


def test_no_file_is_not_solo():
    assert not ci.solo([])


@pytest.mark.parametrize("other", OTHER)
def test_one_file_outside_the_list_is_not_solo(other):
    assert not ci.solo(DOCS + [other])
    assert not ci.solo([other])


def test_the_selection_names_existing_tests():
    for t in ci.PYTEST:
        assert (ROOT / "tests" / f"{t}.py").exists(), t


def test_pytest_selection(capsys):
    assert ci.main(["--pytest"]) == 0
    assert "tests/test_versione.py" in capsys.readouterr().out


def git(repo, *a):
    return subprocess.run(["git", "-C", str(repo), "-c", "user.email=t@t", "-c", "user.name=t", *a], check=True, capture_output=True, encoding="utf-8").stdout


def _repo(tmp_path, monkeypatch, files):
    git(tmp_path, "init", "-q")
    (tmp_path / "a.txt").write_text("x")
    git(tmp_path, "add", "-A")
    git(tmp_path, "commit", "-qm", "base")
    base = git(tmp_path, "rev-parse", "HEAD").strip()
    for f in files:
        (tmp_path / f).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / f).write_text("y")
    git(tmp_path, "add", "-A")
    git(tmp_path, "commit", "-qm", "change")
    monkeypatch.chdir(tmp_path)
    return base


def test_main_writes_solo_and_kind_only_for_documents(tmp_path, monkeypatch):
    out = tmp_path / "out"
    monkeypatch.setenv("GITHUB_OUTPUT", str(out))
    repo = tmp_path / "r"
    repo.mkdir()
    base = _repo(repo, monkeypatch, ["CLAUDE.md", "docs/agenti/a.md"])
    assert ci.main([base]) == 0
    assert out.read_text() == "solo=true\nkind=doc\n"


def test_a_python_file_with_documents_is_not_solo(tmp_path, monkeypatch):
    out = tmp_path / "out"
    monkeypatch.setenv("GITHUB_OUTPUT", str(out))
    repo = tmp_path / "r"
    repo.mkdir()
    base = _repo(repo, monkeypatch, ["CLAUDE.md", "tools/x.py"])
    assert ci.main([base]) == 0
    assert not out.exists()


def test_main_never_reduces_without_a_base(tmp_path, monkeypatch):
    out = tmp_path / "out"
    monkeypatch.setenv("GITHUB_OUTPUT", str(out))
    monkeypatch.chdir(tmp_path)
    assert ci.main([]) == 0
    assert ci.main(["not-a-sha"]) == 0
    assert not out.exists()


def test_agent_settings_have_exact_paths():
    for path in (".coderabbit.yaml", ".github/copilot-instructions.md"):
        assert ci.solo(DOCS + [path])
        assert not ci.solo([path, "mzlab/web/explore.js"])
    for path in (".coderabbit.yaml.bak", "tools/rabbit.py", "sub/.coderabbit.yaml"):
        assert not ci.solo([path])


def review_enabled(settings):
    assert isinstance(settings, dict)
    reviews = settings.get("reviews", {})
    assert isinstance(reviews, dict)
    auto = reviews.get("auto_review", {})
    assert isinstance(auto, dict)
    enabled = auto.get("enabled", True)
    assert isinstance(enabled, bool)
    return enabled


def test_review_settings_defaults():
    assert review_enabled({"language": "en-US"})
    assert review_enabled({"reviews": {"auto_review": {"drafts": False}}})
    assert not review_enabled({"reviews": {"auto_review": {"enabled": False}}})
    with pytest.raises(AssertionError):
        review_enabled({"reviews": {"auto_review": {"enabled": "false"}}})


def test_review_settings_parse_when_present():
    import yaml
    path = ROOT / ".coderabbit.yaml"
    if path.exists():
        settings = yaml.safe_load(path.read_text(encoding="utf-8"))
        review_enabled(settings)
