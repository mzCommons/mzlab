#!/usr/bin/env python3
"""The channels that update after a release (store.yml, packaging.yml): asks each one if it can take the version, and says in one open issue what did not go out.

    python3 tools/publish_channels.py store --product ID [--sent]          # AZURE_AD_TENANT_ID, AZURE_AD_APPLICATION_CLIENT_ID, AZURE_AD_APPLICATION_SECRET
    python3 tools/publish_channels.py winget --version X.Y.Z --manifests DIR  # GH_TOKEN reads; WINGET_TOKEN writes to the fork (optional)
    python3 tools/publish_channels.py notice --channel NAME --version X.Y.Z --result R --text T   # GH_TOKEN with issues: write

`store` only reads. `msstore publish` deletes an open submission before it makes its own: a draft of the owner, or a version in certification, must be seen first.
`winget` puts the manifests on a branch of the fork and opens the pull request. A token that can write only to the fork cannot open it: the answer is then the
link that does. The first version of a channel is always sent by the owner.
Every command prints {"result", "text"} and exits 0: the caller acts on `result` (also written to GITHUB_OUTPUT). Standard library only. docs/agenti/packaging.md."""
from __future__ import annotations

import argparse
import calendar
import json
import os
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

REPO, OWNER = "mzCommons/mzlab", "Freeesta"
GITHUB, STORE = "https://api.github.com", "https://manage.devcenter.microsoft.com"
UPSTREAM, PACKAGE = "microsoft/winget-pkgs", "mzCommons.mzLab"
FOLDER = "manifests/m/mzCommons/mzLab"
# Store submissions on their way to the public; in every other state an open submission waits for a person
MOVING = {"CommitStarted", "PreProcessing", "Certification", "Release", "PendingPublication", "Publishing"}
DONE, QUIET = {"sent", "already"}, {"first", "later"}      # what closes the issue; what needs no issue
WINGET_DAYS = 7      # people review every winget pull request: one version a week is enough, `releases/latest` has the others


def call(method: str, url: str, headers: dict | None = None, data: bytes | None = None) -> tuple[int, dict | list]:
    """HTTP status and JSON body. An HTTP error is an answer too; no answer at all is status 0."""
    req = urllib.request.Request(url, method=method, data=data, headers={"User-Agent": "mzlab-release", **(headers or {})})
    for wait in (5, 20, 0):
        try:
            with urllib.request.urlopen(req, timeout=60) as r:
                return r.status, json.loads(r.read() or b"{}")
        except urllib.error.HTTPError as e:
            if e.code < 500 or not wait or method != "GET":
                try:
                    return e.code, json.loads(e.read() or b"{}")
                except ValueError:
                    return e.code, {}
        except (OSError, ValueError):
            if not wait or method != "GET":
                return 0, {}
        time.sleep(wait)
    return 0, {}


def answer(result: str, text: str) -> dict[str, str]:
    return {"result": result, "text": " ".join(text.split())}


def store(product: str, env: dict, sent: bool = False, call=call, sleep=time.sleep) -> dict[str, str]:
    """Can the Store take a new version now? With `sent`: did the version just sent arrive?"""
    form = {"grant_type": "client_credentials", "client_id": env["AZURE_AD_APPLICATION_CLIENT_ID"], "client_secret": env["AZURE_AD_APPLICATION_SECRET"], "resource": STORE}
    code, body = call("POST", f"https://login.microsoftonline.com/{env['AZURE_AD_TENANT_ID']}/oauth2/token", None, urllib.parse.urlencode(form).encode())
    if code in (400, 401):
        # the error numbers of Microsoft Entra ID, never its message: the message repeats the tenant and the application
        numbers = ", ".join(f"AADSTS{n}" for n in body.get("error_codes", [])) or f"HTTP {code}"
        return answer("key", f"Microsoft refused the key ({numbers}). The client secret has probably expired: make a new one and replace AZURE_AD_APPLICATION_SECRET.")
    if code != 200:
        return answer("error", f"The Microsoft sign-in did not answer (HTTP {code}). Run the workflow store again.")
    auth = {"Authorization": f"Bearer {body['access_token']}"}
    app_url = f"{STORE}/v1.0/my/applications/{product}"
    for attempt in range(10 if sent else 1):
        code, app = call("GET", app_url, auth)
        if code in (401, 403):
            return answer("key", "The key works, but it may not manage this app: in Partner Center the Microsoft Entra application needs the role Manager.")
        if code != 200:
            return answer("error", f"The Store did not give the state of the app (HTTP {code}). Run the workflow store again.")
        if not app.get("lastPublishedApplicationSubmission"):
            return answer("not_live", "The app is not live in the Store yet: the first version is sent by hand in Partner Center.")
        pending = (app.get("pendingApplicationSubmission") or {}).get("id")
        if not pending:
            return answer("sent" if sent else "ready", "No submission is open.")
        code, body = call("GET", f"{app_url}/submissions/{pending}/status", auth)
        status = body.get("status") if code == 200 else None
        if not status:
            return answer("error", f"A submission is open and the Store did not give its state (HTTP {code}). Run the workflow store again.")
        if not sent:
            if status in MOVING:
                return answer("later", f"The previous version is still on its way ({status}): the next release sends the newest one.")
            return answer("open", f"A submission is open in Partner Center ({status}) and waits for a person. Send it or delete it there, then run the workflow store with this version.")
        if status in MOVING - {"CommitStarted"}:
            return answer("sent", f"The Store has the new version ({status}). Certification takes up to three working days.")
        if status not in ("CommitStarted", "PendingCommit"):
            return answer("refused", f"The Store refused the new version ({status}). The reason is in Partner Center.")
        if attempt < 9:
            sleep(30)
    return answer("error", f"The Store still has the new version in the state {status}. Look at the submission in Partner Center.")


