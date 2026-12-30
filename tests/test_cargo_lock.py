"""Cargo.lock carries the version of every workspace crate. A stale line stops each `--locked` build, and in CI it only
showed as a timeout of the pytest shards, which then built everything themselves. No cargo here, so `quick tests` sees it."""
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def toml(path):
    return tomllib.loads(path.read_text(encoding="utf-8"))


def stale(members, locked, shared):
    """`name: locked != manifest` for each member manifest the lock file does not match."""
    out = []
    for package in members:
        version = shared if isinstance(package["version"], dict) else package["version"]
        if locked.get(package["name"]) != version:
            out.append(f"{package['name']}: {locked.get(package['name'])} != {version}")
    return out


def test_cargo_lock_has_the_version_of_every_workspace_crate():
    workspace = toml(ROOT / "Cargo.toml")["workspace"]
    members = [toml(ROOT / m / "Cargo.toml")["package"] for m in workspace["members"]]
    # a package of the workspace has no `source`; registry crates do
    locked = {p["name"]: p["version"] for p in toml(ROOT / "Cargo.lock")["package"] if "source" not in p}
    assert not stale(members, locked, workspace["package"]["version"]), "Cargo.lock is stale: run `cargo update --workspace` and commit it"


def test_a_crate_left_at_the_old_version_is_reported():
    members = [{"name": "a", "version": {"workspace": True}}, {"name": "b", "version": "0.2.0"}]
    assert stale(members, {"a": "1.0.0", "b": "0.2.0"}, "1.0.1") == ["a: 1.0.0 != 1.0.1"]
