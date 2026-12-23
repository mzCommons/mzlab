"""tests_e2e/lib_copie.py: a test never replaces a file of the built site, whose hash is in the manifest of the service worker (e2e_motore_recupero stayed without its offline copy)."""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "tests_e2e"))
from lib_copie import copy_site_file, list_scripts


def test_a_file_of_the_built_site_stays_and_a_new_one_is_copied(tmp_path):
    static = tmp_path / "site" / "static"
    static.mkdir(parents=True)
    (static / "a.js").write_text("let a=1")
    (static / "own.js").write_text("old")
    (static / "sw-manifest.json").write_text(json.dumps({"files": {"static/a.js": "h", "static/gone.js": "h"}}))
    src = tmp_path / "src.js"
    src.write_text("let a = 1;  // the source, not shrunk\n")
    for name in ("a.js", "own.js", "new.js", "gone.js"):
        copy_site_file(src, static / name)
    assert (static / "a.js").read_text() == "let a=1"
    for name in ("own.js", "new.js", "gone.js"):
        assert (static / name).read_bytes() == src.read_bytes()


def test_without_a_built_site_the_copy_is_made(tmp_path):
    src, dst = tmp_path / "s.js", tmp_path / "d.js"
    src.write_text("1")
    dst.write_text("2")
    copy_site_file(src, dst)
    assert dst.read_text() == "1"


def test_the_script_list_of_a_built_site_stays(tmp_path):
    mf = tmp_path / "static" / "mzfinder"
    mf.mkdir(parents=True)
    ix = mf / "indice.json"
    ix.write_text('{"early": ["e.js"], "js": ["a.js"]}')
    man = tmp_path / "static" / "sw-manifest.json"
    man.write_text(json.dumps({"files": {"static/mzfinder/indice.json": "h"}}))
    list_scripts(tmp_path, ["b.js", "a.js"])
    assert json.loads(ix.read_text())["js"] == ["a.js"]
    man.unlink()
    list_scripts(tmp_path, ["b.js", "a.js"])
    assert json.loads(ix.read_text()) == {"early": ["e.js"], "js": ["a.js", "b.js"]}
