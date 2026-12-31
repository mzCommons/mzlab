"""What a release branch leaves behind: the closed `priority:P1` issues whose fix is on main and not on the branch. A patch gets only what is picked by hand.

    python3 tools/release_left.py --branch release/9.3            # list them; exit 1 while one has no decision
    python3 tools/release_left.py --branch release/9.3 --json     # stable keys: branch, cut, issues, undecided, other_fixes
    python3 tools/release_left.py --branch release/9.3 --ref SHA  # read that commit as the branch (release.yml)
    python3 tools/release_left.py --from-json FILE ...            # recorded facts {cut, commits, pulls, issues} instead of the network (tests)

Each entry is picked (`git cherry-pick -x`, which keeps the `(#N)` of the subject) or named in `docs/release/LEFT-OUT-X.Y.md` with a line `- #ISSUE: reason`
(`- #ISSUE, #ISSUE: reason` when they share it).
The fix of an issue is the PRs merged into main after the cut that close it (`Closes #N`), or else those that say `Refs #N`.
`other_fixes` are the other PRs with a `Fixed:` changelog line that the branch does not hold: shown to be read, never a reason to stop.
Exit codes: 0 every entry decided, 1 an entry without decision, 2 usage, 4 network. Stdlib only."""
from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import changelog_prs  # noqa: E402

LABEL = "priority:P1"
BRANCH = re.compile(r"^release/(\d+\.\d+)$")
CLOSES = re.compile(r"\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?):?\s+#(\d+)\b", re.I)
REFS = re.compile(r"\brefs?:?\s+((?:#\d+(?:\s*(?:,|and)\s*)?)+)", re.I)
REVERT = re.compile(r'^Revert ".*\(#(\d+)\)"')
TRAILER = re.compile(r"\(cherry picked from commit ([0-9a-f]{40})\)")
DECISION = re.compile(r"^\s*[-*]\s*((?:#\d+[ \t,]*)+):[ \t]*(\S.*)$", re.M)      # several issues may share a reason


def held(commits: list[str]) -> tuple[set[int], set[str]]:
    """The PRs (from the `(#N)` of a subject) and the commits of main (from `cherry-pick -x`) that the commits of the branch, oldest first, hold."""
    prs: set[int] = set()
    shas: set[str] = set()
    for message in commits:
        subject = message.split("\n", 1)[0].strip()
        if m := REVERT.match(subject):
            prs.discard(int(m[1]))
        elif m := changelog_prs.PICKED.search(subject):
            prs.add(int(m[1]))
        shas.update(TRAILER.findall(message))
    return prs, shas


def linked(pull: dict) -> tuple[set[int], set[int]]:
    """(closed, referenced) issue numbers in the title and body of a PR."""
    text = re.sub(r"<!--.*?-->", "", f"{pull['title']}\n{pull.get('body') or ''}", flags=re.S)
    return ({int(n) for n in CLOSES.findall(text)},
            {int(n) for group in REFS.findall(text) for n in re.findall(r"\d+", group)})


def look(facts: dict, decisions: str) -> dict:
    have, shas = held(facts["commits"])
    missing = [p for p in facts["pulls"] if p["number"] not in have and p.get("merge_commit_sha") not in shas]
    links = {p["number"]: linked(p) for p in facts["pulls"]}
    said = {int(n): reason.strip() for group, reason in DECISION.findall(decisions) for n in re.findall(r"\d+", group)}
    pulls = {p["number"]: p for p in facts["pulls"]}
    absent = {p["number"] for p in missing}
    entries, named = [], set()
    for issue in sorted(facts["issues"], key=lambda i: i["number"]):
        n = issue["number"]
        fix = [p for p, (c, _) in links.items() if n in c] or [p for p, (_, r) in links.items() if n in r]
        gone = sorted(set(fix) & absent)
        if gone:
            named.update(gone)
            kinds = sorted({k for p in gone for k, _ in changelog_prs.changelog_lines(pulls[p].get("body")) or []})
            # picked before the merge: the subject then ends with the issue, not with the PR; a person confirms it
            hints = [c.split("\n", 1)[0] for c in facts["commits"] if (m := changelog_prs.PICKED.search(c.split("\n", 1)[0].strip())) and int(m[1]) == n]
            entries.append({"issue": n, "title": issue["title"], "prs": sorted(fix), "missing_prs": gone, "kinds": kinds, "branch_commits": hints, "reason": said.get(n)})
    other = [{"pr": p["number"], "title": p["title"]} for p in sorted(missing, key=lambda p: p["number"])
             if p["number"] not in named and any(k == "Fixed" for k, _ in changelog_prs.changelog_lines(p.get("body")) or [])]
    return {"cut": facts["cut"], "issues": entries, "undecided": [e["issue"] for e in entries if not e["reason"]], "other_fixes": other}


