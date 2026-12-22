"""tools/layout_move.py on a small invented repository: which references are sure, which need a person, what climbs out of the folder, and what --apply writes."""
import json
import subprocess
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import layout_move as lm

FILES = {
    "wave/js/a.js": 'import x from "../lib/b.js";\nconst up = "../../web/c.js";\n',
    "wave/lib/b.js": "// wave/js/a.js is the caller\n",
    "wave/build.py": 'ROOT = Path(__file__).resolve().parents[1]\nHERE = Path(__file__).resolve().parents[0]\n',
    "tools/build.py": 'src = ROOT / "wave"\nout = ROOT / "static" / "wave"\nid = "wave/1"\ncmd = ["wave", "run"]\nmsg = "db wave"\n',
    "tools/bench.py": 'sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "wave"))\n',
    "crates/one/src/lib.rs": 'include_str!("../../../wave/js/a.js");\nconcat!(env!("CARGO_MANIFEST_DIR"), "/../../wave/js/a.js");\nget("api/wave/js");\njoin("tests/wave/js");\n',
    "docs/map.md": "The folder `wave/` and `wave/js/a.js`, not microwave/js or wave_2/js.\n",
    "CHANGELOG.md": "- moved wave/js/a.js\n",
}


@pytest.fixture
def repo(tmp_path):
    for name, text in FILES.items():
        f = tmp_path / name
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(text, encoding="utf-8")
    for args in (["init", "-q"], ["add", "-A"], ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "commit", "-qm", "x"]):
        subprocess.run(["git", *args], cwd=tmp_path, check=True, capture_output=True)
    return tmp_path


def at(rows):
    return sorted((f, n) for f, n, _ in rows)


def test_only_real_paths_are_sure(repo):
    p = lm.plan("wave", "data/wave", repo)
    assert p["moved_files"] == 3
    assert at(p["sure"]) == [("crates/one/src/lib.rs", 1), ("crates/one/src/lib.rs", 2), ("docs/map.md", 1), ("tools/bench.py", 1), ("tools/build.py", 1), ("wave/lib/b.js", 1)]


def test_format_names_and_commands_are_left_to_a_person(repo):
    p = lm.plan("wave", "data/wave", repo)
    # "static" / "wave" is another folder, "wave/1" a format, "wave" a command; "db wave", api/wave/ and tests/wave/ are not the folder at all
    assert at(p["review"]) == [("docs/map.md", 1), ("tools/build.py", 2), ("tools/build.py", 3), ("tools/build.py", 4)]


def test_lines_that_climb_out_of_the_folder(repo):
    assert at(lm.plan("wave", "data/wave", repo)["climb"]) == [("wave/build.py", 1), ("wave/js/a.js", 2)]
    assert lm.plan("wave", "surf", repo)["climb"] == []      # same depth: a relative path still reaches the root


def test_apply_edits_the_sure_ones_and_moves_the_folder(repo):
    edits = lm.apply("wave", "data/wave", repo)
    assert sum(edits.values()) == 6
    read = lambda n: (repo / n).read_text(encoding="utf-8")
    assert not (repo / "wave").exists() and read("data/wave/lib/b.js") == "// data/wave/js/a.js is the caller\n"
    assert read("crates/one/src/lib.rs").splitlines()[:2] == ['include_str!("../../../data/wave/js/a.js");', 'concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/wave/js/a.js");']
    assert read("tools/build.py") == FILES["tools/build.py"].replace('ROOT / "wave"', 'ROOT / "data/wave"', 1)
    assert read("docs/map.md") == "The folder `wave/` and `data/wave/js/a.js`, not microwave/js or wave_2/js.\n"
    assert read("CHANGELOG.md") == FILES["CHANGELOG.md"]


def test_the_command_line_writes_nothing_without_apply(repo, monkeypatch, capsys):
    monkeypatch.setattr(lm, "ROOT", repo)
    monkeypatch.setattr(lm, "plan", lambda old, new, plan=lm.plan: plan(old, new, repo))
    monkeypatch.setattr(lm, "git", lambda *a, root=repo, git=lm.git: git(*a, root=root))
    assert lm.main(["wave", "data/wave", "--json"]) == 0
    assert json.loads(capsys.readouterr().out)["old"] == "wave" and (repo / "wave").is_dir()
    assert lm.main(["nothing", "x"]) == 2 and lm.main(["wave", "docs"]) == 2
    (repo / "docs/map.md").write_text("edited", encoding="utf-8")
    assert lm.main(["wave", "data/wave", "--apply"]) == 2 and (repo / "wave").is_dir()
