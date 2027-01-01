#!/usr/bin/env python3
"""Releases without hands: looks at the repository, says the one next step and, with --act, takes it (release-auto.yml runs it all day).

    python3 tools/release_auto.py                 # say the next step, change nothing
    python3 tools/release_auto.py --json          # stable keys: do, reason, version, sha, workflows, key, title, body, switch
    python3 tools/release_auto.py --act           # and take it (GH_TOKEN with contents, pull-requests, actions and issues: write)
    python3 tools/release_auto.py --rehearse REF  # the bump of REF on a throwaway branch, a dry build and the app checks, a pull request opened and closed; nothing is published
    python3 tools/release_auto.py --facts FILE    # recorded facts instead of the network (tests)

The steps, each a short run, so no runner waits for another and main never stops:
  open     enough changes and a tested commit: branch release/X.Y.Z from it, version and changelog there, then its checks and its build (CHECKS) all at once
  publish  all of them green: the draft goes out, the site, the stores and the package indexes start
  land     version and changelog come back to main by a pull request whose checks are those of the branch; `clean` then drops the branch
  reds     the red night was explained and the product is the same since: only its red tests again, on the head of main
  night    the product changed since the last whole night: a new whole night on the head of main
  stop     something is red: that release waits, in an issue with the label `release-blocker`. Main goes on. `drop`: the issue is closed, the next step starts from newer code
Any open issue with that label holds the release. Rules and numbers: docs/agenti/release.md. Exit codes: 0 a step to take (or taken), 3 nothing to do now, 2 usage or a step that failed, 4 network."""
from __future__ import annotations

import argparse
import base64
import contextlib
import datetime as dt
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from zoneinfo import ZoneInfo

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import changelog_prs  # noqa: E402
from release_bump import write  # noqa: E402

REPO = os.environ.get("GITHUB_REPOSITORY") or "mzCommons/mzlab"
ROME = ZoneInfo("Europe/Rome")
LABEL = "release-blocker"
NEWS_MIN, DAYS_MAX = 10, 3      # changes for the users: this many, or one that has waited this many days
GAP_MIN_H = 20                  # one release a day at most
HOURS = (20, 6)                 # a new release starts between these hours of Rome: the day's runners are for the pull requests
NIGHT_MAX_H = 36
SMALL_MINOR = 20                # new functions a minor may hold and still go by itself (tools/gate_release.py counts them again)
START_AGAIN_MIN = 20            # a check that never started is started again after this long
# all of these green on the commit of the branch, or nothing goes out. desktop.yml is the app with every installer and update; release.yml builds the files, makes
# the draft and compares the readers with the last version; the first three carry the required checks of main, so the pull request back needs no other run
CHECKS = ("test.yml", "rust.yml", "sito-rust.yml", "desktop.yml", "release.yml")
# paths that never reach a user: a later commit that differs from a tested one only here is as tested as that one
NOT_PRODUCT = re.compile(r"^(tests|tests_e2e|\.claude|docs/(agenti|adr|release|inventories))/|^crates/[^/]+/tests/|^crates/.*_tests\.rs$|^(AGENTS|CLAUDE|CHANGELOG)\.md$|^tools/verifica\.py$")
COMPARE_MAX = 300               # the comparison of GitHub lists no more files than this
BRANCH = re.compile(r"^release/(\d+\.\d+\.\d+)$")


class Network(Exception):
    pass


class Refused(Exception):
    pass


def api(path: str, method: str = "GET", body: dict | None = None):
    r = subprocess.run(["gh", "api", "-X", method, path, *(["--input", "-"] if body is not None else [])],
                       input=json.dumps(body) if body is not None else None, capture_output=True, text=True)
    if r.returncode:
        raise (Network if method == "GET" else Refused)(r.stderr.strip() or f"gh api {path} failed")
    return json.loads(r.stdout) if r.stdout.strip() else {}


def parse_time(s: str) -> dt.datetime:
    return dt.datetime.fromisoformat(s.replace("Z", "+00:00"))


def key_of(version: str) -> tuple[int, ...]:
    return tuple(map(int, version.split(".")))


