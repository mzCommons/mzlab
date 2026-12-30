"""THIRD-PARTY-NOTICES.txt follows Cargo.lock: a changed registry crate without a regenerated file is a red test (`python3 tools/third_party_notices.py`)."""
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOL = ROOT / "tools" / "third_party_notices.py"


def test_notices_are_current():
    r = subprocess.run([sys.executable, "-I", str(TOOL), "--check"], capture_output=True, text=True, check=False)
    assert r.returncode == 0, r.stderr


def test_workspace_version_bump_keeps_the_file_current():
    sys.path.insert(0, str(ROOT / "tools"))
    import third_party_notices as t
    lock = (ROOT / "Cargo.lock").read_text(encoding="utf-8")
    bumped = lock.replace('name = "mzlab-core"\nversion = "', 'name = "mzlab-core"\nversion = "9.', 1)
    assert bumped != lock and t.lock_digest(bumped) == t.lock_digest(lock)
    sources = lock.replace("checksum = ", "checksum = 0", 1)
    assert t.lock_digest(sources) != t.lock_digest(lock)


def test_file_names_every_registry_crate_of_the_lock():
    text = (ROOT / "docs/licenses/THIRD-PARTY-NOTICES.txt").read_text(encoding="utf-8")
    lock = (ROOT / "Cargo.lock").read_text(encoding="utf-8")
    import re
    for block in lock.split("[[package]]")[1:]:
        if "source = " in block:
            n, v = re.search(r'name = "(.*)"', block).group(1), re.search(r'version = "(.*)"', block).group(1)
            assert f"\n{n} {v} (" in text, f"{n} {v} is not in THIRD-PARTY-NOTICES.txt"


def test_ketcher_npm_packages_named_once_and_list_follows_the_bundle():
    import json
    sys.path.insert(0, str(ROOT / "tools"))
    import ketcher_npm
    d = json.loads((ROOT / "tools" / "ketcher-npm.json").read_text(encoding="utf-8"))
    assert d["bundle_sha256"] == ketcher_npm.bundle_digest(), "Ketcher changed: run python3 tools/ketcher_npm.py, then tools/third_party_notices.py"
    text = (ROOT / "docs/licenses/THIRD-PARTY-NOTICES.txt").read_text(encoding="utf-8")
    npm = text.split("=== mzlab:npm ===", 1)[1]
    assert len(d["packages"]) > 100 and {"react", "react-dom"} <= {p["name"] for p in d["packages"]}
    for p in d["packages"]:
        line = f"\n{p['name']} {p['version']} ("
        assert npm.count(line) == 1, p["name"]
        for t in p["texts"]:
            assert d["texts"][t] in npm


def test_hand_kept_sci_form_version_follows_the_lock():
    """THIRD-PARTY-LICENSES.md names the sci-form version that ships; it must be the one in Cargo.lock (#4857)."""
    import re
    lock = (ROOT / "Cargo.lock").read_text(encoding="utf-8")
    versions = {re.search(r'version = "(.*)"', b).group(1) for b in lock.split("[[package]]")[1:]
                if re.search(r'name = "sci-form-(core|conformer|ff|qm)"', b)}
    assert len(versions) == 1, versions
    row = next(l for l in (ROOT / "docs/licenses/THIRD-PARTY-LICENSES.md").read_text(encoding="utf-8").splitlines() if l.startswith("| sci-form "))
    assert f"| {versions.pop()} (" in row, row[:200]


def test_code_that_is_no_registry_crate_has_its_text():
    """Vendored crates, rewritten readers and the WebView2 loader: every folder of vendor/ is named and each text is in the file (#4857)."""
    sys.path.insert(0, str(ROOT / "tools"))
    import third_party_notices as t
    text = (ROOT / "docs/licenses/THIRD-PARTY-NOTICES.txt").read_text(encoding="utf-8")
    assert "\n".join(t.render_others()) in text, "run python3 tools/third_party_notices.py"
    paths = {p for _, p in t.OTHERS}
    assert {f"crates/vendor/{d.name}/LICENSE" for d in (ROOT / "crates/vendor").iterdir() if d.is_dir()} <= paths
