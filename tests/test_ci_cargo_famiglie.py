"""Feature families chosen by the cargo shim of the CI pytest jobs (tools/ci_cargo/cargo) and the hard links back to target/."""
import importlib.machinery
import importlib.util
import os
from pathlib import Path

SHIM = Path(__file__).resolve().parent.parent / "tools" / "ci_cargo" / "cargo"


def load():
    loader = importlib.machinery.SourceFileLoader("ci_cargo_shim", str(SHIM))
    spec = importlib.util.spec_from_loader("ci_cargo_shim", loader)
    mod = importlib.util.module_from_spec(spec)
    loader.exec_module(mod)
    return mod


def test_families():
    f = load().famiglia
    assert f(["build", "--release", "-p", "mzlab-cli", "--example", "flow"]) == "cli"
    assert f(["run", "--release", "-q", "-p", "mzlab-cli", "--", "msn", "graph"]) == "cli"
    assert f(["build", "--release", "-p", "mzlab-feat-wasm", "--example", "native"]) == "feat"
    assert f(["build", "--release", "-p", "mzlab-feat-wasm", "--features", "untargeted"]) == "feat-untargeted"
    assert f(["build", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm"]) == "wasm"
    assert f(["build", "--release", "-p", "mzlab-core", "--example", "mzidx"]) is None
    assert f(["metadata"]) is None
    assert f(["build", "--target-dir", "x", "-p", "mzlab-cli"]) is None


def test_rispecchia(tmp_path):
    fam, radice = tmp_path / "fam", tmp_path / "target"
    (fam / "release" / "examples").mkdir(parents=True)
    (fam / "release" / "examples" / "native").write_bytes(b"bin")
    (fam / "release" / "examples" / "native.d").write_text("dep")
    (fam / "release" / "mzlab-cli").write_bytes(b"cli")
    load().rispecchia(str(radice), str(fam))
    assert (radice / "release" / "examples" / "native").read_bytes() == b"bin"
    assert (radice / "release" / "mzlab-cli").read_bytes() == b"cli"
    assert not (radice / "release" / "examples" / "native.d").exists()
    assert os.path.samefile(fam / "release" / "mzlab-cli", radice / "release" / "mzlab-cli")


def test_a_prebuilt_program_is_run_or_copied_without_cargo(tmp_path, monkeypatch):
    import json
    pre, repo = tmp_path / "pre", tmp_path / "repo"
    pre.mkdir()
    (pre / "cli").write_bytes(b"cli")
    (pre / "manifest-native.json").write_text(json.dumps({"host|mzlab-cli|||": "cli"}))
    f = load().prebuilt
    monkeypatch.delenv("CARGO_TARGET_DIR", raising=False)
    monkeypatch.delenv("MZLAB_PREBUILT", raising=False)
    run = ["run", "--release", "-q", "-p", "mzlab-cli", "--", "info"]
    assert f(run, str(repo)) is None
    monkeypatch.setenv("MZLAB_PREBUILT", str(pre))
    assert Path(f(run, str(repo))).read_bytes() == b"cli" and not repo.exists()
    assert Path(f(["build", "--release", "-p", "mzlab-cli"], str(repo))) == repo / "target/release/mzlab-cli"
    assert (repo / "target/release/mzlab-cli").read_bytes() == b"cli" and os.access(repo / "target/release/mzlab-cli", os.X_OK)
    for other in (["build", "-p", "mzlab-cli"], ["run", "-p", "mzlab-core", "--example", "x"], ["build", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-wasm"], ["test", "-p", "mzlab-cli"], []):
        assert f(other, str(repo)) is None, other
    monkeypatch.setenv("CARGO_TARGET_DIR", str(tmp_path / "t"))
    assert f(run, str(repo)) is None
