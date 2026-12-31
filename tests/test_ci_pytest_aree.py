"""tools/ci_pytest_aree.py: which pytest files a pull request leaves out. Fake repository for the rules, the real one for the two cases the CI relies on."""
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import ci_pytest_aree as aree  # noqa: E402


def clear_caches():
    for f in (aree.helpers, aree.test_packages, aree.crate_dirs, aree.workspace, aree.embedded_by_dir):
        f.cache_clear()


@pytest.fixture
def repo(tmp_path, monkeypatch):
    def put(rel: str, text: str = "") -> None:
        (tmp_path / rel).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / rel).write_text(text, encoding="utf-8")
    put("tests/test_rust.py", "import cargo_util\n")
    put("tests/test_rust_web.py", "import cargo_util\nP = 'mzlab/web/index.html'\n")
    put("tests/test_rust_docs.py", "import cargo_util\nP = 'docs/a.json'\n")
    put("tests/test_plain.py", "import json\n")
    put("tests/test_viahelper.py", "import helper_build\n")
    put("tests/helper_build.py", "import subprocess\nsubprocess.run(['cargo', 'build'])\n")
    put("tests/cargo_util.py", "")
    put("tests/test_viahelper_node.py", "import cargo_util\nHELPER = 'hint_node.js'\n")
    put("tests/hint_node.js", 'require(path.join(__dirname, "..", "TP_Mine", "js", "form.js"))\n')
    put("tests/test_viamodule.py", "import cargo_util\nimport reads_docs\n")
    put("tests/reads_docs.py", "P = 'docs/x.json'\n")
    put("crates/x/src/lib.rs", 'const J: &str = include_str!("../../../mzlab/web/embedded.js");\n')
    monkeypatch.setattr(aree, "ROOT", tmp_path)
    clear_caches()
    yield tmp_path
    clear_caches()          # the crates of this repository must not answer for the real ones in the next test file of the same worker


def names(files: list[str]) -> set[str]:
    return set(aree.left_out(files))


def test_a_web_file_leaves_out_the_cargo_tests_that_never_read_the_web(repo):
    assert names(["mzlab/web/app.css"]) == {"tests/test_rust.py", "tests/test_rust_docs.py", "tests/test_viahelper.py", "tests/test_viahelper_node.py", "tests/test_viamodule.py"}


def test_the_area_of_a_node_helper_or_an_imported_module_selects_the_test(repo):
    assert "tests/test_viahelper_node.py" not in names(["TP_Mine/js/form.js"])  # hint_node.js loads TP_Mine/js/form.js
    assert "tests/test_viamodule.py" not in names(["docs/x.json"])  # reads_docs.py names docs/
    assert "tests/test_viahelper_node.py" in names(["docs/x.json"]) and "tests/test_viamodule.py" in names(["TP_Mine/js/form.js"])


def test_a_file_a_crate_embeds_selects_every_cargo_test(repo):
    assert names(["mzlab/web/embedded.js"]) == set()


def test_docs_leave_out_the_tests_that_do_not_name_docs(repo):
    assert names(["docs/agenti/x.json"]) == {"tests/test_rust.py", "tests/test_rust_web.py", "tests/test_viahelper.py", "tests/test_viahelper_node.py"}


@pytest.mark.parametrize("files", [
    ["crates/x/src/lib.rs"], ["Cargo.lock"], ["rust-toolchain.toml"],  # Rust inputs
    ["mzlab/web/app.css", ".github/workflows/test.yml"], ["mzlab/web/app.css", "mzlab/foo.py"], ["tools/x.py"],  # outside the known areas
    ["tests/conftest.py"], ["tests/golden/a.json"], [],  # tests/ infrastructure, no file
])
def test_everything_else_selects_every_test(repo, files):
    assert names(files) == set()


def test_a_changed_test_selects_itself(repo):
    assert names(["mzlab/web/app.css", "tests/test_rust.py"]) == {"tests/test_rust_docs.py", "tests/test_viahelper.py", "tests/test_viahelper_node.py", "tests/test_viamodule.py"}


def test_a_test_that_calls_no_cargo_is_never_left_out(repo):
    assert "tests/test_plain.py" not in names(["mzlab/web/app.css"]) | names(["docs/x.json"])