def gather(ref: str, repo: str = changelog_prs.REPO) -> dict:
    """The facts from the GitHub REST API: the commits of the branch since it left main, the PRs merged into main since, the closed P1 issues."""
    api = changelog_prs.api
    got = api(f"repos/{repo}/compare/main...{ref}?per_page=250")
    if got["ahead_by"] > len(got["commits"]):
        raise changelog_prs.Network(f"{ref} is {got['ahead_by']} commits away from main: too many to read")
    base = got["merge_base_commit"]
    date = base["commit"]["committer"]["date"]
    pulls, issues = [], []
    for page in range(1, 60):
        batch = api(f"repos/{repo}/pulls?state=closed&base=main&sort=updated&direction=desc&per_page=100&page={page}")
        pulls += [p for p in batch if p.get("merged_at") and p["merged_at"] > date and p.get("merge_commit_sha") != base["sha"]]
        if len(batch) < 100 or batch[-1]["updated_at"] < date:
            break
    for page in range(1, 30):
        batch = api(f"repos/{repo}/issues?state=closed&labels={LABEL}&since={date}&per_page=100&page={page}")
        issues += [i for i in batch if "pull_request" not in i and i["closed_at"] > date and i.get("state_reason") not in ("not_planned", "duplicate")]
        if len(batch) < 100:
            break
    return {"cut": base["sha"], "commits": [c["commit"]["message"] for c in got["commits"]], "pulls": pulls, "issues": issues}


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--branch", required=True, metavar="release/X.Y")
    ap.add_argument("--ref", help="commit to read instead of the branch on GitHub")
    ap.add_argument("--json", action="store_true", help="print the result as JSON")
    ap.add_argument("--from-json", metavar="FILE", help="recorded facts instead of the network")
    ap.add_argument("--decisions", metavar="FILE", help="default docs/release/LEFT-OUT-X.Y.md")
    a = ap.parse_args(argv)
    m = BRANCH.match(a.branch)
    if not m:
        ap.error("--branch must be release/X.Y")
    path = Path(a.decisions) if a.decisions else ROOT / f"docs/release/LEFT-OUT-{m[1]}.md"
    try:
        facts = json.loads(Path(a.from_json).read_text(encoding="utf-8")) if a.from_json else gather(a.ref or a.branch)
    except changelog_prs.Network as e:
        print("ERROR network:", e, file=sys.stderr)
        return 4
    res = {"branch": a.branch} | look(facts, path.read_text(encoding="utf-8") if path.is_file() else "")
    if a.json:
        print(json.dumps(res, indent=2))
    else:
        for e in res["issues"]:
            prs = " ".join(f"#{p}" for p in e["missing_prs"])
            kinds = f" [{', '.join(e['kinds'])}]" if e["kinds"] else ""
            print(f"{'left out' if e['reason'] else 'NO DECISION'}: issue #{e['issue']} {e['title']} (fix {prs} not on {a.branch}){kinds}{': ' + e['reason'] if e['reason'] else ''}")
            for c in [] if e["reason"] else e["branch_commits"]:
                print(f"    the branch names the issue in: {c} (if that is the whole fix, say so in the decision)")
        for p in res["other_fixes"]:
            print(f"also not on {a.branch}: #{p['pr']} {p['title']}")
        print(f"{len(res['issues'])} P1 issues with a fix not on {a.branch}, {len(res['undecided'])} without decision")
    if res["undecided"]:
        print(f"ERROR pick each fix (git cherry-pick -x) or add `- #ISSUE: reason` to docs/release/LEFT-OUT-{m[1]}.md on the branch", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