def github(token: str, call=call):
    """gh(method, path, body) on the GitHub API with one token."""
    def gh(method: str, path: str, body: dict | None = None):
        headers = {"Authorization": f"Bearer {token}", "Accept": "application/vnd.github+json", "X-GitHub-Api-Version": "2022-11-28"}
        return call(method, f"{GITHUB}/{path}", headers, None if body is None else json.dumps(body).encode())
    return gh


def winget_waits(version: str, read) -> str:
    """Why winget skips this version: another of ours is under review, or the last one went in less than WINGET_DAYS ago. No answer from GitHub = no reason to wait."""
    query = urllib.parse.quote(f"repo:{UPSTREAM} is:pr is:open in:title {PACKAGE}")
    code, found = read("GET", f"search/issues?q={query}&per_page=20")
    for p in found.get("items", []) if code == 200 else []:
        if PACKAGE in p["title"] and not p["title"].endswith(f" {version}"):
            return f"A version is still under review ({p['html_url']}): the next release sends the newest one."
    code, commits = read("GET", f"repos/{UPSTREAM}/commits?path={FOLDER}&per_page=1")
    if code == 200 and commits:
        days = (time.time() - calendar.timegm(time.strptime(commits[0]["commit"]["committer"]["date"], "%Y-%m-%dT%H:%M:%SZ"))) / 86400
        if days < WINGET_DAYS:
            return f"winget got a version {days:.0f} days ago: one every {WINGET_DAYS} days, the next release sends the newest one."
    return ""


def winget(version: str, files: dict[str, str], read, write=None) -> dict[str, str]:
    """`files`: name -> text of the three manifests. `read` and `write` are github() callers; no `write` = no WINGET_TOKEN."""
    code, _ = read("GET", f"repos/{UPSTREAM}/contents/{FOLDER}")
    if code == 404:
        return answer("first", "mzLab is not in winget yet: the owner opens the first pull request by hand.")
    if code != 200:
        return answer("error", f"GitHub did not list the versions in winget (HTTP {code}). Run the workflow packaging again.")
    if read("GET", f"repos/{UPSTREAM}/contents/{FOLDER}/{version}")[0] == 200:
        return answer("already", f"winget already has {version}.")
    wait = winget_waits(version, read)
    if wait:
        return answer("later", wait)
    if write is None:
        return answer("by_hand", f"The files are ready in the artifact packaging-v{version}, but there is no WINGET_TOKEN to send them.")
    code, me = write("GET", "user")
    if code != 200:
        return answer("key", f"GitHub refused WINGET_TOKEN (HTTP {code}). It has probably expired: make a new one and replace it.")
    fork, branch, title = f"{me['login']}/winget-pkgs", f"mzLab-{version}", f"New version: {PACKAGE} version {version}"
    code, info = write("GET", f"repos/{fork}")
    if code != 200:
        return answer("key", f"WINGET_TOKEN does not see the fork {fork} (HTTP {code}).")
    if write("GET", f"repos/{fork}/git/ref/heads/{branch}")[0] != 200:
        # an old fork is good enough: the pull request compares with the common ancestor, and the three files are new
        code, head = write("GET", f"repos/{fork}/git/ref/heads/{info['default_branch']}")
        parent = head["object"]["sha"] if code == 200 else ""
        tree = [{"path": f"{FOLDER}/{version}/{name}", "mode": "100644", "type": "blob", "content": text} for name, text in sorted(files.items())]
        for path, body in (("trees", lambda sha: {"base_tree": sha, "tree": tree}),
                           ("commits", lambda sha: {"message": title, "tree": sha, "parents": [parent]}),
                           ("refs", lambda sha: {"ref": f"refs/heads/{branch}", "sha": sha})):
            if code in (200, 201):
                code, head = write("POST", f"repos/{fork}/git/{path}", body(head.get("sha", parent)))
        if code != 201:
            return answer("key", f"WINGET_TOKEN cannot write to {fork} (HTTP {code}): it needs Contents, read and write, on that repository.")
    query = urllib.parse.urlencode({"state": "open", "head": f"{me['login']}:{branch}"})
    code, found = read("GET", f"repos/{UPSTREAM}/pulls?{query}")
    if code == 200 and found:
        return answer("already", f"The pull request is open: {found[0]['html_url']}")
    note = f"Opened by the release workflow of https://github.com/{REPO}. `winget validate` and a silent installation and removal passed on Windows."
    code, pull = write("POST", f"repos/{UPSTREAM}/pulls", {"title": title, "head": f"{me['login']}:{branch}", "base": "master", "body": note})
    if code == 201:
        return answer("sent", f"Pull request: {pull['html_url']}")
    link = f"https://github.com/{UPSTREAM}/compare/master...{me['login']}:{branch}?" + urllib.parse.urlencode({"expand": 1, "title": title, "body": note})
    return answer("click", f"The files are on the fork. Open this link, press Create pull request, then close this issue: {link}")