def test_the_import_of_a_module_that_calls_cargo_counts(repo):
    assert aree.calls_cargo(repo / "tests/test_viahelper.py") and not aree.calls_cargo(repo / "tests/test_plain.py")


def run_main(monkeypatch, capsys, event: str, files: list[str], build: bool = False) -> str:
    monkeypatch.setenv("GITHUB_EVENT_NAME", event)
    monkeypatch.delenv("GITHUB_OUTPUT", raising=False)
    monkeypatch.setattr(aree, "changed", lambda base: files)
    assert aree.main((["--build"] if build else []) + ["abc123"]) == 0
    return capsys.readouterr().out


def test_only_a_pull_request_is_reduced(repo, monkeypatch, capsys):
    for event in ("push", "merge_group", "workflow_dispatch"):
        assert "--ignore" not in run_main(monkeypatch, capsys, event, ["mzlab/web/app.css"])
    out = run_main(monkeypatch, capsys, "pull_request", ["mzlab/web/app.css"])
    assert "--ignore=tests/test_rust.py" in out and "--ignore=tests/test_plain.py" not in out and "cargo=true" in out  # test_rust_web still calls cargo


def test_prebuilt_has_nothing_to_build_only_when_no_cargo_test_is_left(repo, monkeypatch, capsys):
    (repo / "tests/test_rust_web.py").unlink()  # the web reader is the only cargo test a web change keeps
    assert "solo=true" in run_main(monkeypatch, capsys, "pull_request", ["mzlab/web/app.css"], build=True)
    assert run_main(monkeypatch, capsys, "pull_request", ["crates/x/src/lib.rs"], build=True) == ""
    assert run_main(monkeypatch, capsys, "push", ["mzlab/web/app.css"], build=True) == ""


def test_in_the_real_repository_a_stylesheet_skips_the_parity_tests_and_a_core_file_skips_nothing():
    out = set(aree.left_out(["mzlab/web/app.css"]))
    assert "tests/test_lettori_parita.py" in out and "tests/test_proxy.py" not in out  # test_proxy reads mzlab/web
    assert aree.left_out(["crates/mzlab-core/src/lib.rs"]) == [] and aree.left_out([".github/workflows/test.yml"]) == []
    assert aree.embedded() and all((ROOT / f).exists() for f in aree.embedded())


def test_in_the_real_repository_the_nominal_hint_test_follows_the_file_its_node_helper_loads():
    assert "tests/test_estimate_nominal_wasm.py" not in aree.left_out(["TP_Mine/js/32_pipeline_form.js"])
    assert "tests/test_estimate_nominal_wasm.py" in aree.left_out(["mzlab/web/app.css"])  # only the TP_Mine file reaches it


def test_the_native_sources_of_the_app_select_only_the_tests_that_name_it_or_walk_the_crates(repo):
    (repo / "tests/test_rust_app.py").write_text("import cargo_util\nP = 'crates/mzlab-desktop/tauri.conf.json'\n", encoding="utf-8")
    (repo / "tests/test_rust_walk.py").write_text("import cargo_util\nFILES = (ROOT / 'crates').rglob('*.rs')\n", encoding="utf-8")
    out = names(["crates/mzlab-desktop/src/main.rs", "crates/mzlab-desktop/tests/dad.rs"])
    assert {"tests/test_rust_app.py", "tests/test_rust_walk.py", "tests/test_plain.py"}.isdisjoint(out)
    assert {"tests/test_rust.py", "tests/test_rust_web.py", "tests/test_viahelper.py"} <= out
    # its manifest, tauri.conf.json and shim/ are inputs like any crate file
    assert names(["crates/mzlab-desktop/tauri.conf.json"]) == set() == names(["crates/mzlab-desktop/src/main.rs", "crates/mzlab-cli/src/main.rs"])


def test_in_the_real_repository_an_app_source_keeps_the_app_parity_tests():
    out = set(aree.left_out(["crates/mzlab-desktop/src/main.rs"]))
    assert "tests/test_parita_rotte_app.py" not in out and "tests/test_ci_inputs.py" not in out and "tests/test_lettori_parita.py" in out


