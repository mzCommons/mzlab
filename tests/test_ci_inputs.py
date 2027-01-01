"""tools/ci_inputs.py: the path filters of rust.yml and sito-rust.yml are derived from the code, so a pull request that changes an input of the Rust tests or of the site build runs that check."""
import re
import subprocess
import sys
from functools import lru_cache
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import ci_inputs as ci  # noqa: E402
import ci_pytest_aree as aree  # noqa: E402

WORKFLOWS = ROOT / ".github/workflows"


@lru_cache(maxsize=1)
def rust_text() -> str:
    return "\n".join(p.read_text(encoding="utf-8", errors="replace") for p in (ROOT / "crates").rglob("*.rs"))


def tracked(prefix: str) -> list[str]:
    out = subprocess.run(["git", "ls-files", prefix], cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout
    return out.splitlines()


def rust(files: list[str]) -> bool:
    return ci.rust_flags(files)["rust"] == "true"


def site(files: list[str]) -> bool:
    return ci.site_flags(files)["run"] == "true"


def test_every_file_a_crate_embeds_runs_the_rust_tests():
    emb = aree.embedded()
    assert len(emb) > 50
    assert [f for f in sorted(emb) if not rust([f])] == []


def test_every_tests_file_a_crate_names_runs_the_rust_tests():
    # independent oracle: the repository path of the file appears verbatim in a crate source (`../../tests/golden/x.json`)
    text = rust_text()
    named = [f for f in tracked("tests") if f.count("/") >= 2 and f in text]
    assert len(named) > 50, "the oracle found too few files"
    assert [f for f in named if not rust([f])] == []


@pytest.mark.parametrize("f", ["tests/golden/feat/cinetica_v1.json", "mzlab/web/lang/en/errors-flow.js", "tests/dati/anal_golden.json"])
def test_the_three_files_of_the_audit_run_the_rust_tests(f):
    assert rust([f]) and ci.rust_flags([f])["rust"] == "true"


@pytest.mark.parametrize("f", ["docs/agenti/ci-fast.md", "mzlab/web/app.css", "tools/pre_pr.py", ".github/workflows/test.yml"])
def test_a_file_no_crate_reads_does_not_run_the_rust_tests(f):
    assert not rust([f])


def changes_job() -> str:
    text = (WORKFLOWS / "rust.yml").read_text(encoding="utf-8")
    return text[text.index("\n  changes:"):text.index("\n  rust-lint:")]


def test_core_follows_the_files_the_core_crates_read_and_the_golden_entry_is_alive():
    assert ci.rust_flags(["tests/golden/feat/cinetica_v1.json"]) == {"rust": "true", "core": "true"}  # mzlab-core reads it
    emb, _ = ci.crate_inputs(ci.CORE_CRATES)
    assert "docs/recipes/kinetic-lr.mzflow.json" in aree.embedded() and "docs/recipes/kinetic-lr.mzflow.json" not in emb  # embedded by a crate outside rust-core only
    assert ci.rust_flags(["docs/recipes/kinetic-lr.mzflow.json"]) == {"rust": "true", "core": "false"}
    assert ci.rust_flags(["crates/mzlab-core/src/lib.rs"])["core"] == "true" and ci.rust_flags(["crates/mzlab-feat/src/lib.rs"])["core"] == "false"
    assert "tests/golden/" not in changes_job()  # no hand-typed entry left to go dead


def test_a_file_a_crate_reads_reaches_the_crate_that_misc_a_depends_on():
    assert "mzlab-cli" in ci.crates_reading(["mzlab/web/lang/en/errors-flow.js"])
    assert "mzlab-core" in ci.crates_reading(["tests/golden/feat/cinetica_v1.json"])
    assert ci.crates_reading(["docs/agenti/ci-fast.md"]) == set()


@pytest.mark.parametrize("f", [
    "tools/moduli/chem.toml", "tools/moduli.py", "tools/cargo_wasm.sh", "tools/prepara_sito.py", "rust-toolchain.toml", "crates/vendor/x/lib.rs", ".cargo/config.toml",
    "docs/schemi/steps-1.json", "tools/ci_inputs.py", ".github/workflows/sito-rust.yml", "tools/ci_cargo/cargo", "tools/ci_prebuilt.py",
])
def test_the_site_inputs_of_the_audit_run_the_site_checks(f):
    assert site([f])


def test_every_tool_the_site_steps_call_runs_the_site_checks():
    wf = (WORKFLOWS / "sito-rust.yml").read_text(encoding="utf-8")
    called = sorted(set(re.findall(r"tools/[\w.-]+\.(?:py|sh)", wf)))
    assert len(called) > 8 and [f for f in called if not site([f])] == []
    assert {"tools/moduli.py", "tools/prepara_sito.py", "tools/build_site.py"} <= ci.tool_closure()  # prepara_sito is only imported by a `python3 -c` step


@pytest.mark.parametrize("f", ["docs/agenti/ci-fast.md", "tools/pre_pr.py", "tests/test_ci_inputs.py", ".github/workflows/test.yml"])
def test_a_file_the_site_never_reads_does_not_run_the_site_checks(f):
    assert not site([f])


def test_an_empty_diff_and_a_git_failure_are_handled(capsys):
    assert not rust([]) and not site([])
    assert ci.main(["rust", "0" * 40, "0" * 40]) == 0
    assert "rust=true" in capsys.readouterr().out  # an unknown commit runs every Rust job
    assert ci.main(["site", "nope", "nope"]) == 0
    assert "run=true" in capsys.readouterr().out
    for kind, line in (("jobs", "feat=true"), ("shim", "shim=true")):
        assert ci.main([kind, "nope", "nope"]) == 0 and line in capsys.readouterr().out
    assert ci.main(["bogus"]) == 2


def test_the_workflows_call_the_tool_instead_of_a_typed_filter():
    rs = (WORKFLOWS / "rust.yml").read_text(encoding="utf-8")
    st = (WORKFLOWS / "sito-rust.yml").read_text(encoding="utf-8")
    assert 'python3 tools/ci_inputs.py rust "$BASE" "$GITHUB_SHA"' in rs
    assert 'python3 tools/ci_inputs.py site "$BASE" "$GITHUB_SHA"' in st
    assert "rust=false" not in changes_job() and "core=false" not in changes_job()  # nothing typed by hand: the tool prints both flags


@pytest.mark.parametrize("path", [p for p in sorted(WORKFLOWS.glob("*.yml"))] + [ROOT / "tools" / n for n in ("ci_inputs.py", "ci_pytest_aree.py", "ci_pytest_doppi.py", "ci_crates_toccati.py")], ids=lambda p: p.name)
def test_every_changed_file_diff_ignores_renames(path):
    for line in path.read_text(encoding="utf-8").splitlines():
        if re.search(r"git diff\b.*--name-only|\"git\", \"diff\"", line):
            assert "--no-renames" in line, f"{path.name}: {line.strip()[:100]}"


def test_a_moved_file_counts_at_its_old_and_its_new_path(tmp_path):
    def git(*a):
        subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *a], cwd=tmp_path, check=True, capture_output=True)
    git("init", "-q")
    body = "fn main() {}\n" * 40  # similar enough for git to see a rename
    (tmp_path / "crates/x/src").mkdir(parents=True)
    (tmp_path / "crates/x/src/lib.rs").write_text(body)
    git("add", "-A")
    git("commit", "-qm", "a")
    base = subprocess.run(["git", "rev-parse", "HEAD"], cwd=tmp_path, check=True, capture_output=True, encoding="utf-8").stdout.strip()
    (tmp_path / "docs").mkdir()
    git("mv", "crates/x/src/lib.rs", "docs/lib.rs")
    git("commit", "-qm", "b")
    import os
    cwd = os.getcwd()
    os.chdir(tmp_path)
    try:
        assert sorted(ci.changed(base, "HEAD")) == ["crates/x/src/lib.rs", "docs/lib.rs"]
    finally:
        os.chdir(cwd)


