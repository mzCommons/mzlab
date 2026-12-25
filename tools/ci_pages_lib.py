"""Recover the library bundle of a recent successful main Pages push on a cache miss."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

from librerie_gnps import IDS as GNPS_IDS
from librerie_trasporto import PROFILES
from librerie_pacchetti import CATALOG_FORMAT, OPTIONAL_IDS, PACKAGE_IDS


def trusted_run(run: dict, repo: str) -> bool:
    return (type(run.get("id")) is int and run["id"] > 0
            and run.get("path") == ".github/workflows/pages.yml"
            and run.get("event") == "push" and run.get("head_branch") == "main"
            and run.get("conclusion") == "success"
            and (run.get("head_repository") or {}).get("full_name") == repo)


REQUIRED_SOURCES = ("MassBank Europe", "MSnLib", "GNPS", "NIST DIMSpec")


def valid(root: Path) -> bool:
    """Check all packages, including the optional downloads, before reusing a bundle."""
    expected = set(PACKAGE_IDS)
    files = {"catalogo.json"}
    try:
        if root.is_symlink() or any(p.is_symlink() for p in root.rglob("*")):
            return False
        catalog = json.loads((root / "catalogo.json").read_text(encoding="utf-8"))
        if catalog["format"] != CATALOG_FORMAT:
            return False
        libs = catalog["libraries"]
        ids = {lib["id"] for lib in libs}
        if len(ids) != len(libs) or not expected <= ids or not ids <= expected | set(OPTIONAL_IDS) | PROFILES:
            return False
        for lib in libs:
            name = lib["id"]
            license_file = f"{name}/LICENSE.txt"
            if lib["license_file"] != license_file or not (root / license_file).read_bytes().strip():
                return False
            full = lib.get("full")
            if lib.get("index") != "rebuild" or not isinstance(full, dict) or not full.get("size") or len(str(full.get("sha256"))) != 64:
                return False
            # a bundle built while a source was missing (a failed download) is published but never reused
            contributors = lib.get("contributors")
            required = ("MoNA",) if name == "mzlab-mona" else ("GNPS",) if name in GNPS_IDS else ("MassBank Europe",) if name in OPTIONAL_IDS else REQUIRED_SOURCES      # GC-EI and MoNA LC have no MSnLib or GNPS input
            if name in PROFILES:
                if lib.get("optional") is not True or lib.get("kind") != "experimental":
                    return False
                required = ("MSnLib",) if name.startswith("msnlib-") else REQUIRED_SOURCES
            # a source counts as downloaded when the builder listed it (even with 0 records kept: all of them repeats of earlier inputs); a missing source is not listed
            if not isinstance(contributors, dict) or any(src not in contributors for src in required):
                return False
            files.add(license_file)
            variants = [(name, lib)]
            if "transport" in lib:
                t = lib["transport"]
                if not isinstance(t, dict) or t["format"] != "mzlt/1" or t["size"] >= lib["size"]:
                    return False
                variants.append((name + "/zstd", t))
            for prefix, variant in variants:
                digest = hashlib.sha256()
                size = 0
                for i, piece in enumerate(variant["pieces"]):
                    path = f"{prefix}/{i:03d}.bin"
                    if piece["file"] != path:
                        return False
                    data = (root / path).read_bytes()
                    if not data or len(data) > 4 << 20 or len(data) != piece["size"] or hashlib.sha256(data).hexdigest() != piece["sha256"]:
                        return False
                    files.add(path)
                    digest.update(data)
                    size += len(data)
                if not size or size != variant["size"] or digest.hexdigest() != variant["sha256"]:
                    return False
        return files == {p.relative_to(root).as_posix() for p in root.rglob("*") if p.is_file()}
    except (OSError, ValueError, TypeError, KeyError):
        return False


def one_form(root: Path) -> int:
    """Leaves one form of each package, for the zips of a release: the slim pieces, which every version of the app and page reads. The zstd copy only
    shortens a download from the site, and the app that installs from a zip ignores it. Returns the bytes removed."""
    path = root / "catalogo.json"
    if not path.is_file():        # a build without packages (failed download) only warns
        return 0
    catalog = json.loads(path.read_text(encoding="utf-8"))
    was_valid, removed = valid(root), 0
    for lib in catalog["libraries"]:
        if lib.pop("transport", None) is not None:
            folder = root / lib["id"] / "zstd"
            removed += sum(p.stat().st_size for p in folder.iterdir())
            shutil.rmtree(folder)
    if removed:
        path.write_text(json.dumps(catalog, indent=1, ensure_ascii=False), encoding="utf-8")
    if was_valid and not valid(root):
        raise SystemExit("the library packages are no longer complete without their zstd copy")
    return removed


def previous(repo: str, name: str) -> int | None:
    def api(path):
        result = subprocess.run(["gh", "api", f"repos/{repo}/actions/{path}"], check=True,
                                capture_output=True, timeout=15)
        return json.loads(result.stdout)

    try:
        runs = api("workflows/pages.yml/runs?branch=main&event=push&status=success&per_page=3")
        for run in runs["workflow_runs"]:
            if trusted_run(run, repo):
                artifacts = api(f"runs/{run['id']}/artifacts")["artifacts"]
                for art in artifacts:
                    if art["name"] == name and not art["expired"] and art.get("digest"):
                        return run["id"]
    except (OSError, ValueError, TypeError, KeyError, subprocess.SubprocessError):
        print("Pages library lookup unavailable, building normally.")
    return None


def output(key, value):
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as f:
        print(f"{key}={value}", file=f)


if __name__ == "__main__":
    root = Path("site/static/librerie")
    if sys.argv[1] == "cache":
        if valid(root):
            output("hit", "true")
        elif root.is_symlink() or root.is_file():
            root.unlink()
        elif root.exists():
            shutil.rmtree(root)
    elif sys.argv[1] == "lookup":
        run_id = previous(os.environ["GITHUB_REPOSITORY"], sys.argv[2])
        if run_id:
            output("run", run_id)
    elif sys.argv[1] == "restore":
        candidate = Path("previous-libraries/librerie")
        if sys.argv[2] == "success" and valid(candidate):
            candidate.rename(root)
            output("hit", "true")
    elif sys.argv[1] == "one-form":
        print(f"library packages: {one_form(root)} bytes of zstd copies left out of the release")
    elif sys.argv[1] == "check":
        output("complete", "true" if valid(root) else "false")
