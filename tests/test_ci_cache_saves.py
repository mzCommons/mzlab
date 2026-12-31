"""Cache hygiene of the workflow files: only main saves big caches, restores and saves agree.

A pull request that saves a cache with `target` in it fills the 10 GB quota and evicts the
caches of main; a restore whose path list differs from the save's never hits.
"""
import re
from pathlib import Path

import yaml

WORKFLOWS = sorted((Path(__file__).resolve().parent.parent / ".github" / "workflows").glob("*.yml"))


def _steps():
    for wf in WORKFLOWS:
        data = yaml.safe_load(wf.read_text(encoding="utf-8"))
        for job, body in (data.get("jobs") or {}).items():
            for step in body.get("steps") or []:
                uses = str(step.get("uses", ""))
                if uses.startswith("actions/cache"):
                    yield wf.name, job, step


def _paths(step):
    return [p.strip() for p in str(step["with"]["path"]).splitlines() if p.strip()]


def _prefix(step):
    """Key up to its first expression: the kind of cache ('sito-e2e-', 'rust-v3-')."""
    return re.split(r"\$\{\{", str(step["with"].get("key", "")))[0]


def test_no_combined_cache_step():
    bad = [f"{w}:{j}" for w, j, s in _steps() if re.match(r"actions/cache@", s["uses"])]
    assert not bad, f"use cache/restore plus a main-only cache/save: {bad}"


def _main_only(step):
    cond = str(step.get("if", ""))
    return "github.ref == 'refs/heads/main'" in cond and "||" not in cond


def test_target_saves_only_on_main():
    bad = []
    for w, j, s in _steps():
        if s["uses"].startswith("actions/cache/save@") and "target" in _paths(s):
            if not _main_only(s):
                bad.append(f"{w}:{j}")
    assert not bad, f"saves with target not limited to main: {bad}"


def test_every_save_is_limited_to_main():
    bad = [f"{w}:{j}" for w, j, s in _steps()
           if s["uses"].startswith("actions/cache/save@")
           and not _main_only(s)
           and not str(s["with"]["key"]).startswith("${{ steps.pwcache")]
    # the packages caches of pages.yml and release.yml are small and keyed by their own pinned inputs
    bad = [b for b in bad if not b.startswith(("pages.yml:packages", "release.yml:sito"))]
    assert not bad, bad


def _kind(key):
    """The key up to its first hashFiles(): the kind of cache; other expressions become '@'."""
    head = re.split(r"\$\{\{\s*hashFiles", key)[0]
    return re.sub(r"\$\{\{.*?\}\}", "@", head)


def test_restore_keys_stay_in_their_kind():
    """A restore key is the kind of some cache with the same paths (e.g. `rust-v3-<os>-lint-`), never a shorter family prefix."""
    kinds = [(_kind(str(s["with"]["key"])), sorted(_paths(s))) for _, _, s in _steps() if "key" in s["with"]]
    bad = []
    for w, j, s in _steps():
        for line in str(s["with"].get("restore-keys", "")).splitlines():
            r = re.sub(r"\$\{\{.*?\}\}", "X", line.strip())
            if r and not any(
                re.fullmatch(re.escape(k).replace("@", "[^@]*"), r) and p == sorted(_paths(s)) for k, p in kinds
            ):
                bad.append(f"{w}:{j}:{line.strip()}")
    assert not bad, bad


def test_same_key_prefix_same_paths():
    """The path list is part of the cache version: a restore and a save of one kind must list the same paths."""
    seen = {}
    for w, j, s in _steps():
        key = str(s["with"].get("key", ""))
        kind = _kind(key)
        if kind and "steps." not in key:
            seen.setdefault(kind, set()).add(tuple(sorted(_paths(s))))
    bad = {k: sorted(v) for k, v in seen.items() if len(v) > 1}
    assert not bad, bad


def test_the_caches_too_big_for_the_quota_are_not_saved():
    """misc-b grew to 6.7 GB, rest-a was 7.5 GB and lint 3.5 GB of the 10 GB of the repository: together they evicted every other cache of main."""
    saves = [(w, j, s) for w, j, s in _steps() if s["uses"].startswith("actions/cache/save@") and "target" in _paths(s)]
    assert not [j for w, j, _ in saves if w == "rust.yml" and j in ("rust-lint", "rust-misc-b", "rust-desktop", "rust-cli")]
    shard = [s for w, j, s in saves if (w, j) == ("test.yml", "pytest-shard")]
    assert shard and all("matrix.parte != 'rest-a'" in s["if"] for s in shard)


def test_every_crate_of_the_workspace_is_tested_by_a_rust_job():
    """The crates a job leaves out of `--workspace` are named with `-p` by another job: a split of the jobs drops no crate."""
    text = (Path(__file__).resolve().parent.parent / ".github/workflows/rust.yml").read_text(encoding="utf-8")
    calls = [line for line in text.splitlines() if "tools/ci_binari_test.py" in line or "cargo test" in line and "run:" in line]
    whole = [line for line in calls if "--workspace" in line]
    assert len(whole) == 1
    named = set(re.findall(r"-p (mzlab[\w-]*)", text))
    left = set(re.findall(r"--exclude (mzlab[\w-]*)", whole[0]))
    assert "mzlab-desktop" in left and left <= named, sorted(left - named)
