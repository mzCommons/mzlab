"""tools/ci_prebuilt.py and the prebuilt path of tests/cargo_util.py: the key of a build, the install of a prebuilt file, and that every build the tests ask for is one the `prebuilt` jobs make."""
import ast
import json
import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(ROOT / "tests"))
import cargo_util as cu  # noqa: E402
import ci_prebuilt as cp  # noqa: E402

W = "wasm32-unknown-unknown"


def test_canon_ignores_flag_order_and_noise():
    a = cp.canon(["build", "--release", "--locked", "-q", "--target", W, "-p", "mzlab-wasm"])
    assert a == cp.canon(["build", "-p", "mzlab-wasm", "--target", W]) == [f"{W}|mzlab-wasm|||"]
    assert cp.canon(["build", "-p", "mzlab-wasm", "-p", "mzlab-rotte-wasm", "--target", W]) == [f"{W}|mzlab-wasm|||", f"{W}|mzlab-rotte-wasm|||"]
    assert cp.canon(["run", "-p", "mzlab-cli", "--", "--target", "x"]) == ["host|mzlab-cli|||"]
    assert cp.canon(["build", "-p", "a", "--no-default-features", "--features", "y,x"]) == ["host|a|nd|x,y|"]


@pytest.mark.parametrize("args", [["test", "-p", "mzlab-cli"], ["build", "-p", "mzlab-cli", "--bin", "x"], ["build", "--manifest-path", "x"], []])
def test_canon_refuses_what_it_does_not_know(args):
    assert cp.canon(args) == []


def test_outputs():
    assert cp.outputs(f"{W}|mzlab-lettori-wasm|nd|sciex|") == [f"target/{W}/release/mzlab_lettori_wasm.wasm"]
    assert cp.outputs("host|mzlab-cli|||") == ["target/release/mzlab-cli"]
    assert cp.outputs("host|mzlab-core|||mzidx") == ["target/release/examples/mzidx"]


def keys():
    return {k for g in cp.GROUPS.values() for line in g for k in cp.canon(line.split())}


def test_every_group_line_is_a_build():
    assert all(cp.canon(line.split()) for g in cp.GROUPS.values() for line in g)


def test_the_builds_of_the_tests_are_prebuilt():
    """Every cargo_util call of the tests with literal arguments names a build listed in GROUPS (a new one must be added there, or it runs cargo in every shard)."""
    known, bad = keys(), []
    for f in sorted((ROOT / "tests").glob("test_*.py")) + [ROOT / "tests" / "conftest.py"]:
        for n in ast.walk(ast.parse(f.read_text(encoding="utf-8"))):
            if not (isinstance(n, ast.Call) and isinstance(n.func, ast.Name)) or not all(isinstance(a, ast.Constant) for a in n.args):
                continue
            a = [x.value for x in n.args]
            if n.func.id in ("build", "installed", "wasm_module"):
                ks = cp.canon(["build", *a])
            elif n.func.id in ("example", "example_argv") and len(a) >= 2:
                feat = [x for kw in n.keywords if kw.arg == "features" for x in ("--features", kw.value.value)]
                ks = cp.canon(["build", "-p", a[0], *feat, "--example", a[1]])
            else:
                continue
            bad += [f"{f.name}:{n.lineno} {k}" for k in ks if k not in known]
    assert not bad, bad


@pytest.fixture
def prebuilt(tmp_path, monkeypatch):
    d, root = tmp_path / "pre", tmp_path / "repo"
    key = f"{W}|mzlab-wasm|||"
    (d / cp.stored(key)).parent.mkdir(parents=True)
    (d / cp.stored(key)).write_bytes(b"wasm")
    (d / "manifest-wasm-a.json").write_text(json.dumps({key: cp.stored(key)}))
    root.mkdir()
    monkeypatch.setattr(cu, "ROOT", root)
    monkeypatch.setattr(cu, "_manifest", None)
    monkeypatch.setattr(cu, "_native", set())
    monkeypatch.setenv("MZLAB_PREBUILT", str(d))
    monkeypatch.setenv("MZLAB_PREBUILT_MISSES", str(tmp_path / "misses.txt"))
    return root


def test_a_listed_build_is_installed_and_an_unlisted_one_is_recorded(prebuilt, tmp_path):
    assert cu.installed("--target", W, "-p", "mzlab-wasm")
    assert (prebuilt / f"target/{W}/release/mzlab_wasm.wasm").read_bytes() == b"wasm"
    assert not cu.installed("-p", "mzlab-cli")
    assert (tmp_path / "misses.txt").read_text().split() == ["host|mzlab-cli|||"]