@pytest.fixture
def crates(repo):
    def put(rel: str, text: str) -> None:
        (repo / rel).parent.mkdir(parents=True, exist_ok=True)
        (repo / rel).write_text(text, encoding="utf-8")
    put("crates/a/Cargo.toml", '[package]\nname = "pa"\n[dependencies]\npb = { path = "../b" }\n')
    put("crates/b/Cargo.toml", '[package]\nname = "pb"\n[target.wasm32.dependencies]\nserde = "1"\n')
    put("crates/c/Cargo.toml", '[package]\nname = "pc"\n[dev-dependencies]\npb = { path = "../b" }\n')
    put("crates/d/Cargo.toml", '[package]\nname = "pd"\n')
    put("crates/d/src/lib.rs", 'const J: &str = include_str!("../../../docs/d.json");\n')
    put("tests/test_build_a.py", "from cargo_util import build\nbuild('--release', '-p', 'pa')\n")
    put("tests/test_build_c.py", "from cargo_util import example\nexample('pc', 'demo')\n")
    put("tests/test_build_cli.py", "import cargo_util as cu\ncu.cli('--help')\n")
    put("tests/test_build_dyn.py", "from cargo_util import build\nfor n in NAMES:\n    build('-p', n)\n")
    put("tests/test_build_list.py", "import subprocess\nsubprocess.run(['cargo', 'test', '-p', 'pd'])\n")
    put("tests/test_build_var.py", "import subprocess\nsubprocess.run(['cargo', 'test', '-p', 'pd', '--test', NAME])\n")
    put("tests/test_build_star.py", "import subprocess\nsubprocess.run(['cargo', 'test', '-p', 'pd', *EXTRA])\n")
    put("tests/test_build_pkgflag.py", "import subprocess\nNAME = 'smoke'\nsubprocess.run(['cargo', 'test', '-p', 'pd', '--test', NAME, '--package', 'pa'])\n")
    put("tests/test_build_attached.py", "import subprocess\nNAME = 'smoke'\nsubprocess.run(['cargo', 'test', '-p', 'pd', '--test', NAME, '-ppa'])\nsubprocess.run(['cargo', 'test', '-p', 'pd', '--package=pa'])\n")
    put("tests/test_build_attached_helper.py", "from cargo_util import build\nbuild('-p', 'pd', '-ppa')\n")
    put("tests/test_build_flag.py", "import subprocess\nFLAG = '-p'\nsubprocess.run(['cargo', 'test', '-p', 'pd', FLAG, 'pa'])\n")
    put("tests/test_build_pkg.py", "from pkgmod import x\n")
    put("tools/pkgmod.py", "import subprocess\nsubprocess.run(['cargo', 'test', '-p', 'pa'])\n")
    put("tools/pkgmod/__init__.py", "x = 1\n")
    put("tests/test_build_pvar.py", "import subprocess\nsubprocess.run(['cargo', 'test', '-p', PKG])\n")
    return repo


def test_a_crate_file_selects_only_the_tests_whose_builds_reach_it(crates):
    out = names(["crates/c/src/lib.rs"])
    assert "tests/test_build_a.py" in out and "tests/test_build_list.py" in out
    assert {"tests/test_build_c.py", "tests/test_build_dyn.py", "tests/test_rust.py", "tests/test_viahelper.py"}.isdisjoint(out)
    out = names(["crates/b/src/lib.rs"])                    # pa and pc both depend on pb (a dev-dependency counts)
    assert {"tests/test_build_a.py", "tests/test_build_c.py"}.isdisjoint(out) and "tests/test_build_list.py" in out


def test_every_test_with_a_build_it_cannot_read_stays_selected(crates):
    for f in ("crates/a/src/lib.rs", "crates/d/src/lib.rs", "crates/zzz/src/lib.rs"):
        assert "tests/test_build_dyn.py" not in names([f]) and "tests/test_viahelper.py" not in names([f])
    assert aree.test_packages(crates / "tests/test_build_dyn.py") is None and aree.test_packages(crates / "tests/test_build_a.py") == {"pa"}
    assert aree.test_packages(crates / "tests/test_build_cli.py") == {"mzlab-cli"}           # not in this workspace: every Rust input counts
    assert aree.crate_dirs(crates / "tests/test_build_cli.py") is None


