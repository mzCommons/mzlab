"""The repository root is frozen: only the files and folders listed here may sit in it (ROOT-ALLOWLIST, #6087).
A new file in the root fails this test and the message says which folder it belongs in.
To add a root entry on purpose, add its name to ROOT_FILES or ROOT_DIRS below with a short reason.
When an entry leaves the root, delete its line: the list can only shrink or stay."""
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

# name -> why it must live in the root (the tool that reads it looks there)
ROOT_FILES = {
    ".coderabbit.yaml": "CodeRabbit reads it here",
    ".gitattributes": "git",
    ".gitignore": "git",
    ".zenodo.json": "Zenodo reads it here",
    "AGENTS.md": "agent rules, read first by every agent",
    "CHANGELOG.md": "release notes",
    "CITATION.cff": "GitHub citation button",
    "CLAUDE.md": "imports AGENTS.md",
    "Cargo.lock": "Cargo workspace",
    "Cargo.toml": "Cargo workspace",
    "DOWNLOAD.md": "the one download page: files, checksum, first opening (#6084)",
    "LEGAL.md": "legal notice linked from the README",
    "LICENSE": "GitHub licence detection",
    "README.md": "GitHub front page",
    "THIRD-PARTY-LICENSES.md": "licence notices; merge planned in #6084",
    "THIRD-PARTY-NOTICES.txt": "licence notices; merge planned in #6084",
    "codemeta.json": "software metadata (CodeMeta)",
    "deny.toml": "cargo-deny reads it here",
    "llms.txt": "crawlers read it here",
    "pyproject.toml": "Python tools and pytest",
    "rust-toolchain.toml": "rustup reads it here",
    "rustfmt.toml": "rustfmt reads it here",
    "tsconfig.json": "type check of the site JavaScript",
}
ROOT_DIRS = {
    ".agents": "agent skills",
    ".cargo": "Cargo configuration",
    ".claude": "Claude rules and settings",
    ".github": "workflows, templates, community files",
    "TP_Mine": "public site path; moves with #6086",
    "crates": "Rust crates",
    "data": "static datasets, one folder each: data/<snake_case>/ (#6086)",
    "docs": "documentation",
    "flow": "public site path; moves with #6086",
    "fuzz": "fuzz targets (cargo-fuzz looks here)",
    "mzlab": "web interface and Python reference modules",
    "proxy": "report proxy worker; moves with #6086",
    "tests": "pytest tests",
    "tests_e2e": "browser tests; moves to tests/e2e with #6085",
    "tools": "scripts",
    "vendor": "vendored crates",
}

# Where a new thing goes, by what it is (first match wins). Rust crates, web and Python modules,
# datasets, tests, fuzz targets, scripts, user docs, decisions, GitHub files: see #6087.
PLACEMENT = (
    ((".rs",), "a Rust source file: crates/<kebab-case>/src/"),
    ((".js", ".mjs", ".css", ".html"), "web code: mzlab/web/"),
    ((".yml", ".yaml"), "a workflow or GitHub setting: .github/ (workflows in .github/workflows/)"),
    ((".mzml", ".raw", ".wiff", ".wiff2", ".d", ".mzxml", ".cdf"), "lab data never enter this repo: the private mzlab-dati repo (docs/agenti/public-private.md)"),
    ((".png", ".jpg", ".jpeg", ".svg", ".gif", ".pdf"), "an image or a PDF: docs/ (docs/manual/ for the user manual)"),
    ((".md", ".txt", ".rst"), "a document: docs/users/ or docs/manual/ for users, docs/agenti/ for agents, docs/adr/ for decisions"),
    ((".csv", ".tsv", ".json", ".toml"), "a static dataset: data/<snake_case>/; a schema: docs/schemi/; a tool setting: tools/"),
    ((".py", ".sh"), "a script: tools/; a test: tests/ (tests/test_<topic>.py)"),
)
DIR_HINT = (
    "a Rust crate: crates/<kebab-case>/; a web or Python module: mzlab/<snake_case>/; a dataset: data/<snake_case>/; "
    "browser tests: tests_e2e/; fuzz targets: fuzz/; scripts: tools/; docs: docs/"
)


def tracked_paths():
    out = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, capture_output=True, check=True).stdout.decode()
    return [p for p in out.split("\0") if p]