def test_prebuilt_cli_survives_a_stale_cargo_family_mirror(prebuilt, tmp_path, monkeypatch):
    """Another worker can mirror its cached CLI between choosing a path and executing it."""
    monkeypatch.setattr(cu, "_cli_copy", None)
    d = tmp_path / "pre"
    key = "host|mzlab-cli|||"
    artifact = d / cp.stored(key)
    artifact.parent.mkdir(parents=True)
    artifact.write_bytes(b"current")
    (d / "manifest-native.json").write_text(json.dumps({key: cp.stored(key)}))

    argv = cu.cli_argv("flow", "report", "--facts")
    assert argv[1:] == ["flow", "report", "--facts"]
    binary = cu.cli_bin()
    shared = prebuilt / "target/release/mzlab-cli"
    shared.parent.mkdir(parents=True, exist_ok=True)
    stale = tmp_path / "cached-cli"
    stale.write_bytes(b"stale")
    stale.replace(shared)

    assert Path(argv[0]).read_bytes() == b"current"
    assert binary.read_bytes() == b"current"
    assert Path(cu.cli_argv("table", "diff")[0]).read_bytes() == b"current"
    assert cu.cli_bin().read_bytes() == b"current"


def test_without_the_variable_nothing_is_installed(prebuilt, monkeypatch):
    monkeypatch.delenv("MZLAB_PREBUILT")
    assert not cu.installed("--target", W, "-p", "mzlab-wasm")
    assert not (prebuilt / "target").exists()


def test_misses_prints_the_most_frequent_first(tmp_path, capsys):
    f = tmp_path / "m.txt"
    f.write_text("a\nb\nb\n")
    cp.misses(f)
    assert capsys.readouterr().out.splitlines() == ["   2  b", "   1  a", "2 builds not prebuilt"]


def test_no_test_module_redefines_what_it_imports_from_cargo_util():
    """`def build(...)` next to `from cargo_util import build` silently replaces the helper (the call then fails at run time, in a fixture)."""
    bad = []
    for f in sorted((ROOT / "tests").glob("test_*.py")):
        tree = ast.parse(f.read_text(encoding="utf-8"))
        imported = {a.asname or a.name for n in tree.body if isinstance(n, ast.ImportFrom) and n.module == "cargo_util" for a in n.names}
        bad += [f"{f.name}:{n.lineno} {n.name}" for n in tree.body if isinstance(n, ast.FunctionDef) and n.name in imported]
    assert not bad, bad


def test_every_cargo_util_helper_a_test_calls_is_imported_or_defined():
    """A call to build/cli/example/... in a module that neither imports nor defines it fails only when its fixture runs (and only where cargo is installed)."""
    helpers, bad = {"build", "cli", "example", "installed", "cli_argv", "example_argv", "build_example", "wasm_module"}, []
    for f in sorted((ROOT / "tests").glob("test_*.py")) + [ROOT / "tests" / "conftest.py"]:
        tree = ast.parse(f.read_text(encoding="utf-8"))
        known = set()
        for n in ast.walk(tree):
            if isinstance(n, ast.ImportFrom):
                known |= {a.asname or a.name for a in n.names}
            elif isinstance(n, (ast.FunctionDef, ast.ClassDef)):
                known.add(n.name)
            elif isinstance(n, ast.Name) and isinstance(n.ctx, ast.Store):
                known.add(n.id)
        used = {n.func.id for n in ast.walk(tree) if isinstance(n, ast.Call) and isinstance(n.func, ast.Name) and n.func.id in helpers}
        bad += [f"{f.name}: {h}" for h in sorted(used - known)]
    assert not bad, bad


def test_the_prebuilt_jobs_keep_no_cache():
    """A cache of these jobs gained no time and pushed the useful caches out of the 10 GB of the repository (test.yml, comment of the job)."""
    lines = (ROOT / ".github/workflows/test.yml").read_text(encoding="utf-8").splitlines()
    job = "\n".join(lines[lines.index("  prebuilt:"):lines.index("  pytest-shard:")])
    assert "actions/cache/" not in job and 'ci_prebuilt.py build "${{ matrix.parte }}"' in job


