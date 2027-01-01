"""What notte.yml runs: the whole night, some e2e by name, or only the red tests of a past run on the current commit.
`python3 tools/ci_night_plan.py` reads SOLO (e2e names, comma separated) and REDS_OF (a run id of notte.yml) and writes to $GITHUB_OUTPUT the matrices
`pytest`, `browser` and `completa` (JSON, empty = the job is skipped) and `compare` (the readers against the last version: every whole night, and after it was red). The reds are read from the logs of the failed jobs, so nothing has to be typed.
A job of that run that was cancelled or stopped before its report runs whole again: its reds are not known. A run with no red job is refused (exit 1)."""
import json
import os
import re
import sys
import urllib.error
import urllib.request

from verifica import NEEDS

PARTS = {"ubuntu-latest": 2, "macos-latest": 6, "windows-latest": 5}          # of the unit tests: each job well inside its limit (tools/ci_pytest_meta.py)
PYTEST = [("macos-latest", "3.11"), ("macos-latest", "3.14"), ("windows-latest", "3.11"), ("windows-latest", "3.14"), ("ubuntu-latest", "3.14")]      # Linux 3.11 runs in test.yml
BROWSER = [("ubuntu-latest", "firefox"), ("macos-latest", "webkit"), ("windows-latest", "chromium")]
E2E_PARTS = 5
COMPARE = "readers against the last version"      # the name of the job, here and in release.yml
STAMP = re.compile(r"^\S+Z ", re.M)          # the time GitHub writes before each line of a log


def full() -> dict:
    return {"pytest": [{"os": o, "python": p, "part": f"{k}/{PARTS[o]}", "tests": "tests"} for o, p in PYTEST for k in range(1, PARTS[o] + 1)],
            "browser": [{"os": o, "browser": b, "only": ""} for o, b in BROWSER],
            "completa": [{"part": f"{k}/{E2E_PARTS}", "only": ""} for k in range(1, E2E_PARTS + 1)], "compare": True}


def named(names: str) -> dict:
    """The e2e `names` on Chromium with the complete site and on the three other browsers, whose jobs may have to build their own site, with no optional .wasm module
    (job `sito` red): a test that needs one would only skip there, and a skip counts as red."""
    names = ",".join(sorted({n.strip().removesuffix(".py") for n in names.split(",") if n.strip()}))
    if not re.fullmatch(r"e2e\w*(,e2e\w*)*", names):
        raise SystemExit(f"solo wants e2e names, comma separated, not {names!r}")
    light = ",".join(n for n in names.split(",") if "wasm" not in NEEDS.get(n, ()))
    return {"pytest": [], "browser": [{"os": o, "browser": b, "only": light} for o, b in BROWSER] if light else [], "completa": [{"part": "named", "only": names}]}


def red_e2e(log: str) -> list[str]:
    """The e2e of the FAIL lines of the report verifica.py prints (in the log twice: the set counts them once)."""
    return sorted(set(re.findall(r"^- FAIL +(e2e\w*)", STAMP.sub("", log), re.M)))


def other_red(log: str) -> bool:
    """A FAIL of the report that is not an e2e (syntax, texts, the site build): only the whole part runs it."""
    return bool(re.search(r"^- FAIL +(?!e2e\w*\b)", STAMP.sub("", log), re.M))


def red_files(log: str) -> list[str]:
    """The test files of the FAILED and ERROR lines of pytest's summary (whole files: a parameter in a test id may hold spaces)."""
    return sorted(set(re.findall(r"^(?:FAILED|ERROR) (tests/[\w/]+\.py)", STAMP.sub("", log), re.M)))


def reds(jobs: list[dict], log) -> dict:
    """The three matrices for the red jobs of a run; `log(job)` gives the text of a job's log."""
    out = {"pytest": [], "browser": [], "completa": []}
    e2e: set[str] = set()
    for j in jobs:
        if j["conclusion"] not in ("failure", "cancelled", "timed_out"):
            continue
        if j["name"] == COMPARE:
            out["compare"] = True
            continue
        m = re.fullmatch(r"(pytest|browser|completa) \((.+)\)", j["name"])
        if not m:
            continue
        kind, args = m[1], [a.strip() for a in m[2].split(",")]
        text = log(j) if j["conclusion"] == "failure" else ""
        if kind == "pytest":
            files = red_files(text)
            part = args[2] if "/" in args[2] else {"a": "1/2", "b": "2/2"}.get(args[2], "1/1")
            out["pytest"].append({"os": args[0], "python": args[1], "part": "1/1" if files else part, "tests": " ".join(files) or "tests"})
        elif kind == "browser":
            out["browser"].append({"os": args[0], "browser": args[1], "only": "" if other_red(text) else ",".join(red_e2e(text))})
        elif red_e2e(text) and not other_red(text):
            e2e.update(red_e2e(text))
        elif re.fullmatch(r"\d+/\d+", args[0]):
            out["completa"].append({"part": args[0], "only": ""})
    if e2e:
        out["completa"].insert(0, {"part": "reds", "only": ",".join(sorted(e2e))})
    return out


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *a, **k):
        return None


def _get(path: str) -> bytes:
    """GitHub API. A log is a redirect to a signed address of the storage, which refuses a request that also carries our token."""
    base = os.environ.get("GITHUB_API_URL", "https://api.github.com")
    req = urllib.request.Request(f"{base}/repos/{os.environ['GITHUB_REPOSITORY']}/{path}",
                                 headers={"Authorization": f"Bearer {os.environ['GITHUB_TOKEN']}", "Accept": "application/vnd.github+json"})
    try:
        with urllib.request.build_opener(_NoRedirect).open(req, timeout=60) as r:
            return r.read()
    except urllib.error.HTTPError as e:
        if e.code not in (301, 302, 307, 308):
            raise
        with urllib.request.urlopen(e.headers["Location"], timeout=120) as r:
            return r.read()


def of_run(run: str) -> dict:
    if not run.isdigit():
        raise SystemExit(f"reds_of wants the number of a run, not {run!r}")
    if not json.loads(_get(f"actions/runs/{run}"))["path"].startswith(".github/workflows/notte.yml"):
        raise SystemExit(f"run {run} is not a run of notte.yml")
    jobs, page = [], 1
    while True:
        got = json.loads(_get(f"actions/runs/{run}/jobs?per_page=100&page={page}"))["jobs"]
        jobs += got
        if len(got) < 100:
            break
        page += 1
    return reds(jobs, lambda j: _get(f"actions/jobs/{j['id']}/logs").decode("utf-8", "replace"))


def main() -> int:
    solo, run = os.environ.get("SOLO", "").strip(), os.environ.get("REDS_OF", "").strip()
    if solo and run:
        raise SystemExit("give solo or reds_of, not both")
    plan = named(solo) if solo else of_run(run) if run else full()
    if not any(plan.values()):
        raise SystemExit(f"run {run} has no red job: nothing to run again")
    lines = [f"{k}={json.dumps({'include': plan[k]}) if plan.get(k) else ''}" for k in ("pytest", "browser", "completa")] + [f"compare={'yes' if plan.get('compare') else ''}"]
    print(json.dumps(plan, indent=1))
    if os.environ.get("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as f:
            f.write("\n".join(lines) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
