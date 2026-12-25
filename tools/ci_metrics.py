#!/usr/bin/env python3
"""Statistics of the CI bottlenecks: one JSONL line per event, no log text, no personal data.

Used by .github/workflows/stat-ci.yml (the `registra-*` commands, one event per call) and by hand (`riepilogo`).
Standard library only. The data file `eventi.jsonl` lives on the orphan branch `stat-ci` (docs/agenti/ci-fast.md).

    python3 tools/ci_metrics.py registra-run --event E.json --new N.jsonl   # workflow_run completed: run + failed jobs
    python3 tools/ci_metrics.py registra-pr-recenti --data-file D.jsonl --new N.jsonl   # polled: PRs opened/closed/merged and pushed heads, read from the API
    python3 tools/ci_metrics.py registra-conflitti --event E.json --data-file D.jsonl --new N.jsonl   # push to main: new `dirty` PRs
    python3 tools/ci_metrics.py registra-recenti --data-file D.jsonl --new N.jsonl --cursor C.json   # scheduled: runs completed after the cursor + runner load
    python3 tools/ci_metrics.py registra-coda --new N.jsonl                  # snapshot of the open PRs (behind, dirty, green and waiting, oldest)
    python3 tools/ci_metrics.py accoda N.jsonl --data-file D.jsonl [--cursor C.json]   # append without duplicates (every line gets `v`)
    python3 tools/ci_metrics.py riempi-verde --data-file D.jsonl [--maximum 30]    # best-effort backfill of verde_a_unione_s (rewrites D in place)
    python3 tools/ci_metrics.py compatta --data-file D.jsonl [--days 14]          # drop the heavy fields of old rows
    python3 tools/ci_metrics.py esporta [--data-file D.jsonl] [--out DIR]           # one CSV per row type + giornaliero-coo.csv
    python3 tools/ci_metrics.py percorso [--data-file D.jsonl] [--da YYYY-MM-DD]    # push -> last required check of merged PRs, by PR type
    python3 tools/ci_metrics.py denials --data-file D.jsonl                       # exit 3 when the API denied three polls within the last hour (persistent failure)
    python3 tools/ci_metrics.py riepilogo [--data-file D.jsonl] [--da YYYY-MM-DD]   # default data: every events file of origin/stat-ci
"""
from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import sys
import time
from collections import Counter, defaultdict
from datetime import datetime, timedelta, timezone

import ci_metrics_data as dati_ci
import ci_metrics_api as ghapi
from ci_metrics_api import ApiDenied, api_get, denied_wait, warn  # noqa: F401
import ci_metrics_file as file_ci
import ci_metrics_day as giorno_ci
from ci_metrics_day import pr_recent_rows as _recent
from ci_metrics_file import active, branch_events, leggi, read_all, segmenti  # noqa: F401

# Estimated minutes lost for the events that have no measured duration (printed with the summary).
CONFLICT_S = 900
FUSIONE_S = 300
RILETTURA_S = 60
OK = ("success", "skipped", "neutral")
KEY = ("tipo", "run_id", "run_attempt", "job", "pr", "azione", "sha", "k")
TIMEOUT_S = 240       # a cancelled job running at least this long, inside a run that was not cancelled, is counted as a timeout
VERSION = 1        # field `v` of every line; bump when a field changes meaning

# Category of a failed job from the name of its failed step (no log is read).
CATEGORIE = [
    ("aggregato", r"^Every .* job passed"),      # rust-ok: red only because another job is red or cancelled, so it is not a cause of its own
    ("soglia", r"soglie|controlla\.py|size limit|limits|threshold"),
    ("lint", r"lint|clippy|fmt|format|tsc|syntax|machete|deny|globals|i18n|sources"),
    ("test", r"test|e2e|smoke|pytest|guards|parity|verifica|determinism"),
]


def ts(iso: str | None) -> datetime | None:
    return datetime.fromisoformat(iso.replace("Z", "+00:00")) if iso else None