def switch_state(file_text: str, var: str, today: dt.date) -> tuple[bool, str]:
    """(on, why). Each of the two sources says `on` (or nothing), `off`, or `pause-until YYYY-MM-DD` (paused through that Rome date, inclusive)."""
    for name, raw in (("docs/release/AUTO", file_text), ("variable MZLAB_RELEASE_AUTO", var)):
        words = [ln.split("#", 1)[0].strip() for ln in raw.splitlines()]
        words = [w for w in words if w]
        word = words[0].lower() if words else "on"
        if word == "on":
            continue
        if word == "off":
            return False, f"switched off by {name}"
        m = re.fullmatch(r"pause-until\s+(\d{4}-\d{2}-\d{2})", word)
        if not m:
            return False, f"{name} says '{word}': expected on, off or pause-until YYYY-MM-DD (off until fixed)"
        if today <= dt.date.fromisoformat(m.group(1)):
            return False, f"paused by {name} until {m.group(1)} included"
    return True, "on"


def step(do: str, reason: str, **more) -> dict:
    return {"do": do, "reason": reason, "version": None, "sha": None, "workflows": [], "key": None, "title": None, "body": None} | more


def nothing(reason: str, **more) -> dict:
    return step("nothing", reason, **more)


def stop(key: str, title: str, what: str, todo: str, **more) -> dict:
    body = f"{what}\n\n{todo}\n\nMain is not held: pull requests go on. Closing this issue lets the releases go on. Rules: `docs/agenti/release.md`, 3d.\n\n<!-- release-auto {key} -->"
    return step("stop", title, key=key, title=title, body=body, **more)


def issue_for(f: dict, key: str) -> dict | None:
    return next((i for i in f.get("stops", []) if i.get("key") == key), None)


def fixed_after(f: dict, but: str = "") -> str:
    """When the last defect that held a release was closed as solved: a release must come from newer code. Nights are left out, they carry their own proof, and the issue `but`."""
    return max((i["closed_at"] for i in f.get("stops", []) if i.get("closed_at") and not (i.get("key") or "-").startswith(("night", but or "night")) and i.get("reason") != "not_planned"), default="")


def held(f: dict) -> str | None:
    now = [f"#{i['number']} {i['title']}" for i in f.get("stops", []) if i["state"] == "open"]
    return "held by " + "; ".join(now) if now else None


def try_of(f: dict) -> dict | None:
    """The branch of a release that is not out yet."""
    last = key_of(f["last"]["tag"][1:])
    return next((b for b in sorted(f.get("branches", []), key=lambda b: key_of(b["version"]), reverse=True) if key_of(b["version"]) > last), None)


def checks_step(f: dict, b: dict) -> dict:
    """What to do with the open branch `b`: wait, start a missing check, publish, stop or drop it."""
    v, sha, more = b["version"], b["sha"], {"version": b["version"], "sha": b["sha"]}
    runs, now = b.get("runs", {}), parse_time(f["now"])
    key = f"release:{v}:{sha[:12]}"      # its own stop: closed with every check green again, the branch is good
    if fixed_after(f, key) > b["date"]:
        return step("drop", f"a defect was corrected on main after {v} was cut: it starts again from newer code", **more)
    red = [n for n in CHECKS if runs.get(n) and runs[n]["status"] == "completed" and runs[n]["conclusion"] != "success"]
    if red:
        old = issue_for(f, key)
        if old:
            return nothing(f"{v} is stopped by #{old['number']}", **more) if old["state"] == "open" else step("drop", f"#{old['number']} is closed: {v} starts again from newer code", **more)
        rows = "\n".join(f"- {n}: {runs[n]['conclusion']}, {runs[n]['url']}" for n in red)
        return stop(key, f"Release {v} stopped: {', '.join(red)}", f"These checks of `release/{v}` ({sha[:12]}) are not green:\n{rows}",
                    "A defect: correct it on main, then close this issue; the release starts again from newer code. Only the test or the machine, with the cause written here: run the failed "
                    "jobs again and close this issue when they are green. A reader that changed on purpose (job `compare`): see `tools/release_compare_expected.json`.", **more)
    missing = [n for n in CHECKS if not runs.get(n)]
    if missing:
        if (now - parse_time(b["date"])).total_seconds() < START_AGAIN_MIN * 60:
            return nothing(f"{v}: {', '.join(missing)} not started yet", **more)
        return step("start", f"{v}: {', '.join(missing)} never started", workflows=missing, **more)
    going = [n for n in CHECKS if runs[n]["status"] != "completed"]
    if going:
        return nothing(f"{v}: {', '.join(going)} still running", **more)
    if held(f):
        return nothing(f"{v} is ready, " + held(f), **more)
    return step("publish", f"{v}: every check is green", **more)


