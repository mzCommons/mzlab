"""The e2e of mzFinder in the browser take the .wasm `hr` of the built site instead of compiling a second one (CI-E2E-PR-GAP)."""
import sys
import types
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests_e2e"))


def test_the_built_module_is_copied_and_nothing_compiles(tmp_path, monkeypatch):
    # tests_e2e/lib.py imports Playwright, which the pytest jobs do not install: this test needs only the two names feat_site takes from it
    monkeypatch.setitem(sys.modules, "lib", types.SimpleNamespace(ROOT=ROOT, free_port=None))
    monkeypatch.delitem(sys.modules, "feat_site", raising=False)
    import feat_site
    monkeypatch.delitem(sys.modules, "feat_site")   # the next importer gets one bound to the real lib

    ready = tmp_path / "repo" / "site" / "static" / "wasm-feat" / "hr"
    ready.mkdir(parents=True)
    (ready / "mzlab_feat_wasm_bg.wasm").write_bytes(b"\0asm")
    files = tmp_path / "repo" / "TP_Mine" / "files"
    files.mkdir(parents=True)
    for n in ("feat-worker.js", "feat-known.js", "feat-align.js", "feat-write.js", "feat-run.js"):
        (files / n).write_text("", encoding="utf-8")
    monkeypatch.setattr(feat_site, "ROOT", tmp_path / "repo")
    monkeypatch.setattr(feat_site, "_compile", lambda *a: pytest.fail("compiled a second .wasm"))
    monkeypatch.setenv("MZLAB_WASM_OPT_STRICT", "1")
    out = tmp_path / "run"
    out.mkdir()
    size = feat_site.build_wasm(out)
    assert size["bytes"] == 4 and size["limit"] > 4
    assert (out / "hr" / "mzlab_feat_wasm_bg.wasm").exists() and (out / "feat-worker.js").exists()
