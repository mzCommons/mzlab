"""tools/path_refs.py: a directory name counts as a path (`name/` or quoted), a file name counts at any word boundary, the path itself is left out."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import path_refs


def test_groups_are_assigned_by_first_match():
    assert path_refs.group_of(".github/workflows/test.yml") == "workflows"
    assert path_refs.group_of("docs/agenti/test.md") == "agent rules"
    assert path_refs.group_of("tools/verifica.py") == "tools"
    assert path_refs.group_of("tests_e2e/e2e_a.py") == "tests"
    assert path_refs.group_of("crates/mzlab-core/src/lib.rs") == "crates"
    assert path_refs.group_of("docs/manual/start/open.md") == "docs"
    assert path_refs.group_of("something/else.bin") == "other"


def test_a_real_path_has_hits_and_never_lists_itself():
    found = list(path_refs.hits("tools/path_refs.py"))
    assert all(not f.startswith("tools/path_refs.py/") and f != "tools/path_refs.py" for f, _, _ in found)
    tests = list(path_refs.hits("tests_e2e"))
    assert tests and all(not f.startswith("tests_e2e/") for f, _, _ in tests)


def test_a_path_that_climbs_with_dots_is_a_hit():
    climbing = [t for f, _, t in path_refs.hits("TP_Mine") if f.startswith("crates/") and "../TP_Mine/" in t]
    assert climbing      # include_bytes!("../../../TP_Mine/..."): a move that leaves it breaks the build


def test_plain_word_needs_the_word_flag():
    strict = {f for f, _, _ in path_refs.hits("TP_Mine")}
    loose = {f for f, _, _ in path_refs.hits("TP_Mine", word=True)}
    assert strict <= loose


def test_check_exits_1_while_hits_remain(capsys):
    assert path_refs.main(["tests_e2e"]) == 0
    assert path_refs.main(["tests_e2e", "--check"]) == 1
    absent = "no_such_" + "dir_xyz"  # built here so this file is not a hit itself
    assert path_refs.main([absent, "--check"]) == 0
    assert "0 hits" in capsys.readouterr().out