def same_product(f: dict, sha: str) -> bool:
    """`sha` has the product of the commit of the last whole night. A comparison that is missing or cut counts as a change."""
    return sha == f["night"]["sha"] or f.get("product", {}).get(sha) == []


def whole_night(f: dict) -> dict:
    """The product changed since the last whole night, so its red tests alone prove nothing. One night at a time, in the hours of a release."""
    why = "the product changed since the last whole night"
    if f.get("night_going"):
        return nothing(f"{why}: a new one is running, {f['night_going']}")
    now = parse_time(f["now"])
    gap = (now - parse_time(f["last"]["published_at"])).total_seconds() / 3600
    if gap < GAP_MIN_H or not in_hours(now):
        return nothing(f"{why}: a new one starts between {HOURS[0]}:00 and {HOURS[1]}:00 of Rome, {GAP_MIN_H} h after the last release")
    return step("night", f"{why}: a new one runs on main", sha=f["main_sha"])


def candidate(f: dict) -> dict:
    """The commit of main to release, with `sha`; or the step that gives one (stop, reds, nothing). A whole night proves it: green on that very commit, or
    red, explained (its issue closed) and with its red tests green on a later commit whose product is the same. After a defect is corrected the commit must hold the correction."""
    night, now, since = f.get("night"), parse_time(f["now"]), fixed_after(f)
    if not night:
        return nothing("no finished night run on main")
    age = (now - parse_time(night["created_at"])).total_seconds() / 3600
    if age > NIGHT_MAX_H:
        return nothing(f"the last night run is {age:.0f} h old (max {NIGHT_MAX_H} h): {night['url']}")
    if night["conclusion"] == "success":
        if night["created_at"] > since:
            return step("candidate", "the night is green", sha=night["sha"])
        return step("candidate", "the night is green and only tests or notes changed since", sha=f["main_sha"]) if same_product(f, f["main_sha"]) else whole_night(f)
    again = [r for r in f.get("reds", []) if r["of"] == night["id"]]      # newest first
    red = next((r for r in again if r["status"] == "completed" and r["conclusion"] != "success"), None)
    if red and again[0] is not red and again[0]["status"] == "completed":
        red = None                                                       # a later round was green
    seen = red or night
    old = issue_for(f, f"night:{seen['id']}")
    done = again and again[0]["status"] == "completed" and again[0]["conclusion"] == "success"
    if not old and not done:
        return stop(f"night:{seen['id']}", f"Night run red: {seen['url'].rsplit('/', 1)[-1]}", f"The night run of main is {seen['conclusion']}: {seen['url']}",
                    "Find the cause of each red test and write it here, correct it on main, then close this issue: its red tests run again on the head of main, and the next release starts from there.")
    if old and old["state"] == "open":
        return nothing(f"the night is red, #{old['number']} is open")
    if again and again[0]["status"] != "completed":
        return nothing(f"the red tests of the night run again: {again[0]['url']}")
    if done and again[0]["created_at"] > since and same_product(f, again[0]["sha"]):
        return step("candidate", "the red tests of the night are green on a later commit", sha=again[0]["sha"])
    if not same_product(f, f["main_sha"]):
        return whole_night(f)
    return step("reds", "the red night is explained: its red tests run again on main", sha=f["main_sha"], key=str(night["id"]))


def news(cl: dict) -> int:
    return sum(len(cl["sections"][k]) for k in changelog_prs.KINDS)


def in_hours(now: dt.datetime) -> bool:
    h, (a, b) = now.astimezone(ROME).hour, HOURS
    return h >= a or h < b


