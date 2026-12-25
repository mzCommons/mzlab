"""The .wasm modules of the versions published before, for the differences a returning browser downloads (tools/site_packs.py `deltas`).
    python3 tools/ci_old_modules.py DIR      # DIR/<run id>/wasm/..., laid out as static/
Each main run of pages.yml keeps its modules as the artifact `metriche-wasm`. Nothing here is needed to publish: an artifact that is missing,
expired or not the one GitHub signed for is left out, and the browsers with that version take the whole packs."""
from __future__ import annotations

import hashlib
import io
import json
import os
import subprocess
import sys
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from ci_pages_lib import trusted_run

NAME = "metriche-wasm"
RUNS = 16              # earlier versions with differences: about half a day of quick merges, weeks of quiet ones
MAX_FILE = 20 << 20


def api(repo: str, path: str) -> bytes:
    return subprocess.run(["gh", "api", f"repos/{repo}/actions/{path}"], check=True, capture_output=True, timeout=60).stdout


def unpack(body: bytes, digest: str, out: Path) -> int:
    """The modules of an artifact in `out`; none when its bytes are not those of `digest`."""
    if digest != "sha256:" + hashlib.sha256(body).hexdigest():
        return 0
    n = 0
    with zipfile.ZipFile(io.BytesIO(body)) as z:
        for i in z.infolist():
            if i.filename.endswith(".wasm") and i.file_size <= MAX_FILE:
                z.extract(i, out)      # zipfile keeps a name inside `out`
                n += 1
    return n


def take(repo: str, run: int, out: Path) -> int:
    try:
        for a in json.loads(api(repo, f"runs/{run}/artifacts?name={NAME}"))["artifacts"]:
            if a["name"] == NAME and not a["expired"] and a.get("digest"):
                return unpack(api(repo, f"artifacts/{int(a['id'])}/zip"), a["digest"], out / str(run))
    except (OSError, ValueError, TypeError, KeyError, zipfile.BadZipFile, subprocess.SubprocessError) as e:
        print(f"run {run}: modules not taken ({type(e).__name__})")
    return 0


def main() -> int:
    repo, out = os.environ["GITHUB_REPOSITORY"], Path(sys.argv[1])
    runs = json.loads(api(repo, f"workflows/pages.yml/runs?branch=main&event=push&status=success&per_page={RUNS}"))["workflow_runs"]
    ids = [r["id"] for r in runs if trusted_run(r, repo)]
    with ThreadPoolExecutor(8) as pool:
        got = list(pool.map(lambda r: take(repo, r, out), ids))
    print(f"modules of {sum(n > 0 for n in got)} earlier versions, {sum(got)} files")
    return 0


if __name__ == "__main__":
    sys.exit(main())
