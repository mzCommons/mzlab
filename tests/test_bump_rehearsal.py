"""A version bump touches only the version files: no test fixture, golden file or pinned hash holds the current `X.Y.Z`.

The rehearsal writes a fake `9.9.9` into the version files of a temp tree (`tools/versione.py` must accept it), then checks by bytes that no other
tracked file carries the current version. The Rust tests that compare committed `.mzfeat` tables use `version_free` (crates/mzlab-feat/tests/version_free),
so the tables are stored with `0.0.0`; this test keeps a new fixture from bringing the version back."""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import versione  # noqa: E402

# the files a bump rewrites (the first three are the ones `versione.py` compares; the others follow them by hand and by tests/test_lr_version.py)
VERSION_FILES = [
    "Cargo.toml", "crates/mzlab-desktop/tauri.conf.json", "CITATION.cff",
    "mzlab/__init__.py", "pyproject.toml", "mzlab/web/version.js", "mzlab/web/lr.js",
]
# files that may name any version and are not a fixture the tests compare with the build
ALLOWED = {
    "Cargo.lock": "lists the workspace crates",
    "tools/banco_wasm/Cargo.lock": "release_bump updates local crates for the locked benchmark check",
    "tests/fuzz/Cargo.lock": "lists the workspace crates the fuzz targets use; cargo rewrites their versions at the next build",
    "CHANGELOG.md": "one section per version",
    "codemeta.json": "generated from CITATION.cff by tools/metadati_software.py, whose check fails until a bump is regenerated",
    "docs/licenses/THIRD-PARTY-NOTICES.txt": "lists the registry crates; the dependency `typeid` has a version equal to the mzLab one by chance",
    "tools/ketcher-npm.json": "the npm packages inside Ketcher: several have versions like 1.0.4 or 1.0.5 by chance",
    "tools/fukui_valida/Cargo.lock": "the dependency `equivalent` has a version equal to the mzLab one by chance",
    "tools/release_compare_expected.json": "each entry names the published version it was compared with, by design (the next release makes it stale)",
    "crates/mzlab-desktop/tests/release.rs": "invented tags for the update notice",
    "TP_Mine/data/cancello.json": "the gate of quality is bound to the engine version it was measured on, by design (a bump makes it stale)",
    "tests_e2e/fixtures/msngrafo_80.json": "stored graph, `motore` is read by no test",
    "tests_e2e/fixtures/msngrafo_esempio.json": "stored graph, `motore` is read by no test",
    "tests_e2e/fixtures/msngrafo_esempio_vista.json": "stored graph, `motore` is read by no test",
    "tests_e2e/fixtures/msngrafo_grande.json": "stored graph, `motore` is read by no test",
    "tests_e2e/fixtures/msngrafo_grande.py": "builder of the stored graph",
    "crates/mzlab-desktop/src/selfupdate_tests.rs": "invented versions for the self-update notice",
    "crates/mzlab-desktop/src/selfupdate_pending_tests.rs": "invented versions of an update waiting to be installed",
    "tools/wasm_opt.sh": "the version of the npm package wasm-opt",
    "crates/mzlab-lettori/tests/rosina/sintetico.mzML": "schema location of the mzML standard, which is also 1.1.0",
    "tools/mzml_msconvert_synthetic.py": "schema location of the mzML standard, which is also 1.1.0",
    "docs/users/download.md": "names the release a download first came with",
    "tests/test_changelog_prs.py": "recorded pull requests: the version proposed after 1.2.0",
    ".github/workflows/packaging.yml": "example tag in the text of an input",
    "tools/package_indexes.py": "example version in the usage text",
    "tests/test_bump_rehearsal.py": "names the mzML standard version 1.1.0 in STANDARD",
}
ALLOWED_PREFIXES = (
    "docs/",
    "mzlab/web/vendor/",
    "mzlab/web/esempi/",
    "crates/mzlab-core/vendor/",
    "crates/vendor/",
    "tests/data/saved_work/",  # works that past versions wrote: they keep the version that wrote them
)


def _tracked():
    out = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, capture_output=True, check=True).stdout
    return [p for p in out.decode().split("\0") if p]


def test_a_bump_of_the_version_files_alone_is_accepted(tmp_path):
    v = versione.versioni()["Cargo.toml"]
    for f in (*VERSION_FILES[:3], ".zenodo.json"):
        p = tmp_path / f
        p.parent.mkdir(parents=True, exist_ok=True)
        text = (ROOT / f).read_text(encoding="utf-8")
        # CITATION.cff also names `cff-version: 1.2.0`, so the bump targets the `version:` line only
        text = re.sub(r'^(version:\s*")[^"]*(")', r"\g<1>9.9.9\g<2>", text, count=1, flags=re.M) if f == "CITATION.cff" else (text.replace(v, "9.9.9", 1) if f != ".zenodo.json" else text)
        p.write_text(text, encoding="utf-8")
    assert versione.versioni(tmp_path)["Cargo.toml"] == "9.9.9"
    assert versione.controlla(tmp_path, "v9.9.9") == []


def test_the_version_files_are_the_ones_listed():
    v = versione.versioni()["Cargo.toml"]
    for f in VERSION_FILES:
        assert v.encode() in (ROOT / f).read_bytes(), f"{f} does not say {v}: update VERSION_FILES in this test"


# The mzML schema is also 1.1.0: its namespace/version attribute and file names are the standard's, not the build's.
# A success criterion of WCAG (1.4.1, use of colour) looks like a version too.
STANDARD = re.compile(rb"WCAG(?: 2\.\d)?(?: SC)? \d\.\d\.\d+|ms/mzml\\?\"?\s+version=\\?\"1\.1\.0|mzML1\.1\.0|ms/mzml\\?\"[^>]{0,60}?version=\\?\"1\.1\.0")


def _to_check(v):
    """The version of the build and the ones a release can take next: a clash is found here, on a normal PR, not on the night of the release."""
    x, y, z = map(int, v.split("."))
    return [v, f"{x}.{y}.{z + 1}", f"{x}.{y + 1}.0", f"{x}.{y + 1}.1"]


def test_no_fixture_holds_the_current_version_or_the_next():
    v = _to_check(versione.versioni()["Cargo.toml"])
    pat = re.compile(rb"(?<![\d.])(?:" + b"|".join(re.escape(x.encode()) for x in v) + rb")(?![\d])")
    found = []
    for f in _tracked():
        if f in VERSION_FILES or f in ALLOWED or f.startswith(ALLOWED_PREFIXES):
            continue
        p = ROOT / f
        if p.is_file() and not p.is_symlink() and pat.search(STANDARD.sub(b"", p.read_bytes())):
            found.append(f)
    assert not found, (
        f"these files name one of the versions {v}, so a bump would need them regenerated: {found}. Compare with the version taken out "
        "(`version_free` for .mzfeat in Rust, the `{VERSION}` placeholder in text) or add the file to ALLOWED with the reason."
    )


def test_bench_lock_follows_workspace_versions(tmp_path):
    import release_bump

    bench = "tools/banco_wasm/Cargo.lock"
    for path in [bench, *(name for name, _ in release_bump.PATTERNS)]:
        dest = tmp_path / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes((ROOT / path).read_bytes())
    version = versione.versioni()["Cargo.toml"]
    assert bench in release_bump.bump(tmp_path, version, "9.9.9", "2030-01-02")
    text = (tmp_path / bench).read_text(encoding="utf-8")
    for name in ("mzlab-core", "mzlab-picchi"):
        assert f'name = "{name}"\nversion = "9.9.9"' in text