def decide(f: dict) -> dict:
    """The next step from gathered facts; pure, so the tests feed it recorded answers. `changelog` in the facts is that of the candidate."""
    now = parse_time(f["now"])
    on, why = switch_state(f.get("switch_file", ""), f.get("switch_var", ""), now.astimezone(ROME).date())
    if not on:
        return nothing(why)
    last = f["last"]
    v = last["tag"][1:]
    b = try_of(f)
    if b:
        return checks_step(f, b)
    mine = next((x for x in f.get("branches", []) if x["version"] == v), None)
    if not f["landed"]:
        if not mine:
            return nothing(f"CHANGELOG.md on main has no section {v} yet")
        late = (now - parse_time(last["published_at"])).total_seconds() > 6 * 3600
        key = f"land:{v}"
        if late and not issue_for(f, key):
            return stop(key, f"Release {v}: its version is not on main yet", f"`release/{v}` did not come to main in 6 hours: its pull request is missing or did not merge.",
                        "Open it if it is missing (GitHub may forbid that to Actions) and merge it, resolving a conflict if there is one (CHANGELOG.md and the version files keep the lines of the release).", version=v)
        return step("land", f"{v} is out: its version and changelog go to main", version=v, sha=mine["sha"])
    if mine:
        return step("clean", f"{v} is out and on main: its branch is not needed", version=v, sha=mine["sha"])
    c = candidate(f)
    if c["do"] != "candidate":
        return c
    if held(f):
        return nothing(held(f))
    if not f.get("candidate_has_last", True):
        return nothing(f"the tested commit of main is older than the changelog of {v}: the next night has it")
    gap = (now - parse_time(last["published_at"])).total_seconds() / 3600
    if gap < GAP_MIN_H:
        return nothing(f"{v} came out {gap:.0f} h ago: one release a day at most")
    cl = f.get("changelog")
    n = news(cl) if cl else 0
    if not n:
        return nothing(f"nothing new for the users since {v}")
    if n < NEWS_MIN and gap < DAYS_MAX * 24:
        return nothing(f"{n} changes since {v}: a release starts at {NEWS_MIN}, or after {DAYS_MAX} days")
    new = cl["version"]
    if new.endswith(".0") and len(cl["sections"]["Added"]) > SMALL_MINOR and not f.get("checklist_ready"):
        key = f"minor:{new}:{v}"
        old = issue_for(f, key)
        if old:
            return nothing(f"{new} waits for its checklist, #{old['number']}")
        return stop(key, f"Release {new} is large: it waits for its checklist", f"{len(cl['sections']['Added'])} new functions since {v}; up to {SMALL_MINOR} go out by themselves.",
                    f"Do the full checks of a large release and merge `docs/release/CHECKLIST-v{new}.md` with every box ticked, then close this issue.", version=new)
    if not in_hours(now):
        return nothing(f"{new} is ready to start: it starts at {HOURS[0]}:00 of Rome", version=new, sha=c["sha"])
    return step("open", f"{n} changes since {v}; {c['reason']}", version=new, sha=c["sha"])


# --- the facts ------------------------------------------------------------------------------------------------------------
KEY = re.compile(r"<!-- release-auto (\S+) -->")


def run_facts(r: dict) -> dict:
    return {"id": r["id"], "status": r["status"], "conclusion": r["conclusion"], "created_at": r["created_at"], "url": r["html_url"], "sha": r["head_sha"]}


def product_changes(repo: str, tested: str, sha: str) -> list[str]:
    """The files of the product that differ between two commits of main."""
    if tested == sha:
        return []
    got = api(f"repos/{repo}/compare/{tested}...{sha}")
    names = [n for x in got.get("files", []) for n in (x["filename"], x.get("previous_filename")) if n]
    cut_short = len(got.get("files", [])) >= COMPARE_MAX or got["status"] != "ahead"
    return [n for n in names if not NOT_PRODUCT.search(n)] or (["(the comparison is not complete)"] if cut_short else [])


def runs_of(repo: str, sha: str) -> dict[str, dict]:
    """The newest run of each workflow started by hand on a commit."""
    out: dict[str, dict] = {}
    for r in api(f"repos/{repo}/actions/runs?head_sha={sha}&event=workflow_dispatch&per_page=100")["workflow_runs"]:
        name = r["path"].partition("@")[0].rsplit("/", 1)[-1]
        if name not in out or r["created_at"] > out[name]["created_at"]:
            out[name] = run_facts(r)
    return out


