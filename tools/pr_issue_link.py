"""Report when a pull request names no issue (PR-ISSUE-LINK, #6087).
The body needs one line such as `Refs #123` (groups and partial work) or `Closes #123` (a whole single-task issue), per
docs/agenti/issue-workflow.md. Exempt: Dependabot and other bots, and the label `no-issue`. Report mode: exit 0; `--strict` exits 1.
It also says when the body has no `## Changelog` line: the release notes and the count that starts a release come from it (tools/changelog_prs.py).
    python3 tools/pr_issue_link.py --repo mzCommons/mzlab --pr 123      (needs an authenticated gh)
    python3 tools/pr_issue_link.py --body-file body.md [--author NAME] [--labels a,b]"""
import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import changelog_prs  # noqa: E402

LABEL = "no-issue"
LINK = re.compile(
    r"\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?|refs?|part\s+of|related\s+to)\s*:?\s+"
    r"(?:(?:https://github\.com/)?[\w.-]+/[\w.-]+(?:/issues/|#)|#)(\d+)\b",
    re.I,
)
URL = re.compile(r"https://github\.com/[\w.-]+/[\w.-]+/issues/(\d+)\b")
COMMENT = re.compile(r"<!--.*?-->", re.S)


def issues_named(body):
    """Issue numbers the body names with a link word (or as a bare issue URL), HTML comments ignored."""
    text = COMMENT.sub("", body or "")
    return sorted({int(n) for n in LINK.findall(text)} | {int(n) for n in URL.findall(text)})


def exempt(author, labels):
    """Why the PR needs no issue, or ''."""
    if (author or "").endswith("[bot]"):
        return f"opened by the bot {author}"
    if LABEL in labels:
        return f"label `{LABEL}`"
    return ""


def check(body, author, labels):
    """(ok, message)."""
    why = exempt(author, labels)
    if why:
        return True, f"PR-ISSUE-LINK: exempt ({why})."
    nums = issues_named(body)
    if nums:
        return True, "PR-ISSUE-LINK: names " + ", ".join(f"#{n}" for n in nums) + "."
    return False, (
        "PR-ISSUE-LINK: the body names no issue. Add one line, `Refs #123` for a group or part of an issue, "
        f"or `Closes #123` for a whole single-task issue (docs/agenti/issue-workflow.md). A person adds the label `{LABEL}` for work with no issue."
    )


def changelog(body, author):
    """A sentence when the body tells the release notes nothing, or ''."""
    if (author or "").endswith("[bot]") or changelog_prs.changelog_lines(body) is not None:
        return ""
    return ("PR-CHANGELOG: the body has no `## Changelog` line. Add the heading and one line for the users, `Added: ...`, `Changed: ...`, `Fixed: ...` or `None`: "
            "without it the release notes show the title and the change does not count towards the next release (docs/agenti/release.md, 3d).")


def changelog_edit(files, author):
    """A sentence when a PR that is not a release edits CHANGELOG.md, or ''. `files`: the answer of `pulls/N/files`."""
    release = any(f["status"] == "removed" and f["filename"].startswith(changelog_prs.FRAGMENTS + "/") for f in files)
    if (author or "").endswith("[bot]") or release or not any(f["filename"] == "CHANGELOG.md" for f in files):
        return ""
    return ("PR-CHANGELOG: this PR edits CHANGELOG.md, which conflicts with the other PRs that do. The `## Changelog` line of the body is enough; "
            "a longer text goes in a file of docs/release/changelog.d (python3 tools/changelog_fragment.py). A branch older than that folder can stay as it is.")


def fetch(repo, number):
    out = subprocess.run(["gh", "api", f"repos/{repo}/pulls/{number}"], capture_output=True, text=True, check=True).stdout
    pr = json.loads(out)
    return pr.get("body") or "", (pr.get("user") or {}).get("login", ""), {x["name"] for x in pr.get("labels", [])}


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--repo")
    ap.add_argument("--pr", type=int)
    ap.add_argument("--body-file")
    ap.add_argument("--author", default="")
    ap.add_argument("--labels", default="")
    ap.add_argument("--strict", action="store_true", help="exit 1 when no issue is named")
    ap.add_argument("--annotate", action="store_true", help="also print a GitHub warning annotation on stderr")
    a = ap.parse_args(argv)
    if a.repo and a.pr:
        body, author, labels = fetch(a.repo, a.pr)
    elif a.body_file:
        body, author, labels = open(a.body_file, encoding="utf-8").read(), a.author, {x.strip() for x in a.labels.split(",") if x.strip()}
    else:
        ap.error("give --repo and --pr, or --body-file")
    ok, msg = check(body, author, labels)
    print(msg)
    if not ok and a.annotate:
        print(f"::warning title=PR-ISSUE-LINK::{msg.replace('%', '%25').replace(chr(10), '%0A')}", file=sys.stderr)
    files = changelog_prs.api(f"repos/{a.repo}/pulls/{a.pr}/files?per_page=100") if a.repo and a.pr else []
    for note in (changelog(body, author), changelog_edit(files, author)):
        if note:
            print(note)
            if a.annotate:
                print(f"::warning title=PR-CHANGELOG::{note}", file=sys.stderr)
    return 1 if (not ok and a.strict) else 0


if __name__ == "__main__":
    sys.exit(main())