def test_a_variable_that_names_no_package_does_not_hide_the_packages(crates):
    """`--test NAME` or a path after `--` names no crate; a `*args` or a variable right after `-p` could, so those stay unknown."""
    assert aree.test_packages(crates / "tests/test_build_var.py") == {"pd"}
    assert aree.test_packages(crates / "tests/test_build_star.py") is None
    assert aree.test_packages(crates / "tests/test_build_pvar.py") is None
    assert aree.test_packages(crates / "tests/test_build_flag.py") == {"pa", "pd"}   # FLAG is bound only to '-p': it counts as that literal
    assert aree.test_packages(crates / "tests/test_build_pkgflag.py") is None        # `--package` is another selector
    assert aree.test_packages(crates / "tests/test_build_attached.py") is None       # `-ppa` and `--package=pa` are selectors too
    assert aree.packages_in("from cargo_util import build\nbuild('-p', 'pd', '-ppa')") is None
    assert "pkgmod.py" not in [p.name for p, _ in aree.helpers(crates / "tests/test_build_pkg.py")]      # the package wins over a module of the same name
    out = names(["crates/a/src/lib.rs"])
    assert "tests/test_build_var.py" in out and {"tests/test_build_star.py", "tests/test_build_pvar.py"}.isdisjoint(out)      # names() = the tests left out


def test_lockfile_toolchain_and_an_embedded_file_follow_the_crate(crates):
    assert names(["Cargo.lock"]) == set() == names(["rust-toolchain.toml"])
    out = names(["docs/d.json"])
    assert "tests/test_build_list.py" not in out and "tests/test_build_a.py" in out


HEAD = "from cargo_util import build, example\nimport subprocess\nimport shutil\n"


def probe(root: Path, text: str):
    """The packages of a one-file test written under `root` (the caches of the module are per path)."""
    (root / "tests/test_probe.py").write_text(text, encoding="utf-8")
    for f in (aree.helpers, aree.test_packages, aree.crate_dirs):
        f.cache_clear()
    return aree.test_packages(root / "tests/test_probe.py")


@pytest.mark.parametrize("body, packages", [
    ("for p in ('pa', 'pd'):\n    build('-p', p)\n", {"pa", "pd"}),                                   # a name that only a literal loop binds
    ("for crate, pkg in (('x', 'pa'), ('y', 'pd')):\n    build('-p', pkg)\n", {"pa", "pd"}),         # one position of every tuple
    ("for extra in ((), ('--features', 'f')):\n    build('-p', 'pa', *extra)\n", {"pa"}),            # a `*args` that a literal loop binds
    ("example(PKG, 'demo')\nPKG = 'pc'\n", {"pc"}),
    ("def f(p):\n    build('-p', p)\n", None),                                                         # a parameter can hold anything
    ("P = 'pa'\nP = other()\nbuild('-p', P)\n", None),                                                # one binding that is no literal spoils the name
    ("for p in ('pa', 'pd'):\n    pass\nfor p in NAMES:\n    build('-p', p)\n", None),
    ("build('-p', 'pa', *EXTRA)\n", None),
    ("build('-p', 'pa')\ndef build(work, n):\n    return n\nbuild(1, 2)\n", None),               # `build` is bound twice: the import and the def
    ("subprocess.run(['cargo', 'test', '-p', 'pa'])\nassert all(shutil.which(x) for x in ('cargo', 'node'))\n", {"pa"}),   # a loop over tools runs nothing
    ("subprocess.run(['cargo', 'test', '-p', 'pa'])\nshutil.which('cargo')\n", {"pa"}),
    ("run('cargo', 'test', '-p', 'pd', '--test', 't')\n", {"pd"}),                                      # any call whose first argument is cargo
    ("run('cargo', 'test', '--workspace')\n", None),
    ("EXTRA = ['-p', 'pa']\nEXTRA.extend(['-p', 'pd'])\nbuild(*EXTRA)\n", None),                      # a list can change before the call
    ("P = 'pa'\nmatch d:\n    case {'pkg': P}:\n        build('-p', P)\n", None),                      # a match pattern binds a name too
    ("for tool in ('cargo',):\n    run(tool, 'build', '-p', 'pd')\n", {"pd"}),                          # a command name bound to cargo
    ("for tool in ('cargo', 'node'):\n    shutil.which(tool)\n", None),
    ("from cargo_util import cli_argv\nTOOL = 'cargo'\ncli_argv(TOOL, '-p', 'mzlab-core')\n", {"mzlab-cli"}),   # a helper keeps its meaning before the command rule
    ("ARGS = ['-p', 'pa']\nbuild(*ARGS)\n", None),                                                   # another module can import a module-level list and extend it
    ("def f():\n    args = ['-p', 'pa']\n    build(*args)\n", {"pa"}),
    ("if X:\n    ARGS = ['-p', 'pa']\nbuild(*ARGS)\n", None),                                        # a list bound inside a module-level block is a module-level list too
    ("try:\n    ARGS = ['-p', 'pa']\nexcept E:\n    pass\nbuild(*ARGS)\n", None),
    ("build = other\nbuild('-p', 'pa')\n", None),                                                    # a rebound helper name may call anything
])
def test_names_bound_only_to_literals_are_read_and_the_others_stay_unknown(crates, body, packages):
    assert probe(crates, HEAD + body) == (frozenset(packages) if packages else None)