def gather(repo: str = REPO, root: Path = ROOT) -> dict:
    """The facts from the GitHub REST API (gh api, GH_TOKEN) and the tree, which must be that of main."""
    sw = root / "docs/release/AUTO"
    f: dict = {"now": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"), "switch_file": sw.read_text(encoding="utf-8") if sw.is_file() else "",
               "switch_var": os.environ.get("MZLAB_RELEASE_AUTO", "")}
    f["main_sha"] = api(f"repos/{repo}/commits/main")["sha"]
    out = [r for r in api(f"repos/{repo}/releases?per_page=50") if not r["draft"] and not r["prerelease"] and changelog_prs.TAG.match(r["tag_name"])]
    if not out:
        raise Network("no published release found")
    last = max(out, key=lambda r: key_of(r["tag_name"][1:]))
    f["last"] = {"tag": last["tag_name"], "published_at": last["published_at"]}
    f["landed"] = f"## [{last['tag_name'][1:]}]" in (root / "CHANGELOG.md").read_text(encoding="utf-8")
    f["branches"] = []
    for r in api(f"repos/{repo}/git/matching-refs/heads/release"):
        m = BRANCH.match(r["ref"].removeprefix("refs/heads/"))
        if m:
            sha = r["object"]["sha"]
            f["branches"].append({"version": m[1], "sha": sha, "date": api(f"repos/{repo}/git/commits/{sha}")["committer"]["date"], "runs": runs_of(repo, sha)})
    f["stops"] = [{"number": i["number"], "title": i["title"], "state": i["state"], "closed_at": i["closed_at"], "reason": i.get("state_reason"), "key": (KEY.search(i["body"] or "") or [None, None])[1]}
                  for i in api(f"repos/{repo}/issues?labels={LABEL}&state=all&sort=updated&direction=desc&per_page=100") if "pull_request" not in i]
    nights = api(f"repos/{repo}/actions/workflows/notte.yml/runs?branch=main&per_page=50")["workflow_runs"]
    whole = [r for r in nights if r["display_title"] == "notte" and r["status"] == "completed"]
    f["night"] = run_facts(whole[0]) if whole else None
    f["reds"] = [run_facts(r) | {"of": int(m[1])} for r in nights if (m := re.fullmatch(r"notte, reds of (\d+)", r["display_title"]))]
    f["night_going"] = next((r["html_url"] for r in nights if r["display_title"] == "notte" and r["status"] != "completed"), None)
    f["product"] = {s: product_changes(repo, f["night"]["sha"], s) for s in {f["main_sha"], *(r["sha"] for r in f["reds"][:1])}} if f["night"] else {}
    c = candidate(f) if f["landed"] and not try_of(f) else None
    f["changelog"] = None
    if c and c["do"] == "candidate":
        text = api(f"repos/{repo}/contents/CHANGELOG.md?ref={c['sha']}")
        blob = text if text.get("content") else api(f"repos/{repo}/git/blobs/{text['sha']}")      # over 1 MB the first answer has no text
        log = base64.b64decode(blob["content"]).decode("utf-8")
        f["candidate_has_last"] = f"## [{last['tag_name'][1:]}]" in log
    if c and c["do"] == "candidate" and f["candidate_has_last"]:
        held_text, _ = changelog_prs.unreleased(log)
        fragments = changelog_prs.fragments_at(root, c["sha"])
        try:
            data = changelog_prs.fetch(repo, c["sha"])
            data["covered"] = changelog_prs.fragment_owners(repo, c["sha"], fragments)
        except changelog_prs.Network as e:
            raise Network(str(e)) from e
        f["changelog"] = changelog_prs.build(data, held_text, fragments) if data["pulls"] else None
    if f["changelog"]:
        ck = root / f"docs/release/CHECKLIST-v{f['changelog']['version']}.md"
        f["checklist_ready"] = ck.is_file() and "- [ ]" not in ck.read_text(encoding="utf-8")
    return f


# --- the steps ------------------------------------------------------------------------------------------------------------
def sh(*cmd: str, cwd: Path | None = None) -> str:
    r = subprocess.run(cmd, cwd=cwd or ROOT, capture_output=True, text=True)
    if r.returncode:
        raise Refused(f"{' '.join(cmd[:3])}: {(r.stderr or r.stdout).strip()[-1500:]}")
    return r.stdout.strip()


def dispatch(workflow: str, ref: str, **inputs: str) -> None:
    api(f"repos/{REPO}/actions/workflows/{workflow}/dispatches", "POST", {"ref": ref, "inputs": inputs})


def start(workflow: str, branch: str, version: str | None) -> None:
    dispatch(workflow, branch, **({"versione": version, "conferma": version, "pubblica": "false"} if workflow == "release.yml" and version else {}))


