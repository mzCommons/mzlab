"""Local recovery across worktrees. Never store file contents or CI logs."""
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT).decode("utf-8", "surrogateescape").rstrip("\n")


def base_ref(root=ROOT):
    """What the files of the branch are compared with: origin/main. A release/* branch holds every fix brought there since
    the cut, so only the new push counts: the merge base with its copy on GitHub, else with the last release tag."""
    def ask(*args):
        r = subprocess.run(["git", *args], cwd=root, capture_output=True, text=True)
        return r.stdout.strip() if r.returncode == 0 else ""

    branch = ask("branch", "--show-current")
    if branch.startswith("release/"):
        ref = ask("rev-parse", "--verify", "--quiet", "refs/remotes/origin/" + branch)
        ref = ref or ask("describe", "--tags", "--match", "v[0-9]*", "--abbrev=0", "HEAD")
        base = ref and ask("merge-base", ref, "HEAD")
        if base:
            return base
    return "origin/main"  # also a release branch with no copy on GitHub and no tag: the wider comparison


def directory():
    return ROOT / git("rev-parse", "--git-common-dir")


def guard(db_path, task, files):
    if not db_path.exists():
        if task:
            raise SystemExit("Missing reservation database. Check with the coordinator.")
        return
    db = sqlite3.connect(db_path.resolve().as_uri() + "?mode=ro", uri=True)
    try:
        active = {name: json.loads(paths) for name, paths in db.execute(
            "SELECT task, paths FROM claims WHERE expires > ?", (time.time(),))}
    finally:
        db.close()
    if task and task not in active:
        raise SystemExit("Unknown or expired task. Confirm ownership before continuing.")
    import pr_queue
    for path in files:
        for name, paths in active.items():
            if name != task and not pr_queue.shared(path) and any(path == p or path.startswith(p + "/") or p.startswith(path + "/") for p in paths):
                raise SystemExit(f"{path} reserved by {name}. Coordinate before pushing.")
        if task and not any(path == p or path.startswith(p + "/") for p in active[task]):
            raise SystemExit(f"{path} outside reservation for {task}")


def fingerprint(extra):
    digest = hashlib.sha256()
    for options in (("--cached",), ()):
        patch = subprocess.check_output(["git", "diff", "--binary", "--no-ext-diff", *options], cwd=ROOT)
        digest.update(hashlib.sha256(patch).digest())
    for name in filter(None, extra.split("\0")):
        stat = (ROOT / name).lstat()
        digest.update(os.fsencode(name) + repr((stat.st_mode, stat.st_size, stat.st_mtime_ns)).encode())
    return digest.hexdigest()


def snapshot():
    task = os.getenv("MZLAB_TASK")
    db = Path(os.environ.get("MZLAB_CLAIMS_DB") or directory() / "mzlab-claims.sqlite")
    head = git("rev-parse", "HEAD")
    extra = git("ls-files", "--others", "--exclude-standard", "-z")
    info = dict(branch=git("branch", "--show-current"), head=head, task=task,
                dirty=bool(git("status", "--porcelain")), worktree=str(ROOT))
    cloud = os.getenv("CLAUDE_CODE_REMOTE") == "true" or os.getenv("MZLAB_CLOUD") == "1"
    if cloud or task or db.exists():
        base = git("merge-base", base_ref(ROOT), head)
        diff = ("diff", "--name-only", "--no-renames", "-z")
        # A local reversal must not hide a path in the commit being pushed or the index.
        changed = git(*diff, base, head) + git(*diff, "--cached", base) + git(*diff, base)
        try:
            files = sorted(set((changed + extra).split("\0")) - {""})
            if cloud:
                import cloud_claims
                _, claims = cloud_claims.read()
                cloud_claims.check(claims, info["branch"], files, cloud_claims.checkout_id(), required=True)
            guard(db, task, files)
        except (SystemExit, sqlite3.Error):
            record(info, "failed reservation")
            raise
    if info["dirty"]:
        info["fingerprint"] = fingerprint(extra)
    return info


def record(info, status):
    db = sqlite3.connect(directory() / "mzlab-checkpoints.sqlite")
    try:
        with db:
            db.execute("CREATE TABLE IF NOT EXISTS checkpoints(branch TEXT, tree TEXT, stamp INTEGER, data TEXT, PRIMARY KEY(branch, tree))")
            db.execute("INSERT OR REPLACE INTO checkpoints VALUES(?,?,?,?)",
                       (info["branch"], info["worktree"], int(time.time()), json.dumps(dict(info, status=status))))
    finally:
        db.close()


def recovery(data, stamp, now):
    if data["status"] == "started" and now - stamp >= 3600:
        return "Verify worker activity before resuming"
    if data["status"].startswith("failed") or data["status"] == "checkout changed":
        return "Inspect checkout and rerun failed checks"
    return ""


def recent():
    path = directory() / "mzlab-checkpoints.sqlite"
    if not path.exists():
        return
    db = sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True)
    try:
        for stamp, data in db.execute("SELECT stamp, data FROM checkpoints ORDER BY stamp DESC LIMIT 10"):
            print(time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(stamp)), data, recovery(json.loads(data), stamp, time.time()))
    finally:
        db.close()


if __name__ == "__main__":
    recent()