def secs(a: str | None, b: str | None) -> int | None:
    if not a or not b:
        return None
    return max(0, int((ts(b) - ts(a)).total_seconds()))


def adesso() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def category(job: dict, run_annullato: bool = False) -> tuple[str, str | None]:
    """(category, failed step name) of a job that did not succeed; `run_annullato`: the whole run was cancelled (concurrency)."""
    if job.get("conclusion") == "timed_out":
        return "timeout", None
    stop = ("failure", "timed_out", "cancelled") if job.get("conclusion") == "cancelled" else ("failure", "timed_out")
    passo = next((s["name"] for s in job.get("steps", []) if s.get("conclusion") in stop), None)
    if job.get("conclusion") == "cancelled":
        # a job cancelled while its run went on (or after a long run) hit its own timeout, e.g. a stuck npx install; a short one was replaced by a newer push
        long = (secs(job.get("started_at"), job.get("completed_at")) or 0) >= TIMEOUT_S
        return ("timeout" if long and not run_annullato else "annullato"), passo
    for name, rx in CATEGORIE:
        if passo and re.search(rx, passo, re.I):
            return name, passo
    return "altro", passo


def run_rows(event: dict, api=api_get, fetch=dati_ci.download) -> list[dict]:
    return run_obj_rows(event["workflow_run"], api, fetch)


def run_obj_rows(run: dict, api=api_get, fetch=dati_ci.download) -> list[dict]:
    jobs = api(f"/actions/runs/{run['id']}/jobs?per_page=100")["jobs"]
    pr = ((run.get("pull_requests") or [{}])[0]).get("number")
    base = {"pr": pr, "sha": run["head_sha"], "run_id": run["id"], "run_attempt": run.get("run_attempt", 1)}
    durations = {j["name"]: secs(j["started_at"], j["completed_at"]) or 0 for j in jobs}
    code = [secs(j["created_at"], j["started_at"]) or 0 for j in jobs]
    out = [{"ts_utc": run["updated_at"], "tipo": "run", "workflow": run["name"], "esito": run["conclusion"],
            "main": run.get("head_branch") == "main", "durata_s": secs(run.get("run_started_at"), run["updated_at"]),
            "attivo_s": sum(durations.values()), "coda_s": max(code, default=0), "jobs": durations, **base}]
    for j in jobs:
        if j.get("status") == "completed" and j.get("conclusion") not in OK:
            cat, passo = category(j, run.get("conclusion") == "cancelled")
            out.append({"ts_utc": j["completed_at"], "tipo": "job_fallito", "workflow": run["name"], "job": j["name"],
                        "esito": j["conclusion"], "durata_s": durations[j["name"]], "categoria": cat, "passo": passo, **base})
    out += dati_ci.job_rows(run, jobs, base) + dati_ci.cache_rows(run, jobs, base, fetch)
    if run.get("conclusion") == "cancelled":
        out += dati_ci.cancel_row(run, jobs, base, api)
    if run["name"] == "test":
        out += dati_ci.junit_rows(run, base, api, fetch) + dati_ci.wasm_rows(run, base, api, fetch)
    return out