def notice(channel: str, version: str, result: str, text: str, run: str, gh) -> str:
    """One open issue per channel: made at the first version that did not go out, closed by the next one that does."""
    if result in QUIET:
        return "nothing to say"
    title = f"{channel}: a release did not go out by itself"
    code, issues = gh("GET", f"repos/{REPO}/issues?state=open&per_page=100&creator=" + urllib.parse.quote("github-actions[bot]"))
    if code != 200:
        return f"GitHub did not list the issues (HTTP {code})"
    number = next((i["number"] for i in issues if i["title"] == title), None)
    if result in DONE:
        if number is None:
            return "nothing to say"
        gh("POST", f"repos/{REPO}/issues/{number}/comments", {"body": f"mzLab {version} went out. {text}"})
        code, _ = gh("PATCH", f"repos/{REPO}/issues/{number}", {"state": "closed", "state_reason": "completed"})
        return f"issue {number} closed (HTTP {code})"
    body = f"mzLab {version} is published. This channel does not have it yet.\n\n{text or 'The run failed before the update: read its log.'}\n\nRun: {run}"
    if number is None:
        page = "microsoft-store.md" if channel == "Microsoft Store" else "packaging.md"
        body += f"\n\nThe steps and the keys are in `docs/agenti/{page}`. The next version that goes out closes this issue."
        code, _ = gh("POST", f"repos/{REPO}/issues", {"title": title, "body": body, "assignees": [OWNER]})
    else:
        code, _ = gh("POST", f"repos/{REPO}/issues/{number}/comments", {"body": body})
    return f"issue {'opened' if number is None else number} (HTTP {code})"


def main(argv: list[str], env=os.environ) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("store", help="state of the app in the Microsoft Store")
    s.add_argument("--product", required=True)
    s.add_argument("--sent", action="store_true", help="after msstore publish: did the version arrive?")
    w = sub.add_parser("winget", help="send the manifests of a version")
    w.add_argument("--version", required=True)
    w.add_argument("--manifests", type=Path, required=True, help="the folder with the three files")
    n = sub.add_parser("notice", help="open, update or close the issue of a channel")
    for name in ("--channel", "--version", "--result"):
        n.add_argument(name, required=True)
    n.add_argument("--text", default="")
    n.add_argument("--run", default="")
    a = ap.parse_args(argv)
    if a.cmd == "notice":
        print(notice(a.channel, a.version, a.result, a.text, a.run, github(env["GH_TOKEN"])))
        return 0
    if a.cmd == "store":
        out = store(a.product, env, a.sent)
    else:
        files = {p.name: p.read_text(encoding="utf-8") for p in a.manifests.glob("*.yaml")}
        if len(files) != 3:
            ap.error(f"expected three manifests in {a.manifests}, found {len(files)}")
        out = winget(a.version, files, github(env["GH_TOKEN"]), github(env["WINGET_TOKEN"]) if env.get("WINGET_TOKEN") else None)
    print(json.dumps(out))
    if env.get("GITHUB_OUTPUT"):
        with open(env["GITHUB_OUTPUT"], "a", encoding="utf-8") as f:
            f.write(f"result={out['result']}\ntext={out['text']}\n")
    if out["result"] not in DONE | QUIET | {"ready"}:
        print(f"::warning::{out['text']}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
