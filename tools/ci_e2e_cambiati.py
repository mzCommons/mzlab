"""Chooses the e2e of the job `e2e-cambiati` of test.yml: the tests that cover the files a pull request changes, minus what other jobs already run.
`python3 tools/ci_e2e_cambiati.py <base sha> [--shard K/N]` prints what it chose and why, and appends `e2e=<names, comma-separated>` to $GITHUB_OUTPUT (empty: run nothing).
The map from files to tests is `changed_tests` of tools/verifica.py (the `# covers:` header lines of the tests); the smoke tests (job `browser`) and the tests that need the site build, the CI .wasm build (`wasm`), a .dam
or the lab data (sito-e2e and notte.yml) are left out. A core file selects every e2e: the complete round is too long for this job (30 min) and runs in notte.yml, so the job runs the tests the
pull request names itself (the e2e files it adds or changes and the e2e that cover its other files: PR #3924 merged red without them) plus a fixed safety set: tests that cover as many `# covers:` prefixes as the time budget allows (`core_set`, from the allow list tools/ci_e2e_verdi.json: the e2e that passed on the runner in the latest full nightly, with their seconds there; `--verdi <ultimo.md of each shard>` rewrites it from the artifacts `notte-completa-K`).
The job is a matrix of SHARDS parts: `--shard K/N` keeps part K of the choice, split by the nightly seconds so that no part is long; a short choice is all in part 1.
`--built <base> --done NAMES` (job `sito-e2e` of sito-rust.yml, pull requests only) picks the tests left out here because they need the site build or a .wasm (`sito`, `wasm`): that job has both.
It takes those the changed files name, minus `NAMES` (already run there), BUILT_MAX at most: the edited tests first, then those that cover most changed files. The rest goes to the job summary (notte.yml runs it).
`--parts N` (job `browser-site`) appends `parti=<JSON list>` instead, the parts that have a test: the matrix starts a job for those only, none for an empty choice."""
from datetime import datetime, timezone
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import verifica  # noqa: E402

ELSEWHERE = {"sito", "dam", "veri", "wasm"}
GREEN = Path(__file__).resolve().parent / "ci_e2e_verdi.json"   # the e2e that passed on the runner in the latest full nightly, with their seconds there: the only ones the safety set may take
TEST_CAP_S = 30       # a test slower than this is load-sensitive on the shared runner and not a representative
HEAVY = re.compile(r"ketcher|kframe|TPDraw|worker|Pyodide|\.raw|\.wiff", re.I)   # Ketcher, workers and heavy fixtures slow down under the shared runner's load: never in the set
SHARDS = 3            # parts of the job matrix (test.yml `e2e-cambiati`)
SHARD_S = 700         # nightly seconds one part takes before the choice opens the next one; past SHARDS parts the choice is still run whole, spread evenly
UNKNOWN_S = 45        # a test with no nightly time (not on the allow list: slow, heavy or new)
BUILT_MAX = 15        # tests `--built` runs: with 3 at a time and about 1 min each, some 5 min on top of the 16 of `sito-e2e` (timeout 45 min)
BUDGET_S = 600        # sum of the nightly seconds of the safety set; the step took about 1.25x that on the runner, plus ~1.5 min of setup: about 12 min for the job


def needs(n: str) -> set[str]:
    """NEEDS of a test, plus `wasm` for any test that calls build_feat(): without the CI-built mzFinder .wasm it would compile it cold, silently, inside this 30 min job (it cancelled PR jobs)."""
    src = verifica.E2E / f"{n}.py"
    return verifica.NEEDS.get(n, set()) | ({"wasm"} if src.exists() and "build_feat(" in src.read_text(encoding="utf-8") else set())


def core_set() -> tuple[list[str], str]:
    """Safety set for a core file: greedy cover of the `# covers:` prefixes by the cheapest tests (most entries per second) among the allow-listed ones, within BUDGET_S."""
    cost = json.loads(GREEN.read_text(encoding="utf-8"))
    smoke = set(verifica.SMOKE) | set(verifica.SMOKE_CHROMIUM_LINUX)
    by_prefix: dict[str, set[str]] = {}
    for prefix, n in verifica.covers():
        by_prefix.setdefault(prefix, set()).add(n)
    entries = [{n for n in tests if n not in smoke and not needs(n) & ELSEWHERE and cost.get(n, TEST_CAP_S + 1) <= TEST_CAP_S and (verifica.E2E / f"{n}.py").exists()}
               for tests in by_prefix.values()]
    entries = [e for e in entries if e]
    left, used, chosen = list(entries), 0, []
    while left:
        score: dict[str, int] = {}
        for e in left:
            for n in e:
                score[n] = score.get(n, 0) + 1
        best = max(score, key=lambda n: (score[n] / (cost[n] + 1), n))
        if used + cost[best] > BUDGET_S:
            break
        chosen.append(best)
        used += cost[best]
        left = [e for e in left if best not in e]
    return sorted(chosen), f"{len(entries) - len(left)} of {len(entries)} areas covered, {used} s of {BUDGET_S} s"


