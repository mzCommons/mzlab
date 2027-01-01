"""prepara_sito.up_to_date() must see a newer script in every folder build_site.py copies into the site (mzlab/web, TP_Mine, flow), or the e2e run on a stale site."""
import os, sys, time
from pathlib import Path

import pytest
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import prepara_sito as ps  # noqa: E402


def _tree(root: Path) -> Path:
    st = root / "site" / "static"
    for rel in ("wasm/mzlab_wasm_bg.wasm", "wasm-lib/mzlab_lib_wasm.js", "wasm-lettori/manifest.json", "wasm-feat/flowcal/mzlab_flowcal_wasm_bg.wasm"):
        (st / rel).parent.mkdir(parents=True, exist_ok=True); (st / rel).write_text("x")
    (root / "site" / "index.html").write_text("x")
    for d in ("mzlab/web", "TP_Mine/js", "flow/js", "crates"): (root / d).mkdir(parents=True)
    (root / "Cargo.lock").write_text("x")
    wasm = st / "wasm" / "mzlab_wasm_bg.wasm"
    wasm.touch()
    return wasm


def test_a_newer_script_in_any_copied_folder_makes_the_site_stale(tmp_path, monkeypatch):
    monkeypatch.setattr(ps, "ROOT", tmp_path)
    wasm = _tree(tmp_path); old = time.time() - 100
    for f in tmp_path.rglob("*"):
        if f.is_file(): os.utime(f, (old, old))
    assert ps.up_to_date()
    for rel in ("mzlab/web/a.js", "TP_Mine/js/b.js", "flow/js/c.js"):
        f = tmp_path / rel; f.write_text("y")      # newer than the .wasm
        assert not ps.up_to_date(), rel
        os.utime(f, (old, old)); assert ps.up_to_date(), rel
    assert wasm.exists()


def test_calibration_route_required_on_the_browser_site(tmp_path, monkeypatch):
    monkeypatch.setattr(ps, "ROOT", tmp_path)
    _tree(tmp_path)
    assert ps.up_to_date()
    assert "flowcal" in ps.ROUTES
    (tmp_path / "site/static/wasm-feat/flowcal/mzlab_flowcal_wasm_bg.wasm").unlink()
    assert not ps.up_to_date()


def test_the_readers_start_before_the_engine_and_are_awaited_even_when_it_fails(monkeypatch):
    """The two builds run side by side (their target directories differ); a failed engine build must leave no reader build running, a failed reader build must fail."""
    seen = []
    monkeypatch.setattr(ps.ci_toolchain, "ensure", lambda: "")
    monkeypatch.setattr(ps, "up_to_date", lambda: False)
    monkeypatch.setattr(ps.shutil, "which", lambda name: name)
    monkeypatch.setattr(ps, "run", lambda cmd, env=None: seen.append(cmd[-1]))
    monkeypatch.setattr(ps, "start_readers", lambda: seen.append("start") or "readers")
    monkeypatch.setattr(ps, "wait_readers", lambda started: seen.append("wait") or 0)
    monkeypatch.setattr(ps, "build_engine_and_libraries", lambda: seen.append("engine"))
    assert ps.main() == 0
    assert seen[-4:] == ["start", "engine", "wait", "--build-json"]

    def broken():
        raise ps.subprocess.CalledProcessError(101, "engine")
    seen.clear()
    monkeypatch.setattr(ps, "build_engine_and_libraries", broken)
    with pytest.raises(ps.subprocess.CalledProcessError):
        ps.main()
    assert seen[-2:] == ["start", "wait"]
    monkeypatch.setattr(ps, "build_engine_and_libraries", lambda: None)
    monkeypatch.setattr(ps, "wait_readers", lambda started: 1)
    with pytest.raises(ps.subprocess.CalledProcessError):
        ps.main()
