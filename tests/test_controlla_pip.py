"""tools/controlla_pip.py: release workflows install Python packages only through the hashed files of `LOCKED`."""
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import controlla_pip as c  # noqa: E402


def test_repo_release_jobs_are_pinned():
    assert c.unpinned() == []
    names = [f.name for f in c.release_workflows(ROOT / ".github" / "workflows")]
    assert "release.yml" in names and "desktop.yml" in names


@pytest.mark.parametrize("name,wanted", [("tools/requirements-ci.txt", {"numpy", "playwright"}), ("tools/requirements-libraries.txt", {"rdkit"})])
def test_hashed_file_pins_every_package(name, wanted):
    assert name in c.LOCKED
    lines = (ROOT / name).read_text().splitlines()
    pkgs = [ln for ln in lines if ln and not ln.startswith((" ", "#"))]
    assert pkgs and all("==" in p and p.endswith("\\") for p in pkgs)
    assert {p.split("==")[0] for p in pkgs} >= wanted


def test_only_a_locked_file_alone_is_accepted(tmp_path):
    wf = tmp_path / ".github" / "workflows"
    wf.mkdir(parents=True)
    bad = ["-r tools/requirements-libraries.txt extra", "-r tools/requirements-libraries.txt2", "-r other.txt"]
    (wf / "release.yml").write_text("".join(f"      - run: pip install --require-hashes {b}\n" for b in [*bad, "-r tools/requirements-libraries.txt"]))
    assert len(c.unpinned(tmp_path)) == len(bad)


def test_called_workflow_is_checked(tmp_path):
    wf = tmp_path / ".github" / "workflows"
    wf.mkdir(parents=True)
    (wf / "release.yml").write_text("jobs:\n  a:\n    uses: ./.github/workflows/b.yml\n  c:\n    steps:\n      - run: python -m pip install --require-hashes -r tools/requirements-ci.txt && echo ok\n")
    (wf / "b.yml").write_text("jobs:\n  b:\n    steps:\n      - run: python -m pip install numpy\n")
    (wf / "test.yml").write_text("      - run: pip install pytest\n")
    assert [x.replace("\\", "/") for x in c.unpinned(tmp_path)] == [".github/workflows/b.yml:4: pip install numpy"]  # Windows paths