def test_only_the_helpers_of_cargo_util_count_as_helpers(crates):
    """`build(work, 8)` of a test is no cargo_util.build; `mzidx.build(...)` or `cp.build(...)` neither. Building through ci_prebuilt keeps the packages unknown."""
    assert probe(crates, "from cargo_util import build as build_cargo\nbuild_cargo('-p', 'pa')\nmzidx.build(run, dest)\nwork(build_ids, 8)\n") == {"pa"}
    assert probe(crates, "import cargo_util as cu\nimport ci_prebuilt as cp\ncu.build('-p', 'pa')\ncp.build('g', [])\n") is None
    assert probe(crates, "import cargo_util as cu\nfrom ci_prebuilt import canon\ncu.build('-p', 'pa')\ncanon(['x'])\n") == {"pa"}
    assert probe(crates, "from ci_prebuilt import *\nfrom cargo_util import cli\ncli('x')\nbuild('native', out)\n") is None
    assert probe(crates, "import tools.ci_prebuilt\nfrom cargo_util import cli\ncli('x')\ntools.ci_prebuilt.build('native', out)\n") is None
    (crates / "tests/helpers.py").write_text("from cargo_util import build\n", encoding="utf-8")
    assert probe(crates, "from cargo_util import cli\nfrom helpers import build\ncli('x')\nbuild('-p', 'pa')\n") is None      # a re-export of a helper hides its packages
    assert probe(crates, "from cargo_util import cli\nfrom other import build\ncli('x')\nbuild('-p', 'pa')\n") == {"mzlab-cli"}      # a module that never imports cargo_util is no re-export
    assert probe(crates, "from cargo_util import cli\nimport helpers\ncli('x')\nhelpers.build('-p', 'pa')\n") is None
    assert probe(crates, "from cargo_util import cli\nfrom helpers import build as cargo_build\ncli('x')\ncargo_build('-p', 'pa')\n") is None      # the alias still names the re-exported helper


# the tests of the real repository whose packages stay unknown (so every Rust input selects them), by reason; make a new test's cargo call literal instead of adding it here
STAY_UNKNOWN = {
    "wbench has its own Cargo workspace under tools/banco_wasm, outside crates/": ["test_banco_wasm"],
    "it builds the packages of the tests it runs (tools/verifica.py)": ["test_ci_e2e_cambiati", "test_verifica_aree", "test_verifica_budget", "test_verifica_cap", "test_verifica_sito", "test_verifica_skip", "test_verifica_timeout"],
    "its cargo wrapper takes `*args` from the caller": ["test_flow_determinismo"],
    "it walks the whole workspace (`cargo metadata`)": ["test_third_party_notices"],
    "it probes or installs tools (`cargo --version`, `cargo install`), no package": ["test_ci_prebuilt", "test_ci_sito_pages", "test_ci_tool", "test_ci_toolchain", "test_prepara_sito_up_to_date"],
    "it only names cargo (a skip condition, a fixture, a table of commands) and may read crate files": [
        "test_ci_cargo_famiglie", "test_ci_inputs", "test_ci_night_plan", "test_ci_pytest_aree", "test_ci_pytest_doppi", "test_ci_quick_tests", "test_ci_tests_ran", "test_controlla_rust_fmt", "test_coverage_map", "test_feedback_worker",
        "test_fondi_main", "test_metriche", "test_metriche_copilot", "test_metriche_trend", "test_tipi_noany", "test_verifica_where", "test_verita_identificazione", "test_wasm_lanes", "test_wasm_leg_guard"],
}