def path_deps() -> dict[str, set[str]]:
    """Workspace crate -> the crates of crates/ its manifest names by path (any dependency table)."""
    import tomllib
    out = {}
    for m in sorted((ROOT / "crates").glob("*/Cargo.toml")):
        man = tomllib.loads(m.read_text(encoding="utf-8"))
        tables = [man.get(k, {}) for k in ("dependencies", "dev-dependencies", "build-dependencies")]
        tables += [t.get(k, {}) for t in man.get("target", {}).values() for k in ("dependencies", "dev-dependencies", "build-dependencies")]
        out[m.parent.name] = {Path(v["path"]).name for t in tables for v in t.values() if isinstance(v, dict) and "path" in v}
    return {c: d & set(out) for c, d in out.items()}   # crates/vendor/ packages are build inputs of every job


def workspace_crates() -> set[str]:
    """The members of the root manifest: the graph above must read every one of them."""
    import tomllib
    members = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["members"]
    return {Path(m).name for m in members if m.startswith("crates/")}


def closure(crate: str) -> set[str]:
    deps, seen, todo = path_deps(), set(), [crate]
    while todo:
        c = todo.pop()
        if c not in seen:
            seen.add(c)
            todo += deps.get(c, ())
    return seen


def test_the_crate_lists_of_the_narrowed_jobs_are_cargos_graph():
    """`rust` builds mzlab-feat: a crate it depends on that is missing from the list would skip the job on its change."""
    assert set(ci.FEAT_CRATES) == closure("mzlab-feat")
    assert set(path_deps()) == workspace_crates() and "mzlab-core" in closure("mzlab-desktop")


