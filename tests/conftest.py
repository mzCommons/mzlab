"""Shared pytest set-up."""
import os
import tempfile
from pathlib import Path

# A git hook run from a worktree hands GIT_DIR (the worktree's git folder) to everything below it. A test that runs `git init` in a temporary folder then
# re-initialises that real folder and flips `core.bare` to true in the shared config (GIT-BARE-FLIP). Same list as tools/pre_pr.py GIT_LOCATION.
for _v in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_PREFIX", "GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_NAMESPACE"):
    os.environ.pop(_v, None)

# the .mzidx files the tests build go to a folder of their own, not to ~/.cache/mzlab
os.environ.setdefault("MZLAB_CACHE", tempfile.mkdtemp(prefix="mzlab-cache-"))

# the node processes started by the tests get I18N (English catalog) before the page scripts
os.environ["NODE_OPTIONS"] = (os.environ.get("NODE_OPTIONS", "") + f" --require={Path(__file__).with_name('node_i18n.js')}").strip()


# ------------------------------------------------------------ the readers of the untargeted tables are Rust (crates/mzlab-feat-table-wasm): the node tests that read a table load them
import pytest  # noqa: E402

_ROOT = Path(__file__).resolve().parent.parent
_IMPORT_TESTS = {"test_untarget": None, "test_untarget_match": None, "test_untarget_export": None, "test_untarget_veri": None,
                 "test_fair": {"test_gnps_package_is_read_back_by_the_untargeted_readers", "test_quant_header_and_rows_follow_the_mzmine_format", "test_subset_edges_and_no_ms2",
                              "test_the_mzfinder_table_is_written_by_the_engine"}}


@pytest.fixture(scope="session")
def _import_pkg(tmp_path_factory):
    """The .wasm of the readers for node (wasm-bindgen --target nodejs); None only on a machine without cargo, wasm-bindgen or node, never in CI. A failed build or wasm-bindgen run raises."""
    from cargo_util import CI, installed, run, tools_missing
    if tools_missing() and not CI:
        return None
    out = tmp_path_factory.mktemp("import-wasm")
    for cmd in (None if installed("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-table-wasm") else ["cargo", "build", "--release", "--locked", "--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-table-wasm"],
                ["wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(out), "target/wasm32-unknown-unknown/release/mzlab_feat_table_wasm.wasm"]):
        if cmd:
            run(*cmd)
    return out


def _with_pkg(pkg):
    if pkg is None:
        pytest.skip("cargo, wasm-bindgen or node not available (the readers of the tables are Rust)")
    mp = pytest.MonkeyPatch()
    mp.setenv("MZLAB_IMPORT_PKG", str(pkg))
    return mp


@pytest.fixture(scope="module", autouse=True)
def _import_env_module(request):
    """Whole modules that read tables (also before their own fixtures run)."""
    if request.module.__name__.rsplit(".", 1)[-1] not in _IMPORT_TESTS or _IMPORT_TESTS[request.module.__name__.rsplit(".", 1)[-1]] is not None:
        yield
        return
    mp = _with_pkg(request.getfixturevalue("_import_pkg"))
    yield
    mp.undo()


@pytest.fixture(autouse=True)
def _import_env_test(request):
    """The tests of a module that otherwise does not need the readers."""
    only = _IMPORT_TESTS.get(request.module.__name__.rsplit(".", 1)[-1])
    if not only or request.node.name not in only:
        yield
        return
    mp = _with_pkg(request.getfixturevalue("_import_pkg"))
    yield
    mp.undo()
