"""release-start.yml and release.yml: which branch a request in docs/release/RELEASE builds from. The shell of the workflows runs here with a fake `gh`."""
import base64
import os
import shutil
import subprocess
import textwrap
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
pytestmark = pytest.mark.skipif(os.name == "nt" or not shutil.which("bash"), reason="the workflows run this shell on Linux")


def script(workflow, job):
    """The first `run: |` block of a job."""
    lines = (ROOT / ".github/workflows" / workflow).read_text(encoding="utf-8").split("\n")
    at = next(i for i in range(lines.index(f"  {job}:"), len(lines)) if lines[i].strip() == "run: |")
    indent = len(lines[at]) - len(lines[at].lstrip())
    body = []
    for line in lines[at + 1:]:
        if line.strip() and len(line) - len(line.lstrip()) <= indent:
            break
        body.append(line)
    return textwrap.dedent("\n".join(body))


def run(tmp_path, code, gh, **env):
    fake = tmp_path / "gh"
    fake.write_text("#!/bin/bash\n" + gh, encoding="utf-8")
    fake.chmod(0o755)
    base = {"PATH": f"{tmp_path}{os.pathsep}{os.environ['PATH']}", "GITHUB_REPOSITORY": "o/r", "GITHUB_SHA": "0" * 40,
            "GITHUB_OUTPUT": str(tmp_path / "out"), "CALLS": str(tmp_path / "calls")}
    return subprocess.run(["bash", "-c", code], env={**base, **env}, capture_output=True, text=True, timeout=30)


@pytest.mark.parametrize("request_text,ref,publish", [
    ("9.3.0\n", "main", "false"),
    ("9.3.0 publish\n", "main", "true"),
    ("9.3.0 publish release/9.3\n", "release/9.3", "true"),
    ("9.3.1 release/9.3\n", "release/9.3", "false"),
    ("none\n", None, None),
    ("9.3.0 publish release/9.2\n", "error", None),
    ("9.3.0 publish claude/x\n", "error", None),
    ("9.3.0 now\n", "error", None),
    ("9.3.0 publish release/9.3 more\n", "error", None),
])
def test_request(tmp_path, request_text, ref, publish):
    b64 = base64.b64encode(request_text.encode()).decode()
    r = run(tmp_path, script("release-start.yml", "start"), f'if [ "$1" = api ]; then echo {b64}; else echo "$@" >> "$CALLS"; fi\n')
    calls = (tmp_path / "calls").read_text() if (tmp_path / "calls").exists() else ""
    assert (r.returncode != 0) == (ref == "error"), r.stdout + r.stderr
    if ref in (None, "error"):
        assert calls == ""
    else:
        assert f"--ref {ref} " in calls and f"pubblica={publish}" in calls


@pytest.mark.parametrize("ref,ok", [("main", True), ("release/9.3", True), ("release/9.3.0", True), ("release/9.3.1", False), ("release/9.2", False), ("claude/x", False)])
def test_release_takes_main_or_the_branch_of_the_version(tmp_path, ref, ok):
    r = run(tmp_path, script("release.yml", "controllo"), "exit 1\n", GITHUB_EVENT_NAME="workflow_dispatch",
            GITHUB_REF=f"refs/heads/{ref}", VERSIONE="9.3.0", CONFERMA="9.3.0")
    assert (r.returncode == 0) is ok, r.stdout + r.stderr