def cut(sha: str, version: str, branch: str, trial: bool = False) -> str:
    """The branch of a release: the tested commit and one more with the version. Made in a folder of its own, checked by the gate before it is pushed.
    A `trial` has notes of one line: the changes since the last version may be too many for one."""
    date = dt.datetime.now(ROME).date().isoformat()
    with tempfile.TemporaryDirectory() as t:
        tree = Path(t) / "tree"
        sh("git", "fetch", "-q", "origin", sha)
        sh("git", "worktree", "add", "-q", "--detach", str(tree), sha)
        try:
            check = ROOT / f"docs/release/CHECKLIST-v{version}.md"      # merged after the tested commit
            if check.is_file():
                (tree / "docs/release" / check.name).write_bytes(check.read_bytes())
            write(tree, version, date, ["--branch", sha, "--version", version])
            if trial:
                (tree / f"docs/release/NOTES-v{version}.md").write_text("Rehearsal of a release.\n", encoding="utf-8")
            sh(sys.executable, "tools/versione.py", "--tag", f"v{version}", cwd=tree)      # runs gate_release.py too
            sh(sys.executable, "tools/versione.py", "--note", f"v{version}", cwd=tree)
            sh("git", "add", "-A", cwd=tree)
            sh("git", "-c", "user.name=github-actions[bot]", "-c", "user.email=41898282+github-actions[bot]@users.noreply.github.com", "commit", "-q", "-m", f"Release {version}", cwd=tree)
            sh("git", "push", "-q", "origin", f"HEAD:refs/heads/{branch}", cwd=tree)
            return sh("git", "rev-parse", "HEAD", cwd=tree)
        finally:
            sh("git", "worktree", "remove", "--force", str(tree))


def pull(branch: str, version: str) -> int:
    owner = REPO.split("/")[0]
    found = api(f"repos/{REPO}/pulls?state=open&head={owner}:{branch}&base=main")
    if found:
        return found[0]["number"]
    body = (f"Version and changelog of v{version}, which is out. The checks are those of the branch: nothing else runs.\n\n## Changelog\nNone\n\nOpened by release-auto.yml.")
    return api(f"repos/{REPO}/pulls", "POST", {"title": f"Release {version}: version and changelog", "head": branch, "base": "main", "body": body})["number"]


def drop(branch: str) -> None:
    api(f"repos/{REPO}/git/refs/heads/{branch}", "DELETE")


def act(s: dict) -> str:
    """Takes the step; returns one line on what was done."""
    do, v = s["do"], s["version"]
    branch, tag = f"release/{v}", f"v{v}"
    if do == "stop":
        with contextlib.suppress(Refused):      # it is there
            api(f"repos/{REPO}/labels", "POST", {"name": LABEL, "color": "b60205", "description": "No release goes out while an issue with this label is open"})
        n = api(f"repos/{REPO}/issues", "POST", {"title": s["title"], "body": s["body"], "labels": [LABEL]})["number"]
        return f"issue #{n} opened"
    if do == "reds":
        dispatch("notte.yml", "main", reds_of=s["key"])
        return "the red tests of the night started"
    if do == "night":
        dispatch("notte.yml", "main")
        return "a whole night started on main"
    if do == "open":
        try:
            cut(s["sha"], v, branch)
        except (Refused, ValueError) as e:
            why = str(e)[-1500:]
            return act(stop(f"cut:{v}:{s['sha'][:12]}", f"Release {v} did not start", f"The version could not be written on {s['sha'][:12]}:\n```\n{why}\n```",
                            "Correct the cause on main, then close this issue: the release starts again from newer code.", version=v))
        for w in CHECKS:
            start(w, branch, v)
        return f"{branch} pushed, {len(CHECKS)} checks started"
    if do == "start":
        for w in s["workflows"]:
            start(w, branch, v)
        return "started " + ", ".join(s["workflows"])
    if do == "publish":
        r = next((r for r in api(f"repos/{REPO}/releases?per_page=20") if r["tag_name"] == tag and r["draft"]), None)
        if not r or r["target_commitish"] != s["sha"]:
            raise Refused(f"no draft of {tag} made from {s['sha'][:12]}")
        api(f"repos/{REPO}/releases/{r['id']}", "PATCH", {"draft": False, "make_latest": "true"})
        # a release published with the workflow token starts no other workflow by itself
        failed = []
        for w, ref, inputs in (("pages.yml", "main", {}), ("store.yml", tag, {"versione": v}), ("packaging.yml", tag, {"tag": tag}), ("swh.yml", tag, {"dry_run": "false"})):
            try:
                dispatch(w, ref, **inputs)
            except Refused as e:
                failed.append(f"{w} did not start: {e}")
        with contextlib.suppress(Refused):      # opened now, the sweep merges it even when the next run here is hours late; `land` tries again
            pull(branch, v)
        return f"{tag} is out" + "".join(f"\n::warning::{x}" for x in failed)
    if do == "land":
        n = None
        try:
            n = pull(branch, v)
            api(f"repos/{REPO}/pulls/{n}/merge", "PUT", {"merge_method": "squash", "sha": s["sha"], "commit_title": f"Release {v} (#{n})"})
        except Refused as e:      # tried again at the next step; after six hours an issue says so
            return f"::warning::{f'#{n} did not merge' if n else 'no pull request'}: {e}"
        return f"#{n} merged"
    if do in ("drop", "clean"):
        drop(branch)
        return f"{branch} removed"
    raise ValueError(do)