def recent_rows(data: str, api=api_get, fetch=dati_ci.download, ora: datetime | None = None, massimo: int = 40) -> tuple[list[dict], str]:
    """Rows of the runs completed after the cursor (`cursore.json` next to the data file), oldest first, plus the runner load; returns the new cursor too."""
    ora = ora or dati_ci.adesso_dt()
    cur = os.path.join(os.path.dirname(data) or ".", "cursore.json")
    try:
        with open(cur, encoding="utf-8") as f:
            last = json.load(f)["ultimo"]
    except (OSError, KeyError, ValueError):
        last = (ora - timedelta(hours=2)).strftime("%Y-%m-%dT%H:%M:%SZ")
    since = (ts(last) - timedelta(hours=6)).strftime("%Y-%m-%d")
    runs = []
    for page in (1, 2, 3):
        r = api(f"/actions/runs?status=completed&created=>={since}&per_page=100&page={page}").get("workflow_runs", [])
        runs += [x for x in r if x["name"] in dati_ci.WORKFLOW_MISURATI and x["updated_at"] > last]
        if len(r) < 100:
            break
    runs = sorted(runs, key=lambda x: x["updated_at"])[:massimo]
    out, done = [], last
    for run in runs:
        try:
            out += run_obj_rows(run, api, fetch)
        except ApiDenied as e:
            warn(f"registra-recenti: stopped before run {run['id']}: {e}")
            return out, min(done, ghapi.second_before(run["updated_at"]))      # strictly older: a tie must not lose the denied run
        done = run["updated_at"]
    stamp = ora.strftime("%Y-%m-%dT%H:%M:%SZ")  # one `carico` row per 10-minute bucket: skip the ~100 job reads when it is already recorded
    if not any(r.get("tipo") == "carico" and r.get("k") == stamp[:15] for r in read_all(data)):
        try:
            out += dati_ci.load_rows(api, stamp)
        except ApiDenied as e:
            warn(f"runner load not read: {e}")
    return out, done


CAUSE_COMMIT = [("merge di main", r"Merge .*\bmain\b"), ("limite", r"limit|soglia|tetto|size|budget"),
                ("fmt/clippy", r"fmt|clippy|format|lint")]


def cause_commit(n: int, api) -> dict[str, int]:
    """Commits after the first of PR `n`, counted by cause from the title only."""
    out: Counter = Counter()
    for c in api(f"/pulls/{n}/commits?per_page=100")[1:]:
        title = c["commit"]["message"].split("\n")[0]
        if title.startswith("Merge pull request"):
            continue
        out[next((k for k, rx in CAUSE_COMMIT if re.search(rx, title, re.I)), "altro")] += 1
    return dict(out)


def green_at(sha: str, api) -> str | None:
    """Time at which the last check of `sha` finished, when all the latest checks passed; None otherwise.
    The `registra` job of stat-ci is left out: the event being recorded is that job itself, still running."""
    latest = {}
    for c in sorted(api(f"/commits/{sha}/check-runs?per_page=100")["check_runs"], key=lambda c: c["id"]):
        if c["name"] != "registra":
            latest[c["name"]] = c
    if not latest or any(c["status"] != "completed" or c["conclusion"] not in OK for c in latest.values()):
        return None
    return max(c["completed_at"] for c in latest.values())


def pr_rows(event: dict, api=api_get) -> list[dict]:
    pr, action = event["pull_request"], event["action"]
    row = {"tipo": "pr", "pr": pr["number"], "sha": pr["head"]["sha"]}
    if action in ("opened", "reopened"):
        return [{"ts_utc": pr["created_at"] if action == "opened" else adesso(), "azione": "aperta" if action == "opened" else "riaperta", **row}]
    if action == "synchronize":
        return [{"ts_utc": adesso(), "azione": "push", **dati_ci.forma_commit(pr["head"]["sha"], api), **row}]
    if action != "closed":
        return []
    fine = pr.get("merged_at") or pr["closed_at"]
    row |= {"ts_utc": fine, "azione": "unita" if pr.get("merged") else "chiusa", "aperta_s": secs(pr["created_at"], fine), "commit_n": pr.get("commits"),
             "cause_commit": (cause := cause_commit(pr["number"], api)), "merge_main": cause.get("merge di main", 0)}
    row |= dati_ci.forma_pr(pr["number"], pr, api, file_pr)
    if pr.get("merged"):
        row["verde_a_unione_s"] = secs(green_at(pr["head"]["sha"], api), fine)
    return [row]


def pr_recent_rows(data: str, api=api_get, ora: datetime | None = None, ore: int = 24) -> list[dict]:
    return _recent(data, pr_rows, api, ora, ore)


