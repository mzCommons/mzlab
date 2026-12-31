"""One file per cap change (tools/wasm_caps_log.py): the entry files are well formed, the log renders them, and folding keeps every line."""
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import wasm_caps_log as log  # noqa: E402


def repo(tmp_path, **entries):
    (tmp_path / log.ENTRIES).mkdir(parents=True)
    (tmp_path / log.LOG).write_text("# Log\n\nIntro.\n\n- old\n", encoding="utf-8")
    (tmp_path / log.ENTRIES / "README.md").write_text("# How\n", encoding="utf-8")
    for name, text in entries.items():
        (tmp_path / log.ENTRIES / f"{name}.md").write_text(text, encoding="utf-8")
    return tmp_path


def test_the_entries_of_the_repository_are_well_formed():
    assert log.problems() == []


def test_the_log_shows_the_pending_entries_first_and_the_month_log_keeps_them(tmp_path):
    root = repo(tmp_path, B="- b\n  more\n", A="- a\n")
    assert log.problems(root) == []
    assert log.render(root) == "# Log\n\nIntro.\n\n- a\n- b\n  more\n- old\n"
    (root / "docs/agenti/index").mkdir()
    assert log.month_log("2027-01", root) == 2
    assert (root / "docs/agenti/wasm-caps-log-2027-01.md").read_text(encoding="utf-8").endswith("\n\n- a\n- b\n  more\n")
    assert "wasm-caps-log-2027-01.md" in (root / "docs/agenti/index/wasm-caps-log-2027-01.md").read_text(encoding="utf-8")
    assert [p.name for p in (root / log.ENTRIES).iterdir()] == ["README.md"]
    with pytest.raises(ValueError):
        log.month_log("2027-01", root)


def test_a_wrong_entry_is_reported(tmp_path):
    root = repo(tmp_path, A="# title\n- a\n", B="text\n", C="- a\ntext\n")
    (root / log.ENTRIES / "note.txt").write_text("- a\n", encoding="utf-8")
    assert len(log.problems(root)) == 4