def write_green(reports: list[Path]) -> int:
    """Rewrite the allow list from the reports (ultimo.md) of the shards of a full nightly: only the lines «- OK e2e_x (12 s)»."""
    green = {m[1]: int(m[2]) for r in reports for m in (re.match(r"- OK +(e2e\w*) \((\d+) s\)", l) for l in r.read_text(encoding="utf-8").splitlines()) if m}
    green = {n: t for n, t in green.items() if t <= TEST_CAP_S and (verifica.E2E / f"{n}.py").exists() and not HEAVY.search((verifica.E2E / f"{n}.py").read_text(encoding="utf-8"))}
    GREEN.write_text(json.dumps(dict(sorted(green.items())), indent=0) + "\n", encoding="utf-8")
    return len(green)


def night_only(name: str) -> bool:
    """A test with `# night only: <why>` (too long for this job's cap, or a measure that needs the machine to itself) is left to notte.yml, also when the pull request changes it."""
    f = verifica.E2E / f"{name}.py"
    return f.exists() and any(line.startswith("# night only: ") for line in f.read_text(encoding="utf-8").split("\n")[:40])


def pick(files: set[str]) -> tuple[list[str], str]:
    """(tests to run, sorted; the plain reason) for the changed files."""
    sel, why = verifica.changed_tests(files)
    smoke = set(verifica.SMOKE) | set(verifica.SMOKE_CHROMIUM_LINUX)
    if sel is None:
        safety, note = core_set()
        named = verifica.named_tests(files)[0]
        own = sorted(n for n in named if n not in smoke and not needs(n) & ELSEWHERE and not night_only(n) and (verifica.E2E / f"{n}.py").exists())
        tests = sorted(set(safety) | set(own))
        return tests, (f"{why}: the complete round is notte.yml's; this job runs the {len(own)} e2e the changed files name ({len(named) - len(own)} more run in the smoke round, sito-e2e or the night)"
                       f" and a safety set of {len(safety)} e2e ({note}): running {len(tests)}")
    if sel == {"-"}:
        return [], why
    left = sorted(n for n in sel if n not in smoke and not needs(n) & ELSEWHERE and not night_only(n))
    gone = len(sel) - len(left)
    note = f"{len(sel)} e2e cover the changed files, {gone} of them run in the smoke round, sito-e2e or the night"
    return left, (note + (f": running {len(left)}" if left else ": nothing left to run"))


def built(files: set[str], done: set[str]) -> tuple[list[str], list[str]]:
    """(to run now, left to the night): the `sito` and `wasm` tests the changed files name, for the job that has the site and the .wasm."""
    named = verifica.named_tests(files)[0] - done - set(verifica.SMOKE) - set(verifica.SMOKE_CHROMIUM_LINUX)
    named = {n for n in named if (verifica.E2E / f"{n}.py").exists() and needs(n) & {"sito", "wasm"}}
    local = {n for n in named if needs(n) & {"dam", "veri"}}   # a method file or the lab data: no runner of a pull request has them
    table = verifica.covers()
    weight = {n: len({f for f in files for prefix, t in table if t == n and f.startswith(prefix)}) for n in named}
    order = sorted(named - local, key=lambda n: (f"tests_e2e/{n}.py" not in files, -weight[n], n))
    return order[:BUILT_MAX], sorted(order[BUILT_MAX:]) + sorted(local)


def write_output(tests: list[str]) -> None:
    out = os.environ.get("GITHUB_OUTPUT")
    if out:
        with open(out, "a", encoding="utf-8") as f:
            f.write(f"e2e={','.join(tests)}\n")