def fill_green(righe: list[dict], api=api_get, massimo: int = 30) -> int:
    """Best effort: fill `verde_a_unione_s` of merged-PR rows that lack it, at most `massimo` rows per call (one API call each).
    A row is tried once: `verde_provato` marks it, whether or not the checks of its head are still readable."""
    fatte = 0
    for r in righe:
        if fatte >= massimo:
            break
        if r.get("tipo") != "pr" or r.get("azione") != "unita" or r.get("verde_a_unione_s") is not None or r.get("verde_provato") or not r.get("sha"):
            continue
        fatte += 1
        r["verde_provato"] = True
        try:
            r["verde_a_unione_s"] = secs(green_at(r["sha"], api), r["ts_utc"])
        except ApiDenied as e:
            del r["verde_provato"]      # a denied read says nothing about the row: untried for the next poll
            fatte -= 1
            warn(f"riempi-verde: stopped after {fatte} rows: {e}")
            break
        except Exception:
            pass
    return fatte


def state_conflicts(data: str) -> dict[int, bool]:
    stato: dict[int, bool] = {}
    for r in read_all(data):
        if r["tipo"] in ("conflitto", "conflitto_risolto"):
            stato[r["pr"]] = r["tipo"] == "conflitto"
    return stato


def file_pr(n: int, api) -> set[str]:
    out: set[str] = set()
    for page in (1, 2, 3):
        fs = api(f"/pulls/{n}/files?per_page=100&page={page}")
        out |= {f["filename"] for f in fs}
        if len(fs) < 100:
            break
    return out


def conflict_rows(event: dict, data: str, api=api_get, wait=time.sleep, provare: bool = False) -> list[dict]:
    if event.get("ref") != "refs/heads/main":
        return []
    sha = event["after"]
    try:
        commit = api(f"/commits/{sha}")
    except ApiDenied as e:
        warn(f"conflict row skipped for {sha[:7]}: {e}")
        return []
    main_file = {f["filename"] for f in commit.get("files", [])}
    m = re.search(r"Merge pull request #(\d+)|\(#(\d+)\)", commit["commit"]["message"])
    unit = int(m.group(1) or m.group(2)) if m else None
    prima = state_conflicts(data)

    def sporco(n: int) -> bool:
        for _ in range(4):
            d = api(f"/pulls/{n}")
            if d.get("mergeable") is not None:
                break
            wait(2)
        return d.get("mergeable_state") == "dirty"

    def row(n: int, common: list[str]) -> dict:
        true = dati_ci.file_conflict(n) if provare else []
        return {"ts_utc": adesso(), "tipo": "conflitto", "pr": n, "sha": sha, "pr_unita": unit,
                "file_comuni": common[:5], "n_file_comuni": len(common), "file_conflitto": true}

    out, doubts = [], []
    for p in api("/pulls?state=open&per_page=100"):
        n = p["number"]
        dirty = sporco(n)
        if dirty and not prima.get(n):
            common = sorted(file_pr(n, api) & main_file)
            if common:
                out.append(row(n, common))
            else:
                doubts.append(n)
        elif not dirty and prima.get(n):
            out.append({"ts_utc": adesso(), "tipo": "conflitto_risolto", "pr": n, "sha": sha})
    # Dirty with no file in common may be a transient GitHub state: it counts only if still dirty a minute later.
    if doubts:
        wait(RILETTURA_S)
        out += [row(n, []) for n in doubts if sporco(n)]
    return out


def chiave(r: dict) -> tuple:
    return tuple(r.get(k) for k in KEY)


def enqueue(righe: list[dict], data: str) -> int:
    seen = {chiave(r) for r in read_all(data)}
    new = [{"v": VERSION, **r} for r in righe if chiave(r) not in seen]
    with open(active(data), "a", encoding="utf-8") as f:
        for r in new:
            f.write(json.dumps(r, ensure_ascii=False, separators=(",", ":")) + "\n")
    return len(new)