def root_entries(paths):
    """{name: is_dir} for what the tracked paths put in the root."""
    entries = {}
    for p in paths:
        head, sep, _ = p.partition("/")
        entries[head] = entries.get(head, False) or bool(sep)
    return entries


def where_it_goes(name, is_dir):
    if is_dir:
        return DIR_HINT
    lower = name.lower()
    if lower.startswith("test_") and lower.endswith(".py"):
        return "a test: tests/ (tests/test_<topic>.py)"
    for suffixes, hint in PLACEMENT:
        if lower.endswith(suffixes):
            return hint
    return "docs/ for a document, tools/ for a script, mzlab/ for program code"


def unknown_entries(entries, files=ROOT_FILES, dirs=ROOT_DIRS):
    """Messages for tracked root entries that are not listed, or listed with the wrong kind."""
    bad = []
    for name, is_dir in sorted(entries.items()):
        listed = dirs if is_dir else files
        if name in listed:
            continue
        kind = "folder" if is_dir else "file"
        if name in (files if is_dir else dirs):
            bad.append(f"{name}: it is a {kind} here but listed as the other kind in tests/test_root_layout.py")
            continue
        bad.append(
            f"{name}: new {kind} in the repository root. Move it ({where_it_goes(name, is_dir)}). "
            f"If it must stay in the root, add \"{name}\" with a reason to ROOT_{'DIRS' if is_dir else 'FILES'} in tests/test_root_layout.py."
        )
    return bad


def stale_entries(entries, files=ROOT_FILES, dirs=ROOT_DIRS):
    """Listed names that are no longer tracked in the root."""
    return sorted(n for n in list(files) + list(dirs) if n not in entries)


def test_the_root_holds_only_listed_files_and_folders():
    bad = unknown_entries(root_entries(tracked_paths()))
    assert not bad, "\n" + "\n".join(bad)


def test_the_build_output_of_the_root_is_ignored_as_a_symlink_too():
    """A session that puts the build output elsewhere leaves `target` in the root as a symlink. `target/` ignores a directory alone, so without this
    a `git add -A` commits that symlink, and on a runner it is dangling: every cargo build of the branch dies on `target/`."""
    assert subprocess.run(["git", "check-ignore", "-q", "target"], cwd=ROOT).returncode == 0, \
        "the root entry `target` is not ignored: add `/target` to .gitignore, next to `target/`"


def test_no_listed_root_entry_is_gone():
    stale = stale_entries(root_entries(tracked_paths()))
    assert not stale, f"{stale}: no longer in the root; delete the line from tests/test_root_layout.py (the list only shrinks)"


def test_every_listed_entry_has_a_reason():
    assert all(r.strip() for r in list(ROOT_FILES.values()) + list(ROOT_DIRS.values()))
    assert not set(ROOT_FILES) & set(ROOT_DIRS)


def test_the_check_names_the_right_folder_for_a_new_entry():
    entries = root_entries(["README.md", "notes.md", "docs/a.md", "run.py", "new_dir/x.py", "scan.mzML", "main.rs", "ci.yml", "test_x.py"])
    msgs = unknown_entries(entries, {"README.md": "r"}, {"docs": "d"})
    text = "\n".join(msgs)
    assert "notes.md: new file" in text and "docs/users/" in text
    assert "run.py: new file" in text and "tools/" in text
    assert "scan.mzML: new file" in text and "mzlab-dati" in text
    assert "main.rs: new file" in text and "crates/" in text
    assert "ci.yml: new file" in text and ".github/" in text
    assert "test_x.py: new file" in text and "tests/test_<topic>.py" in text
    assert "new_dir: new folder" in text and "crates/<kebab-case>/" in text
    assert "ROOT_FILES" in text and "ROOT_DIRS" in text
    assert "README.md" not in text and "docs: new" not in text


def test_the_check_catches_a_wrong_kind_and_a_stale_line():
    msgs = unknown_entries({"tools": False}, {}, {"tools": "t"})
    assert len(msgs) == 1 and "other kind" in msgs[0]
    assert stale_entries({"a": False}, {"a": "x", "b": "y"}, {"c": "z"}) == ["b", "c"]
    assert root_entries(["a/b", "a", "c"]) == {"a": True, "c": False}
