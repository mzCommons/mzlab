#!/usr/bin/env python3
"""Prints, in the job log, the report of the run and the last 60 lines of the log of every FAIL (notte.yml): the cause is readable without downloading the artifact.
A FAIL that is not an e2e (the site build `prepara_sito`, `precompila`, pytest, prova_hr) prints the tail of the log of that stage only.
On a Mac it also prints the crash reports of the system for WebKit, and the system log of the minutes when a page crashed: "Page crashed" in a test log
says nothing of the cause, and a page killed for its memory or closed by the browser leaves no report."""
import json
import re
import subprocess
import sys
import time
from pathlib import Path

OUT = Path(".verifica")
# the report line of a failed stage (verifica.py) -> its logs: only the logs of the stages that failed are printed
STAGES = {"site for the e2e": ("prepara_sito",), "cargo build": ("precompila",), "pytest": ("pytest-cargo", "pytest"), "prova_hr": ("prova_hr",)}


def tail(name: str, n: int = 60) -> None:
    f = OUT / "log" / f"{name}.log"
    print(f"===== {name}")
    print("\n".join(f.read_text(encoding="utf-8", errors="replace").splitlines()[-n:]) if f.exists() else "(no log)")


REPORTS = Path.home() / "Library" / "Logs" / "DiagnosticReports"


def crash_summary(text: str, frames: int = 30) -> str:
    """The lines of a macOS crash report (.ips: one line of JSON, then the JSON body) that tell the cause: exception, termination and the thread that failed."""
    head, _, rest = text.partition("\n")
    h, body = json.loads(head), json.loads(rest)
    out = [f"{h.get('app_name', body.get('procName', '?'))} {h.get('timestamp', '')}"]
    out += [f"{k}: {json.dumps(body[k])[:600]}" for k in ("exception", "termination", "asi", "vmSummary") if body.get(k)]
    n, threads, images = body.get("faultingThread"), body.get("threads", []), body.get("usedImages", [])
    if n is not None and n < len(threads):
        t = threads[n]
        out.append(f"thread {n} {t.get('name') or t.get('queue') or ''}")
        for f in t.get("frames", [])[:frames]:
            i = f.get("imageIndex", -1)
            out.append(f"  {images[i].get('name', '?') if 0 <= i < len(images) else '?'}  {f.get('symbol') or hex(f.get('imageOffset', 0))}")
    return "\n".join(out)


def crashes(folder: Path = REPORTS, most: int = 5) -> None:
    if sys.platform != "darwin" and folder == REPORTS: return
    found = sorted((f for f in folder.glob("*.ips") if "webkit" in f.name.lower()), key=lambda f: f.stat().st_mtime) if folder.is_dir() else []
    print(f"===== WebKit crash reports: {len(found)}")
    for f in found[-most:]:
        try: print(f"--- {f.name}\n{crash_summary(f.read_text(encoding='utf-8', errors='replace'))}")
        except (ValueError, KeyError, TypeError, AttributeError) as e: print(f"--- {f.name}: not readable ({e})")


WHO = " OR ".join(f'process CONTAINS "{p}"' for p in ("WebKit", "WebContent", "Playwright")) + ' OR process == "kernel" OR process == "ReportCrash"'
WHAT = " OR ".join(f'eventMessage CONTAINS[c] "{w}"' for w in ("terminat", "crash", "jetsam", "memorystatus", "memory limit", "unresponsive", "invalid message"))


def crashed_logs(folder: Path) -> list[Path]:
    """The test logs that tell of a crashed page."""
    return [f for f in sorted(folder.glob("*.log")) if "page crashed" in f.read_text(encoding="utf-8", errors="replace").lower()] if folder.is_dir() else []


def system_log(f: Path, run=subprocess.run, most: int = 80) -> None:
    """The system log of the Mac in the 3 minutes before the end of the test that wrote `f`: who ended the page, and why."""
    end = f.stat().st_mtime
    at = lambda t: time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(t))
    print(f"===== system log of {f.stem}, {at(end - 180)} to {at(end + 20)}")
    try:
        r = run(["log", "show", "--start", at(end - 180), "--end", at(end + 20), "--style", "compact", "--predicate", f"({WHO}) AND ({WHAT})"],
                capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=180)
    except (OSError, subprocess.TimeoutExpired) as e: print(f"(not readable: {e})"); return
    print("\n".join(line[:400] for line in r.stdout.splitlines()[-most:]) or f"(empty) {r.stderr[:400]}")


def main() -> int:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")      # the Windows console is cp1252
    reports = [OUT / "ultimo-parte.md", OUT / "ultimo.md"]
    if not (OUT / "ultimo.md").exists():
        print("No .verifica/ultimo.md: verifica.py stopped before writing its report (see the log of the failed step above)")
        return 0
    seen: set[str] = set()
    for rep in (r for r in reports if r.exists()):
        text = rep.read_text(encoding="utf-8", errors="replace")
        print(f"--- {rep.name}")
        print("\n".join(l[:2000] for l in text.splitlines()))
        fails = [m.group(1) for m in re.finditer(r"^- FAIL +(.+)$", text, re.M)]
        print(f"{len(fails)} FAIL")
        for line in fails:
            name = line.split()[0]
            if name.startswith("e2e") and name not in seen:
                seen.add(name); tail(name)
        for line in fails:
            for prefix, logs in STAGES.items():
                for st in logs if line.startswith(prefix) else ():
                    if st not in seen and (OUT / "log" / f"{st}.log").exists():
                        seen.add(st); tail(st)
    crashes()
    if sys.platform == "darwin":
        for f in crashed_logs(OUT / "log")[:5]: system_log(f)
    return 0


if __name__ == "__main__":
    sys.exit(main())