def test_the_lanes_hold_every_build_once():
    for group, lanes in cp.LANES.items():
        ks = [k for lane in lanes for line in lane for k in cp.canon(line.split())]
        assert len(ks) == len(set(ks)) == len(cp.GROUPS[group]), group
        assert len({cp.lane_dir(group, i) for i in range(len(lanes))}) == len(lanes)
    for name, key in (("test.yml", "parte"), ("notte.yml", "group")):   # the matrix of the `prebuilt` job: a group it lacks is built by every shard
        line = next(x for x in (ROOT / ".github/workflows" / name).read_text(encoding="utf-8").splitlines() if x.strip().startswith(f"{key}: [native"))
        assert set(line.split("[")[1].rstrip("]").split(", ")) == set(cp.LANES), name


@pytest.fixture
def lanes(tmp_path, monkeypatch):
    """Two lanes of a fake group and a `cargo` that writes the file of each build into CARGO_TARGET_DIR (its text names the directory and the features)."""
    def cargo(cmd, cwd, env):
        args = cmd[1:]
        if "bad" in args:
            return SimpleNamespace(returncode=101)
        for key in cp.canon(args):
            f = Path(env["CARGO_TARGET_DIR"]) / Path(cp.outputs(key)[0]).relative_to("target")
            f.parent.mkdir(parents=True, exist_ok=True)
            f.write_text(f"{Path(env['CARGO_TARGET_DIR']).name} {key}")
        return SimpleNamespace(returncode=0)
    monkeypatch.setattr(cp, "ROOT", tmp_path / "repo")
    monkeypatch.setattr(cp.subprocess, "run", cargo)
    monkeypatch.setitem(cp.LANES, "g", [[f"build --target {W} -p a --features x", f"build --target {W} -p a --features y"], ["build -p b", "build -p bad", "build -p c --example e"]])
    return tmp_path / "out"


def test_build_stores_the_file_of_every_lane_right_after_its_build(lanes):
    assert cp.build("g", lanes) == 1   # one build failed: the others are stored all the same
    m = json.loads((lanes / "manifest-g.json").read_text())
    assert set(m) == {f"{W}|a||x|", f"{W}|a||y|", "host|b|||", "host|c|||e"}
    # the two feature sets of crate `a` write one path of the lane: each was copied before the next build
    assert {k: (lanes / v).read_text() for k, v in m.items()} == {k: f"g-{0 if '|a|' in k else 1} {k}" for k in m}


def test_build_is_green_when_every_build_is(lanes):
    cp.LANES["g"][1].remove("build -p bad")
    assert cp.build("g", lanes) == 0


def test_the_programs_of_sito_native_are_built_in_target_and_listed(lanes, monkeypatch):
    monkeypatch.setattr(cp, "E2E", ["build -p b", "build -p c --example e"])
    assert cp.build_e2e(lanes) == 0
    m = json.loads((lanes / "manifest-e2e.json").read_text())
    assert {k: (lanes / v).read_text() for k, v in m.items()} == {k: f"target {k}" for k in ("host|b|||", "host|c|||e")}


def test_sito_native_builds_every_program_sito_e2e_builds():
    """`sito-native` of sito-rust.yml builds them so that `cargo` of tools/ci_cargo only copies them in `sito-e2e`: a build it lacks is compiled there again."""
    wf = (ROOT / ".github/workflows/sito-rust.yml").read_text(encoding="utf-8")
    job = wf.split("\n  sito-e2e:\n")[1].split("\n  sito-wasm:\n")[0]
    own = [line.strip() for line in job.splitlines() if line.strip().startswith("cargo build")]
    keys = {k for line in cp.E2E for k in cp.canon(line.split())}
    assert own and all(set(cp.canon(line.split()[1:])) <= keys for line in own)
    assert 'ci_prebuilt.py build e2e "$RUNNER_TEMP/prebuilt"' in wf and "tools/ci_cargo" in job


def test_build_makes_the_shared_target_directory_before_the_lanes(lanes, monkeypatch):
    """Two lanes creating `target/fam` at the same moment end with «failed to create directory ...: File exists»: build makes it before they start."""
    ready, real = [], cp.build_lane
    monkeypatch.setattr(cp, "build_lane", lambda g, i, out: (ready.append(cp.lane_dir(g, i).parent.is_dir()), real(g, i, out))[1])
    cp.build("g", lanes)
    assert ready and all(ready)