def advance_cursor(nuovo: str, attuale: str) -> None:
    """Copy cursor file `nuovo` over `attuale` unless it is older: polls on push and on schedule run concurrently."""
    try:
        with open(attuale, encoding="utf-8") as f:
            old = json.load(f)["ultimo"]
        with open(nuovo, encoding="utf-8") as f:
            if old >= json.load(f)["ultimo"]:
                return
    except (OSError, KeyError, ValueError):
        pass
    shutil.copyfile(nuovo, attuale)


def hm(s: float) -> str:
    s = int(s)
    return f"{s // 3600}h{s % 3600 // 60:02d}"


def media(v: list) -> float:
    v = [x for x in v if x is not None]
    return sum(v) / len(v) if v else 0


def colli(ev: list[dict]) -> list[tuple[str, int, int]]:
    """(label, count, estimated seconds lost) per bottleneck."""
    voci: dict[str, list[int]] = defaultdict(lambda: [0, 0])

    def total(name, n, perso):
        voci[name][0] += n
        voci[name][1] += perso

    runs = [r for r in ev if r["tipo"] == "run"]
    for r in ev:
        if r["tipo"] == "job_fallito" and r["categoria"] != "annullato":
            total(f"job failed: {r['job']} [{r['categoria']}]", 1, r.get("durata_s") or 0)
    for r in runs:
        if r.get("run_attempt", 1) > 1:
            total(f"re-run of {r['workflow']}", 1, r.get("durata_s") or 0)
        if r.get("coda_s"):
            total(f"queue wait: {r['workflow']}", 1, r["coda_s"])
    per_pr = defaultdict(list)
    for r in runs:
        if r["workflow"] == "test" and r.get("pr") and r.get("run_attempt", 1) == 1:
            per_pr[r["pr"]].append(r.get("durata_s") or 0)
    for durations in per_pr.values():
        if len(durations) > 1:
            total("CI redone (test runs after the first, per PR)", len(durations) - 1, sum(sorted(durations)[:-1]))
    for r in ev:
        if r["tipo"] == "conflitto":
            fs = r.get("file_comuni") or []
            for f in fs or ["(no file in common)"]:
                total(f"conflicts: {f}", 1, CONFLICT_S // max(1, len(fs)))
        if r["tipo"] == "pr" and r.get("merge_main"):
            total("merges of main into the PR branch", r["merge_main"], r["merge_main"] * FUSIONE_S)
        if r["tipo"] == "pr" and r.get("verde_a_unione_s"):
            total("wait between green CI and merge", 1, r["verde_a_unione_s"])
    return sorted(((k, v[0], v[1]) for k, v in voci.items()), key=lambda x: -x[2])


def riepilogo(ev: list[dict], da: str | None = None, out=print) -> None:
    if da:
        ev = [r for r in ev if r["ts_utc"][:10] >= da]
    if not ev:
        out("no events")
        return
    out(f"events: {len(ev)}, from {min(r['ts_utc'] for r in ev)} to {max(r['ts_utc'] for r in ev)} (UTC)")
    prs = [r for r in ev if r["tipo"] == "pr"]
    unite = [r for r in prs if r["azione"] == "unita"]
    pr_seen = {r["pr"] for r in prs}
    push = Counter(r["pr"] for r in prs if r["azione"] == "push")
    runs = [r for r in ev if r["tipo"] == "run"]
    ci_pr = defaultdict(lambda: [0, 0, 0])
    for r in runs:
        if r.get("pr"):
            ci_pr[r["pr"]][0] += r.get("durata_s") or 0
            ci_pr[r["pr"]][1] += r.get("coda_s") or 0
            ci_pr[r["pr"]][2] += r["workflow"] == "test" and r.get("run_attempt", 1) == 1
    out("\nPull requests")
    out(f"  opened {sum(r['azione'] in ('aperta', 'riaperta') for r in prs)}, merged {len(unite)}, closed unmerged {sum(r['azione'] == 'chiusa' for r in prs)}")
    out(f"  open to merge: mean {hm(media([r['aperta_s'] for r in unite]))}; green CI to merge: mean {hm(media([r.get('verde_a_unione_s') for r in unite]))}")
    out(f"  pushes per PR: mean {media(list(push.values())):.1f}; test runs per PR: mean {media([v[2] for v in ci_pr.values()]):.1f}; "
        f"CI duration per PR: mean {hm(media([v[0] for v in ci_pr.values()]))}, of which queue {hm(media([v[1] for v in ci_pr.values()]))}")
    cause: Counter = Counter()
    for r in prs:
        cause.update(r.get("cause_commit") or {})
    chiusi = [r for r in prs if r["azione"] in ("unita", "chiusa")]
    out("  pushes per PR by cause (commits after the first): " + (", ".join(f"{k} {v / len(chiusi):.1f}" for k, v in cause.most_common()) if chiusi else "-"))
    out(f"  merges of main per PR (closed PRs): mean {media([r.get('merge_main') for r in prs if r['azione'] in ('unita', 'chiusa')]):.1f}; PRs seen {len(pr_seen)}")
    fall = [r for r in ev if r["tipo"] == "job_fallito" and r["categoria"] not in giorno_ci.NOT_REAL]
    rosse, views = giorno_ci.prs_with_real_red(ev)
    everything = sum(r["tipo"] == "job_fallito" for r in ev)
    out(f"\nJobs failing most often (real reds only: {everything - len(fall)} of {everything} failed jobs left out as cancelled or aggregate)")
    out(f"  PRs with a real red: {rosse} of {views} ({100 * rosse / views:.0f}%)" if views else "  PRs with a real red: -")
    for (job, cat), n in Counter((r["job"], r["categoria"]) for r in fall).most_common(10):
        out(f"  {n:4d}  {job} [{cat}]")
    times = defaultdict(list)
    for r in runs:
        for name, d in (r.get("jobs") or {}).items():
            times[name].append(d)
    out("\nMean job time")
    for name, d in sorted(times.items(), key=lambda x: -media(x[1]))[:10]:
        out(f"  {hm(media(d))}  {name} ({len(d)} runs)")
    conf = [r for r in ev if r["tipo"] == "conflitto"]
    out(f"\nConflicts with main: {len(conf)} (PR becoming dirty)")
    for day, n in sorted(Counter(r["ts_utc"][:10] for r in conf).items()):
        out(f"  {day}  {n}")
    for pr, n in Counter(r["pr"] for r in conf).most_common(5):
        out(f"  PR #{pr}: {n}")
    out("\nReds per hour of the day (UTC) and per day")
    ore = Counter(r["ts_utc"][11:13] for r in fall)
    out("  hours: " + (", ".join(f"{h}h:{n}" for h, n in ore.most_common(5)) or "-"))
    out("  days:  " + (", ".join(f"{g}:{n}" for g, n in Counter(r["ts_utc"][:10] for r in fall).most_common(5)) or "-"))
    dati_ci.tabelle(ev, out)
    giorno_ci.queue_table(ev, out)
    out(f"\nTop 10 bottlenecks by estimated time lost (conflict = {CONFLICT_S // 60} min, merge of main = {FUSIONE_S // 60} min; the others are measured)")
    for name, n, perso in colli(ev)[:10]:
        out(f"  {hm(perso):>7}  x{n:<4d} {name}")


def write_rows(path: str, righe: list[dict]) -> None:
    with open(path, "w", encoding="utf-8") as f:
        f.writelines(json.dumps(r, ensure_ascii=False, separators=(",", ":")) + "\n" for r in righe)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("comando", choices=["registra-run", "registra-pr-recenti", "registra-conflitti", "registra-recenti", "registra-coda", "accoda", "compatta", "riempi-verde", "esporta", "riepilogo", "percorso", "denials"])
    ap.add_argument("file", nargs="?", help="accoda: JSONL with the new lines")
    ap.add_argument("--event", default=os.environ.get("GITHUB_EVENT_PATH"))
    ap.add_argument("--data-file", help="events file (default: eventi.jsonl, plus its eventi-YYYY-MM[-N].jsonl parts; riepilogo and esporta: origin/stat-ci)")
    ap.add_argument("--new", help="write the new lines here instead of appending to --data-file")
    ap.add_argument("--cursor", help="registra-recenti: write the new cursor here; accoda: copy this cursor next to --data-file")
    ap.add_argument("--out", default="stat-ci-csv", help="esporta: folder of the CSV files")
    ap.add_argument("--days", type=int, default=14, help="compatta: rows older than this lose their heavy fields")
    ap.add_argument("--da")
    ap.add_argument("--maximum", type=int, default=30, help="riempi-verde: rows tried per call")
    a = ap.parse_args()
    if a.comando in ("riepilogo", "esporta", "percorso"):
        ev = read_all(a.data_file) if a.data_file else branch_events()
        if a.comando == "esporta":
            print("\n".join(dati_ci.export(ev, a.out)))
        elif a.comando == "percorso":
            for tipo, r in dati_ci.critical_path(ev, a.da or "").items():
                print(f"{tipo}: n={r['n']} median {r['mediana']} min, max {r['max']}; slowest jobs: " + ", ".join(f"{n} {m}" for n, m in r["lenti"]))
        else:
            riepilogo(ev, a.da)
        return 0
    data = a.data_file or "eventi.jsonl"
    if a.comando == "denials":
        return ghapi.denials_exit(read_all(data))
    if a.comando == "accoda":
        print(f"{enqueue(leggi(a.file), data)} new lines")
        if a.cursor and os.path.exists(a.cursor):
            advance_cursor(a.cursor, os.path.join(os.path.dirname(data) or ".", "cursore.json"))
        return 0
    if a.comando == "compatta":
        for p in segmenti(data):
            if os.path.getsize(p) < file_ci.LIMIT_B:
                write_rows(p, dati_ci.compact(leggi(p), dati_ci.adesso_dt(), a.days))
        return 0
    if a.comando == "riempi-verde":
        remain = a.maximum
        for p in reversed(segmenti(data)):
            if remain <= 0 or os.path.getsize(p) >= file_ci.LIMIT_B:
                continue
            righe = leggi(p)
            remain -= fill_green(righe, massimo=remain)
            write_rows(p, righe)
        print(f"{a.maximum - remain} rows tried")
        enqueue(ghapi.finish(a.comando), data)
        return 0
    try:
        if a.comando == "registra-recenti":
            righe, cursor = recent_rows(data)
            if a.cursor:
                with open(a.cursor, "w", encoding="utf-8") as f:
                    json.dump({"ultimo": cursor}, f)
        elif a.comando == "registra-coda":
            righe = giorno_ci.queue_rows(api_get, adesso())
        elif a.comando == "registra-pr-recenti":
            righe = pr_recent_rows(data)
        else:
            with open(a.event, encoding="utf-8") as f:
                event = json.load(f)
            righe = {"registra-run": lambda: run_rows(event),
                     "registra-conflitti": lambda: conflict_rows(event, data, provare=True)}[a.comando]()
    except ApiDenied as e:
        # a metrics collector never turns main red: no rows this time, the cursor does not advance, the next poll retries
        warn(f"{a.comando}: no rows recorded ({e})")
        righe = []
    righe += ghapi.finish(a.comando)
    if a.new:
        write_rows(a.new, righe)
    else:
        enqueue(righe, data)
    print(f"{len(righe)} events")
    return 0


if __name__ == "__main__":
    sys.exit(main())
