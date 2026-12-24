"""tools/ci_stampa_falliti.py: the failed tests and stages are readable in the job log, without the artifact."""
import json
import subprocess
import sys
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "tools" / "ci_stampa_falliti.py"


def run(tmp_path, report, logs):
    (tmp_path / ".verifica" / "log").mkdir(parents=True)
    (tmp_path / ".verifica" / "ultimo.md").write_text(report, encoding="utf-8")
    for n, t in logs.items():
        (tmp_path / ".verifica" / "log" / f"{n}.log").write_text(t, encoding="utf-8")
    return subprocess.run([sys.executable, str(SCRIPT)], cwd=tmp_path, capture_output=True, text=True, encoding="utf-8").stdout


def test_failed_e2e_and_site_build_tails_are_printed(tmp_path):
    out = run(tmp_path, "# Verifica: 2 FAIL\n\n- FAIL e2e_a (3 s): x\n- OK   e2e_b\n- FAIL site for the e2e (tools/prepara_sito.py) (362 s): see log\n",
              {"e2e_a": "line-a\n", "e2e_b": "NOT-PRINTED\n", "prepara_sito": "cargo exploded\n", "prova_hr": "NOT-PRINTED-HR\n"})
    assert "===== e2e_a" in out and "line-a" in out and "cargo exploded" in out and "NOT-PRINTED" not in out


def test_no_report_is_said(tmp_path):
    r = subprocess.run([sys.executable, str(SCRIPT)], cwd=tmp_path, capture_output=True, text=True)
    assert r.returncode == 0 and "No .verifica/ultimo.md" in r.stdout


def test_a_mac_crash_report_gives_the_cause_and_the_failed_thread(tmp_path):
    body = {"exception": {"type": "EXC_BREAKPOINT", "signal": "SIGTRAP"}, "faultingThread": 1, "usedImages": [{"name": "JavaScriptCore"}],
            "threads": [{"frames": [{"imageIndex": 0, "symbol": "NOT-PRINTED"}]}, {"name": "worker", "frames": [{"imageIndex": 0, "symbol": "grow"}, {"imageIndex": 0, "imageOffset": 255}]}]}
    (tmp_path / "com.apple.WebKit.WebContent-1.ips").write_text('{"app_name": "WebContent"}\n' + json.dumps(body, indent=1), encoding="utf-8")
    (tmp_path / "com.apple.WebKit.WebContent-2.ips").write_text("cut", encoding="utf-8")
    (tmp_path / "other-1.ips").write_text("NOT-PRINTED", encoding="utf-8")
    code = f"import sys, pathlib; sys.path.insert(0, {str(SCRIPT.parent)!r}); import ci_stampa_falliti as c; c.crashes(pathlib.Path({str(tmp_path)!r}))"
    out = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, encoding="utf-8", check=True).stdout
    assert "crash reports: 2" in out and "EXC_BREAKPOINT" in out and "thread 1 worker" in out and "JavaScriptCore  grow" in out and "0xff" in out
    assert "not readable" in out and "NOT-PRINTED" not in out


def test_a_crashed_page_gives_the_system_log_of_its_minutes(tmp_path):
    (tmp_path / "e2e_a.log").write_text("Error: Page crashed\n", encoding="utf-8")
    (tmp_path / "e2e_b.log").write_text("ok\n", encoding="utf-8")
    code = f"""import sys, pathlib, subprocess; sys.path.insert(0, {str(SCRIPT.parent)!r}); import ci_stampa_falliti as c
def fake(cmd, **k):
    print(cmd[0], cmd[1], cmd[2], cmd[4]); assert "jetsam" in cmd[-1]
    return subprocess.CompletedProcess(cmd, 0, "WebContent ended: memory limit", "")
def absent(cmd, **k): raise FileNotFoundError("log")
for f in c.crashed_logs(pathlib.Path({str(tmp_path)!r})): c.system_log(f, fake); c.system_log(f, absent)"""
    out = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, encoding="utf-8", check=True).stdout
    assert "log show --start --end" in out and "system log of e2e_a" in out and "memory limit" in out and "not readable" in out and "e2e_b" not in out