def rehearse(ref: str, builds: bool) -> list[str]:
    """Everything a release does before it is public, on a branch that no release step looks at. Branches of earlier rehearsals go first."""
    done, failed = [], None
    for r in api(f"repos/{REPO}/git/matching-refs/heads/release/rehearsal-"):
        drop(r["ref"].removeprefix("refs/heads/"))
    sha = sh("git", "rev-parse", ref)
    data = changelog_prs.build(changelog_prs.fetch(REPO, sha))
    branch, v = f"release/rehearsal-{dt.datetime.now(dt.timezone.utc):%m%d%H%M}", data["version"]
    if v.endswith(".0"):
        v = v[:-1] + "1"      # as a patch: a large minor would want its checklist
    head = cut(sha, v, branch, trial=True)
    done.append(f"{branch}: {v} written on {sha[:12]} and pushed as {head[:12]}, gate green")
    try:
        n = pull(branch, v)
        api(f"repos/{REPO}/pulls/{n}", "PATCH", {"state": "closed", "title": f"Rehearsal of a release ({v}), closed by itself"})
        done.append(f"pull request #{n} opened and closed")
    except Refused as e:      # the rest is worth trying all the same
        failed = e
        done.append(f"NO pull request: {e}. Settings > Actions > General > Allow GitHub Actions to create and approve pull requests, in the organization first, then in the repository")
    if builds:
        for w in CHECKS:
            start(w, branch, None)
        done.append(f"{', '.join(CHECKS)} started on {branch} (release.yml without a version: builds and compares, makes no draft); the next rehearsal removes the branch")
    else:
        drop(branch)
        done.append("branch removed")
    if failed:
        raise Refused("\n".join(done))
    return done


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--json", action="store_true", help="print the step as JSON")
    ap.add_argument("--act", action="store_true", help="take the step")
    ap.add_argument("--rehearse", metavar="REF", help="try the whole way on a throwaway branch; publishes nothing")
    ap.add_argument("--builds", action="store_true", help="with --rehearse: start the checks and the build too (about 90 minutes of runners)")
    ap.add_argument("--facts", metavar="FILE", help="recorded facts instead of the network")
    ap.add_argument("--keep-facts", metavar="FILE", help="write the facts read from the network")
    a = ap.parse_args(argv)
    if a.facts and (a.act or a.rehearse) or a.act and a.rehearse:
        ap.error("--act, --rehearse and --facts do not go together")
    try:
        if a.rehearse:
            print("\n".join(rehearse(a.rehearse, a.builds)))
            return 0
        facts = json.loads(Path(a.facts).read_text(encoding="utf-8")) if a.facts else gather()
        if a.keep_facts:
            Path(a.keep_facts).write_text(json.dumps(facts, indent=1), encoding="utf-8")
        s = decide(facts)
        print(json.dumps(s, indent=2) if a.json else f"{s['do']}: {s['reason']}")
        if s["do"] != "nothing" and a.act:
            print(act(s))
    except (Network, changelog_prs.Network) as e:
        print("ERROR network:", e, file=sys.stderr)
        return 4
    except (Refused, ValueError, OSError, subprocess.CalledProcessError) as e:
        print("ERROR", e, file=sys.stderr)
        return 2
    return 3 if s["do"] == "nothing" else 0


if __name__ == "__main__":
    sys.exit(main())