def test_no_crate_depends_on_the_desktop_app():
    """The leaf rule of DESKTOP_NATIVE (site filter, pytest selection) holds only while the app is a leaf of the workspace."""
    assert [c for c, d in path_deps().items() if "mzlab-desktop" in d] == []
    assert ci.DESKTOP_NATIVE.match("crates/mzlab-desktop/src/main.rs") and ci.DESKTOP_NATIVE.match("crates/mzlab-desktop/build.rs")
    for f in ("crates/mzlab-desktop/tauri.conf.json", "crates/mzlab-desktop/DESKTOP_MIN", "crates/mzlab-desktop/shim/desktop-titlebar.css", "crates/mzlab-desktop/Cargo.toml",
              "crates/mzlab-desktop/prepare.py", "crates/mzlab-cli/src/main.rs"):
        assert not ci.DESKTOP_NATIVE.match(f), f


def test_feat_follows_the_crates_of_its_job():
    def flags(f):
        return ci.job_flags([f], True)
    for f in ("crates/mzlab-desktop/src/main.rs", "crates/mzlab-wasm/src/lib.rs", "crates/mzlab-cli/src/main.rs", "tools/controlla_rust.py"):
        assert flags(f) == {"feat": "false"}, f
    for f in ("crates/mzlab-feat/src/lib.rs", "crates/mzlab-core/src/lib.rs", "tests/golden/feat/cinetica_v1.json", "Cargo.lock", "rust-toolchain.toml", "crates/vendor/x/lib.rs",
              ".github/workflows/rust.yml", "tools/ci_inputs.py", "tools/ci_binari_test.py"):
        assert flags(f) == {"feat": "true"}, f
    assert ci.job_flags(["crates/mzlab-desktop/src/main.rs"], False) == {"feat": "true"}  # main always runs it


def test_the_native_sources_of_the_app_run_the_site_checks_on_main_only():
    f = ["crates/mzlab-desktop/src/main.rs", "crates/mzlab-desktop/tests/dad.rs", "docs/agenti/ci-fast.md"]
    assert ci.site_flags(f, True) == {"run": "false"} and ci.site_flags(f, False) == {"run": "true"}
    for one in ("crates/mzlab-desktop/tauri.conf.json", "crates/mzlab-desktop/DESKTOP_MIN", "crates/mzlab-desktop/shim/desktop-titlebar.css", "crates/mzlab-cli/src/main.rs", "mzlab/web/app.css"):
        assert ci.site_flags(f + [one], True) == {"run": "true"}, one


# the site-side sources (tests_e2e/, the tools of the sito-rust steps) that name the app, and what they read of it: none of it is under DESKTOP_NATIVE.
# A new name here means a look at what it reads before it joins the list.
SITE_NAMES_APP = {
    "tests_e2e/e2e_dad_centroid_twin.py", "tests_e2e/formati_aperti.py", "tests_e2e/e2e_library_transport.py",   # docstrings only
    "tests_e2e/e2e_samples_parity.py",   # docstring only
    "tests_e2e/e2e_draw_app_csp.py", "tools/versione.py", "tools/gate_release.py", "tools/release_bump.py",   # tauri.conf.json
    "tests_e2e/e2e_sidebar_button_fixed.py", "tests_e2e/e2e_app_narrow.py",   # shim/desktop-titlebar.css
    "tests_e2e/e2e_app_menu_update.py",   # shim/desktop-menu.js
    "tests_e2e/e2e_session_retry.py",   # shim/session-last.js
    "tools/build_site.py",   # DESKTOP_MIN
    "tools/controlla_i18n.py", "tools/indice.py",   # crate names in a list
    "tools/ci_inputs.py", "tools/ci_pytest_aree.py",   # this filter
}


def test_the_site_sources_that_name_the_app_are_known():
    sources = sorted(tracked("tests_e2e")) + sorted(ci.tool_closure())
    named = {f for f in sources if f.endswith((".py", ".sh")) and re.search(r"mzlab[-_]desktop", (ROOT / f).read_text(encoding="utf-8", errors="replace"))}
    assert named == SITE_NAMES_APP


