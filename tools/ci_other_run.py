"""Makes a required check wait for a workflow it cannot name in `needs:`: `ci_other_run.py WORKFLOW SHA` ends 0 only when the newest pull request run of WORKFLOW on SHA is green.
The job `browser` of test.yml calls it for desktop.yml (page + shim + native engine, Windows build): GitHub merges as soon as the required checks are green, so a red of another
workflow was merged unseen. A run that skips its jobs ends green. No run after GRACE seconds, a red or cancelled run, or LIMIT seconds without an end: exit 1.
After a rerun of WORKFLOW turned green, rerun the failed `browser` job too."""
import sys
import time
import urllib.parse
from typing import Callable

from ci_same_commit import Api, api

POLL, GRACE, LIMIT = 30, 300, 80 * 60


def newest(workflow: str, sha: str, get: Api) -> dict | None:
    q = urllib.parse.urlencode({"head_sha": sha, "event": "pull_request", "per_page": 20})
    runs = [r for r in get(f"actions/workflows/{workflow}/runs?{q}").get("workflow_runs", []) if r.get("head_sha") == sha]
    return max(runs, key=lambda r: r["id"], default=None)


def wait(workflow: str, sha: str, get: Api | None = None, sleep: Callable[[float], None] = time.sleep) -> bool:
    get = get or api
    waited, said = 0, ""
    while True:
        try:
            run = newest(workflow, sha, get)
            state = f"{run['status']} {run.get('conclusion') or ''} {run.get('html_url', '')}".strip() if run else "no run yet"
        except Exception as e:  # noqa: BLE001 - a failed answer is asked again until the limit
            run, state = {"status": "unknown"}, f"no answer ({e})"
        if state != said:
            print(f"{workflow} on {sha[:12]}: {state}", flush=True)
            said = state
        if run and run["status"] == "completed":
            return run.get("conclusion") == "success"
        if waited >= (LIMIT if run else GRACE):
            print(f"gave up after {waited} s")
            return False
        sleep(POLL)
        waited += POLL


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print("usage: ci_other_run.py WORKFLOW SHA", file=sys.stderr)
        return 2
    if wait(argv[1], argv[2]):
        return 0
    print(f"::error::{argv[1]} is not green on this commit: it is no required check of its own, this job stands for it. Fix it, or rerun it and then this job.")
    return 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
