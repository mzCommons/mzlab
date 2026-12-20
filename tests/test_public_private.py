"""What stays out of the public repo (docs/agenti/public-private.md): no new study files, no personal paths, no internal words.
Files that already exist are listed in tools/public_private_base.txt and tolerated; that list can only shrink."""
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BASE = ROOT / "tools" / "public_private_base.txt"
# New files here are studies, plans or evaluations: they go to the private repo (mzlab-dati/strategia/).
PRIVATE_DIRS = ("docs/studies/", "docs/strategy/", "docs/legal/", "docs/funding/", "docs/competitors/", "docs/preprint/")
# A personal path, or a word that names the owner's machines and accounts.
PERSONAL = re.compile(r"/Users/[A-Za-z0-9_.-]+|/Volumes/[A-Za-z]|/home/(?!user/|runner/)[a-z][a-z0-9_-]+/|federicocristaudo|Il mio Drive|Crippo")
SKIP = ("vendor/", "tools/ketcher-npm.json", "Cargo.lock", "tests/golden/", "tests/test_public_private.py", "tools/public_private_base.txt")


def tracked():
    out = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, capture_output=True, check=True).stdout.decode()
    return [p for p in out.split("\0") if p]


def base():
    """(tolerated study-folder files, tolerated files with a personal path)."""
    studies, text = set(), set()
    for line in BASE.read_text(encoding="utf-8").splitlines():
        kind, _, path = line.partition(" ")
        if kind == "study":
            studies.add(path)
        elif kind == "text":
            text.add(path)
    return studies, text


def new_private_files(files, tolerated):
    return [f for f in files if f.startswith(PRIVATE_DIRS) and f not in tolerated]


def personal_hits(files, tolerated, read):
    bad = []
    for f in files:
        if f in tolerated or any(s in f for s in SKIP):
            continue
        body = read(f)
        if body is not None and PERSONAL.search(body):
            bad.append(f)
    return bad


def read_text(f):
    try:
        return (ROOT / f).read_text(encoding="utf-8")
    except (UnicodeDecodeError, OSError):
        return None


def test_no_new_study_or_strategy_file_in_the_public_repo():
    studies, _ = base()
    bad = new_private_files(tracked(), studies)
    assert not bad, f"{bad}: studies and plans go to the private repo (docs/agenti/public-private.md)"


def test_no_personal_path_or_name_in_the_public_repo():
    _, text = base()
    bad = personal_hits(tracked(), text, read_text)
    assert not bad, f"{bad}: personal path or name; use an environment variable or a placeholder (docs/agenti/public-private.md)"


def test_the_check_catches_a_new_study_and_a_personal_path():
    assert new_private_files(["docs/studies/NEW.md", "docs/manual/a.md"], set()) == ["docs/studies/NEW.md"]
    assert new_private_files(["docs/studies/OLD.md"], {"docs/studies/OLD.md"}) == []
    files = {"a.py": 'p = "/Users/someone/data"', "b.py": 'p = "/Volumes/Disk/x"', "c.py": "ok", "d.py": 'p = "/home/runner/work"'}
    assert personal_hits(list(files), set(), files.get) == ["a.py", "b.py"]