def test_the_mac_tests_run_on_a_pull_request_that_changes_mac_code(tmp_path, monkeypatch, capsys):
    def mac(*f, diff="", pr=True):
        return ci.mac_flags(list(f), pr, diff)["mac_tests"] == "true"
    app = "crates/mzlab-desktop/"
    for f in ("src/assoc_mac.rs", "src/assoc_mac_tests.rs", "Info.plist", "tauri.macos.conf.json"):
        assert (ROOT / app / f).exists() and mac(app + f), f
    assert mac("crates/mzlab-chem/src/lib.rs") and mac(".github/workflows/desktop.yml")
    assert not mac(app + "src/main.rs", app + "src/assoc_win.rs", app + "tauri.conf.json", "mzlab/web/app.css", "crates/mzlab-core/src/lib.rs", diff="+let a = 1;\n--- a/macos.rs\n@@ fn macos()\n")
    assert mac(app + "src/main.rs", diff='+#[cfg(target_os = "macos")]\n') and mac(app + "Cargo.toml", diff='-objc2 = "0.6"\n')
    assert not mac(app + "src/assoc_mac.rs", pr=False)  # the macOS build of main and of the night has these tests already

    def git(*a):
        subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *a], cwd=tmp_path, check=True, capture_output=True)
    monkeypatch.chdir(tmp_path)
    monkeypatch.setenv("GITHUB_EVENT_NAME", "pull_request")
    src = tmp_path / app / "src/deep"
    src.mkdir(parents=True)
    git("init", "-q")
    seen = []
    for text in ("fn a() {}\n", "fn b() {}\n", "fn b() {}\n#[cfg(target_os = \"macos\")]\nfn c() {}\n"):
        (src / "x.rs").write_text(text, encoding="utf-8")
        git("add", ".")
        git("commit", "-qm", "x")
        if text != "fn a() {}\n":
            assert ci.main(["mac", "HEAD^1", "HEAD"]) == 0
            seen.append(capsys.readouterr().out.strip())
    assert seen == ["mac_tests=false", "mac_tests=true"]
    assert ci.main(["mac", "none", "HEAD"]) == 0 and capsys.readouterr().out.strip() == "mac_tests=true"  # a git error runs the tests
    assert "python3 tools/ci_inputs.py mac HEAD^1 HEAD" in (WORKFLOWS / "desktop.yml").read_text(encoding="utf-8")


def test_the_shim_runs_on_a_pull_request_for_the_app_and_the_scripts_its_tests_read():
    def shim(*f):
        return ci.shim_flags(list(f), True)["shim"] == "true"
    for f in ("crates/mzlab-desktop/src/main.rs", "crates/mzlab-desktop/shim/x.js", "crates/mzlab-desktop/tests/e2e_shim.py", "crates/mzlab-desktop/tauri.conf.json",
              ".github/workflows/desktop.yml", "tools/ci_inputs.py"):
        assert shim(f, "docs/agenti/ci-fast.md"), f
    assert not shim("crates/mzlab-core/src/lib.rs", "crates/mzlab-cli/src/main.rs", "mzlab/web/nativo.js", "tests_e2e/lib.py", "Cargo.lock", "docs/agenti/ci-fast.md")
    # shim_first_window.py reads TICPROV and OPENNOW: a change of the script that makes them passed a pull request and turned main red
    for f in ("mzlab/web/tic-provvisorio.js", "mzlab/web/open-now.js"):
        assert f in ci.shim_scripts() and shim(f), f
    assert len(ci.shim_scripts()) < 25  # a pattern that catches every script would run the 10 minute job on every pull request
    assert ci.shim_flags(["docs/agenti/ci-fast.md"], False) == {"shim": "true"}  # called by a release, app-main or the night: always
    wf = (WORKFLOWS / "desktop.yml").read_text(encoding="utf-8")
    assert "python3 tools/ci_inputs.py shim HEAD^1 HEAD" in wf
    assert "sparse-checkout" not in wf[wf.index("\n  plan:"):wf.index("\n  build:")]  # the tool is run from the checkout
    # what a pull request no longer tries is tried on main: app-main.yml calls this workflow and pages.yml has the app gate before the deploy
    assert "uses: ./.github/workflows/desktop.yml" in (WORKFLOWS / "app-main.yml").read_text(encoding="utf-8") and "\n  app-gate:" in (WORKFLOWS / "pages.yml").read_text(encoding="utf-8")


def test_rust_ok_accepts_a_skipped_job_only_when_its_flag_is_false():
    rs = (WORKFLOWS / "rust.yml").read_text(encoding="utf-8")
    assert 'python3 tools/ci_inputs.py jobs "$BASE" "$GITHUB_SHA"' in rs and 'echo "feat=true" >> "$GITHUB_OUTPUT"' in rs
    assert "if: needs.changes.outputs.rust == 'true' && needs.changes.outputs.feat == 'true'" in rs
    for flag, job in (("FEAT", "rust"), ("WASM", "rust-wasm")):
        assert f'if [ "${flag}_DIFF" = "true" ]; then [ "${flag}" = "success" ] || exit 1; else [ "${flag}" = "skipped" ] || exit 1; fi' in rs
        assert f"{flag}: ${{{{ needs.{job}.result }}}}" in rs