def test_every_test_whose_packages_stay_unknown_is_listed_with_its_reason():
    clear_caches()
    unknown = {t.stem for t in aree.tests() if aree.calls_cargo(t) and aree.crate_dirs(t) is None}
    listed = {n for names_ in STAY_UNKNOWN.values() for n in names_}
    assert unknown <= listed, f"name the packages literally (`-p X`, `example('X', ...)`) or list the reason in STAY_UNKNOWN: {sorted(unknown - listed)}"
    assert listed <= {t.stem for t in aree.tests()}, "a listed test is gone"


def test_standalone_benchmark_runs_for_reader_and_benchmark_changes():
    clear_caches()
    test = ROOT / "tests/test_banco_wasm.py"
    assert aree.calls_cargo(test)
    for path in ("crates/mzlab-core/src/raw.rs", "tools/banco_wasm/src/lib.rs", "tools/banco_wasm/Cargo.toml"):
        assert not aree.reduces([path]) or aree.selected(test, [path], set(), {}), path


def test_a_cargo_call_through_run_is_read_in_the_real_repository():
    """`run("cargo", "test", "-p", "mzlab-desktop", ...)` names a package like a list does: the app parity test must see the app crate."""
    for f in (aree.helpers, aree.test_packages, aree.crate_dirs):
        f.cache_clear()
    assert "mzlab-desktop" in aree.test_packages(ROOT / "tests/test_parita_rotte_app.py")
    assert "mzlab-core" in aree.test_packages(ROOT / "tests/test_memoria_limite_wasm.py")


def test_a_prebuilt_group_is_skipped_when_no_selected_test_needs_it(crates, monkeypatch, capsys):
    import ci_prebuilt
    monkeypatch.setattr(ci_prebuilt, "GROUPS", {"g1": ["build -p pa"], "g2": ["build -p pd"]})
    for t in ("test_build_dyn.py", "test_build_cli.py", "test_rust.py", "test_rust_web.py", "test_rust_docs.py", "test_viahelper.py", "test_viahelper_node.py", "test_viamodule.py", "test_build_var.py", "test_build_star.py", "test_build_pvar.py", "test_build_flag.py", "test_build_pkgflag.py", "test_build_attached.py", "test_build_attached_helper.py", "test_build_pkg.py"):
        (crates / "tests" / t).unlink()                  # only the tests with known builds are left
    def run(group, files):
        monkeypatch.setenv("GITHUB_EVENT_NAME", "pull_request")
        monkeypatch.delenv("GITHUB_OUTPUT", raising=False)
        monkeypatch.setattr(aree, "changed", lambda base: files)
        assert aree.main(["--build", "abc", "--group", group]) == 0
        return capsys.readouterr().out
    assert run("g2", ["crates/a/src/lib.rs"]) == "solo=true\n" and run("g1", ["crates/a/src/lib.rs"]) == ""
    assert run("g2", ["crates/d/src/lib.rs"]) == "" and run("g1", ["crates/d/src/lib.rs"]) == "solo=true\n"


def test_the_real_crates_answer_again_after_an_invented_repository():
    """Runs right after a test on invented crates: their workspace once stayed in the cache, and the next test file of the same worker was red or green by the order of the files."""
    assert "mzlab-feat" in (aree.closure({"mzlab-feat-wasm"}) or ())


def test_the_programs_are_built_when_a_browser_test_starts_one():
    """The job `e2e-cambiati` takes mzlab-cli from the native group: it is built also when only a browser test needs it."""
    assert aree.browser_tests_need_programs({"tests_e2e/e2e_flow_terminal.py"})
    assert not aree.browser_tests_need_programs({"tests_e2e/e2e_foglia.py"})
