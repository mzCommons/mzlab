"""tools/pr_issue_link.py accepts a PR body that names an issue and says what to add when it does not (PR-ISSUE-LINK, #6087)."""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import pr_issue_link as pl  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
TEMPLATE = (ROOT / ".github" / "pull_request_template.md").read_text(encoding="utf-8")


def ok(body, author="Freeesta", labels=()):
    return pl.check(body, author, set(labels))[0]


def test_every_link_form_the_workflow_uses_counts():
    for body in ("Refs #6087", "Closes #12", "closes #12", "Fixes #3", "Resolves #4", "Refs: #5", "Part of #6", "Refs mzCommons/mzlab#7",
                 "Refs https://github.com/mzCommons/mzlab/issues/8", "See https://github.com/mzCommons/mzlab/issues/9",
                 "Queue IDs: A, B\nRefs #10\n\nmore"):
        assert ok(body), body
    assert pl.issues_named("Refs #6087, Closes #12 and Refs #6087") == [12, 6087]


def test_a_body_without_an_issue_fails_and_says_what_to_add():
    for body in ("", None, "Queue IDs: ROOT-ALLOWLIST", "Fix typo #", "Refs #abc", "see PR 123", "# Heading 5"):
        good, msg = pl.check(body, "Freeesta", set())
        assert not good, body
    assert "Refs #123" in msg and "Closes #123" in msg and pl.LABEL in msg


def test_the_empty_pr_template_fails_and_a_filled_one_passes():
    assert not ok(TEMPLATE)          # the placeholders sit in HTML comments or say #NUMBER
    assert ok(TEMPLATE + "\nRefs #6087\n")


def test_a_link_in_an_html_comment_does_not_count():
    assert not ok("<!-- Closes #123 -->\nText")


def test_bots_and_the_label_are_exempt():
    assert ok("", "dependabot[bot]") and ok("", "github-actions[bot]")
    assert ok("", "Freeesta", {"no-issue"}) and not ok("", "Freeesta", {"other"})
    assert "exempt" in pl.check("", "dependabot[bot]", set())[1]


def test_report_mode_exits_zero_and_strict_exits_one(tmp_path, capsys):
    f = tmp_path / "b.md"
    f.write_text("no link", encoding="utf-8")
    assert pl.main(["--body-file", str(f)]) == 0
    assert pl.main(["--body-file", str(f), "--strict", "--annotate"]) == 1
    f.write_text("Refs #1", encoding="utf-8")
    assert pl.main(["--body-file", str(f), "--strict"]) == 0
    assert "::warning" in capsys.readouterr().err


def test_the_workflow_runs_the_tool_from_the_default_branch_in_report_mode():
    text = (ROOT / ".github" / "workflows" / "pr-issue-link.yml").read_text(encoding="utf-8")
    assert "pull_request_target" not in text and "--strict" not in text
    assert "ref: ${{ github.event.repository.default_branch }}" in text and "tools/pr_issue_link.py" in text
    assert "edited" in text and "labeled" in text


def test_a_body_without_a_changelog_line_is_told_and_never_red(tmp_path, capsys):
    assert pl.changelog("Refs #1\n\n## Changelog\nFixed: a.\n", "x") == "" == pl.changelog("## Changelog\nNone\n", "x") == pl.changelog("", "dependabot[bot]")
    f = tmp_path / "b.md"
    f.write_text("Refs #1\n", encoding="utf-8")
    assert pl.main(["--body-file", str(f), "--strict", "--annotate"]) == 0
    out = capsys.readouterr()
    assert "PR-CHANGELOG" in out.out and "::warning title=PR-CHANGELOG" in out.err


def test_an_edit_of_the_changelog_is_told_unless_the_pr_is_a_release():
    edit = [{"filename": "CHANGELOG.md", "status": "modified"}]
    assert "changelog.d" in pl.changelog_edit(edit, "x")
    assert pl.changelog_edit(edit, "github-actions[bot]") == ""
    assert pl.changelog_edit(edit + [{"filename": "docs/release/changelog.d/a.md", "status": "removed"}], "x") == ""
    assert pl.changelog_edit([{"filename": "tools/a.py", "status": "modified"}], "x") == ""


def test_the_workflow_checks_out_every_module_the_tool_imports():
    """The sparse checkout held the tool alone: its import failed on every PR and the pipe to tee kept the step green."""
    text = (ROOT / ".github" / "workflows" / "pr-issue-link.yml").read_text(encoding="utf-8")
    source = (ROOT / "tools" / "pr_issue_link.py").read_text(encoding="utf-8")
    local = [m for m in re.findall(r"^(?:import|from) (\w+)", source, re.M) if (ROOT / "tools" / f"{m}.py").is_file()]
    assert local and all(f"tools/{m}.py" in text for m in local)
    assert "shell: bash" in text