def shard(tests: list[str], k: int, n: int) -> list[str]:
    """Part k (1-based) of n of the chosen tests. As many parts as the nightly seconds ask for (SHARD_S each, n at most), filled heaviest first into the lightest part:
    every test is in exactly one part, the same split for every part of the matrix."""
    cost = json.loads(GREEN.read_text(encoding="utf-8"))
    sec = {t: cost.get(t, UNKNOWN_S) for t in tests}
    used = max(1, min(n, -(-sum(sec.values()) // SHARD_S)))
    parts: list[list[str]] = [[] for _ in range(n)]
    load = [0] * used
    for t in sorted(tests, key=lambda t: (-sec[t], t)):
        i = load.index(min(load))
        parts[i].append(t)
        load[i] += sec[t]
    return sorted(parts[k - 1])


def changed(base: str) -> set[str]:
    """Paths changed between `base` and HEAD (a rename counts both paths)."""
    out = subprocess.run(["git", "diff", "--name-only", "--no-renames", "-z", base, "HEAD"], check=True, capture_output=True, encoding="utf-8").stdout
    return {f for f in out.split("\0") if f}


def fingerprint(tree: bytes, base: str, tests: list[str], image: str) -> str:
    """Only non-runtime project notes may differ. Keep tests, fixtures, tools, modes and workflow definitions."""
    h = hashlib.sha256(json.dumps([base, tests, image], separators=(",", ":")).encode())
    for entry in tree.split(b"\0"):
        if not entry:
            continue
        meta, path = entry.split(b"\t", 1)
        if meta.startswith(b"100644 blob ") and path in {b"AGENTS.md", b".claude/CLAUDE.md", b"README.md", b".github/CONTRIBUTING.md"}:
            continue
        h.update(b"\0" + entry)
    return h.hexdigest()


def api(path: str) -> dict:
    result = subprocess.run(["gh", "api", "repos/{owner}/{repo}/actions/" + path],
                            capture_output=True, check=True, timeout=12)
    return json.loads(result.stdout)


def green(before: str, number: int, shard_id: str, key: str) -> bool:
    """Require a real completed test step, never a skipped job or a chain of reuse."""
    runs = api(f"workflows/test.yml/runs?event=pull_request&head_sha={before}&per_page=5")
    for run in runs["workflow_runs"]:
        if run["head_sha"] != before or run["conclusion"] != "success" or run["event"] != "pull_request":
            continue
        if [p["number"] for p in run["pull_requests"]] != [number]:
            continue
        age = datetime.now(timezone.utc) - datetime.fromisoformat(run["created_at"].replace("Z", "+00:00"))
        if not 0 <= age.total_seconds() < 86400:
            continue
        jobs = api(f"runs/{int(run['id'])}/jobs?per_page=100")
        for job in jobs["jobs"]:
            if job["name"] != f"e2e changed files (chromium) {shard_id}" or job["conclusion"] != "success":
                continue
            if any(s["name"] == "Verified Chromium tests " + key and s["conclusion"] == "success" for s in job["steps"]):
                print(f"Reusing Chromium {shard_id} from successful run {run['id']} at {before}")
                return True
    return False


def reuse(base: str, tests: list[str], shard_id: str) -> bool:
    env = os.environ
    if not tests or env.get("GITHUB_EVENT_NAME") != "pull_request" or not env.get("ImageVersion") or not env.get("PR_NUMBER"):
        return False
    try:
        tree = subprocess.check_output(["git", "ls-tree", "-rz", "HEAD"])
        key = fingerprint(tree, base, tests, env["ImageVersion"])
        with open(env["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
            out.write(f"signature={key}\n")
        before = env.get("PREVIOUS_HEAD", "")
        if env.get("GITHUB_RUN_ATTEMPT") == "1" and re.fullmatch("[0-9a-f]{40}", before):
            return green(before, int(env["PR_NUMBER"]), shard_id, key)
    except (OSError, subprocess.SubprocessError, KeyError, TypeError, ValueError, AttributeError) as exc:
        print(f"No verified prior Chromium result ({type(exc).__name__}). Running this shard.")
    return False


def completed(tests: list[str], report: Path) -> bool:
    """A green run may include allowed skips or known failures. Only actual passes qualify."""
    try:
        lines = report.read_text(encoding="utf-8").splitlines()
    except (OSError, UnicodeError):
        return False
    passed = [m[1] for line in lines if (m := re.fullmatch(r"- OK +([\w-]+)(?: \(\d+ s\))?", line))]
    return bool(tests) and sorted(passed) == sorted(tests)


def main(argv: list[str]) -> int:
    if argv[:1] == ["--proof"]:
        if completed(argv[1].split(","), Path(".verifica/ultimo.md")):
            with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
                out.write("verified=true\n")
        return 0
    if argv[:1] == ["--verdi"]:
        print(f"{write_green([Path(a) for a in argv[1:]])} green tests written")
        return 0
    if argv[:1] == ["--built"]:
        done = set(argv[argv.index("--done") + 1].split(",")) if "--done" in argv else set()
        tests, left = built(changed(argv[1]), done)
        report = f"e2e that need the built site or .wasm, named by the changed files: running {len(tests)}" + (f" ({', '.join(tests)})" if tests else "")
        if left:
            report += f"\nLeft to the night (over the cap of {BUILT_MAX}, or they need local files): {', '.join(left)}"
        print(report)
        if os.environ.get("GITHUB_STEP_SUMMARY"):
            with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as f:
                f.write(report + "\n")
        write_output(tests)
        return 0
    if not argv:
        tests, why = [], "no base commit (not a pull request): nothing to choose"
    else:
        tests, why = pick(changed(argv[0]))
    if "--parts" in argv:
        n = int(argv[argv.index("--parts") + 1])
        full = [k for k in range(1, n + 1) if shard(tests, k, n)]
        print(f"{why}; parts with a test: {full}")
        if os.environ.get("GITHUB_OUTPUT"):
            with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as f:
                f.write(f"parti={json.dumps(full, separators=(',', ':'))}\n")
        return 0
    if "--shard" in argv:
        k, n = (int(x) for x in argv[argv.index("--shard") + 1].split("/"))
        part = shard(tests, k, n)
        why += f"; part {k}/{n}: {len(part)} of {len(tests)}"
        tests = [] if reuse(argv[0], part, f"{k}/{n}") else part
    print(why)
    for n in tests:
        print(f"  {n}")
    write_output(tests)
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
