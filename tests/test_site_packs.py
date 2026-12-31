"""The packs of the offline copy: tools/site_packs.py writes them, tools/build_site.py seals them, mzlab/web/sw-packs.js fills an empty cache from them (docs/agenti/service-worker.md)."""
import hashlib
import io
import json
import random
import re
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_lettori_parita import ROOT, package, tools  # noqa: E402,F401  (`tools` is the fixture)

sys.path.insert(0, str(ROOT / "tools"))
import build_site  # noqa: E402
import ci_old_modules  # noqa: E402
import site_packs  # noqa: E402

NODE = ["node", str(ROOT / "tests" / "sw_packs_node.mjs")]
FILES = {"index.html": b"<html></html>", "static/a.js": b"var a;", "static/b.json": b"{}", "static/c.png": b"png", "static/lang/en.js": b"var L;", "static/lang/en/x.json": b"{}", "static/lang/contesto/x.json": b"{}",
         "static/startup-pack-0123456789abcdef.js": b"[]", site_packs.ENGINE: b"\0asm engine", "static/wasm-feat/m/m_bg.wasm": b"\0asm m" * 50, "static/esempi/x.json": b"{}"}


def site(tmp_path):
    for rel, body in FILES.items():
        (tmp_path / rel).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / rel).write_bytes(body)
    (tmp_path / "sw.js").write_text('const APPV = "__APP__";', encoding="utf-8")
    return tmp_path


def read(out, name):
    return json.loads((out / "static" / name).read_text(encoding="utf-8"))


@pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")
def test_an_empty_cache_is_filled_from_the_packs_or_file_by_file():
    r = subprocess.run(NODE, capture_output=True, text=True, check=False)
    assert r.returncode == 0, (r.stdout + r.stderr)[-2000:]


def test_the_worker_calls_the_real_decoder(tools):  # noqa: F811
    """sw.js calls the module `zstd` without its glue: a wasm-bindgen that changes how the arguments travel must fail here."""
    r = subprocess.run([*NODE, str(package(tools, "zstd") / "mzlab_lettori_wasm_bg.wasm")], capture_output=True, text=True, check=False)
    assert r.returncode == 0, (r.stdout + r.stderr)[-2000:]


def test_groups_keep_a_pack_small_and_leave_out_what_the_page_already_has():
    big = {f"static/m{i}.wasm": site_packs.MAX_RAW // 2 for i in range(5)}
    flow = [w + "x.wasm" for w in site_packs.WARM]
    out = site_packs.groups({**big, **dict.fromkeys(flow, 1), "static/b.js": 1, "static/a.css": 1, "static/c.png": 1, site_packs.ENGINE: 9, site_packs.STARTUP + "x.js": 1})
    assert [len(g) for g, _ in out] == [2, 2, 1, 2] and out[-1] == (["static/a.css", "static/b.js"], [])
    assert [p for _, p in out[:3]] == [[*flow, site_packs.ENGINE], [*flow, site_packs.ENGINE, "static/m0.wasm", "static/m1.wasm"], [*flow, site_packs.ENGINE, *[f"static/m{i}.wasm" for i in range(4)]]]


def test_a_pack_and_its_prefix_stay_within_the_memory_of_the_decoder():
    files = {f"static/m{i:02}.wasm": site_packs.MAX_RAW // 3 for i in range(20)}
    out = site_packs.groups({**files, site_packs.ENGINE: site_packs.MAX_RAW})
    assert max(sum(files.get(p, site_packs.MAX_RAW) for p in g + prefix) for g, prefix in out) <= site_packs.MAX_ALL < 1 << site_packs.WINDOW
    seen = {site_packs.ENGINE}
    for g, prefix in out:
        assert set(prefix) <= seen, "a prefix is the engine or a file of an earlier pack"
        seen |= set(g)


def test_text_travels_by_the_moment_the_page_takes_it(tmp_path):
    """Files the page has already and files it asks only on use are never in one pack: the worker leaves out a pack it has half of."""
    page = {"index.html": '<script src="static/head.js"></script>', "static/carica.js": 'var L = ["list.js","m:mod.js"];', "static/head.js": "", "static/list.js": "", "static/mod.js": 'import{a}from"./dep.js";',
            "static/dep.js": "", "static/late.js": 'import("./later.js")', "static/later.js": "", "static/draw.js": "", "static/disegno-x.js": "", "static/mzfinder/t.js": ""}
    for rel, body in page.items():
        (tmp_path / rel).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / rel).write_text(body, encoding="utf-8")
    start = site_packs.start_files(tmp_path)
    assert start == {"static/head.js", "static/list.js", "static/mod.js", "static/dep.js"}
    assert [sorted(g) for g, _ in site_packs.groups(dict.fromkeys(page, 1), start)] == [
        ["static/dep.js", "static/head.js", "static/list.js", "static/mod.js"], ["static/disegno-x.js", "static/draw.js"], ["static/mzfinder/t.js"],
        ["index.html", "static/carica.js", "static/late.js", "static/later.js"]]


def test_what_opening_a_file_takes_is_the_first_pack():
    """The offline copy fills in the order of the packs: a network lost early in a visit must not stop a file from opening."""
    opening = [f"static/{n}.js" for n in site_packs.OPENING[-3:]] + [f"static/{m}{s}" for m in site_packs.OPENING_MODULES for s in (".js", "_bg.wasm")]
    rest = ["static/a.js", "static/a.wasm", "static/wasm/z.wasm"]
    out = site_packs.groups(dict.fromkeys([*rest, *opening, site_packs.ENGINE], 1))
    assert sorted(out[0][0]) == sorted(opening) and out[0][1] == [site_packs.ENGINE]
    assert sorted(p for g, _ in out[1:] for p in g) == sorted(rest)
    lib = (ROOT / "mzlab" / "web" / "libreria-worker.js").read_text(encoding="utf-8")
    loaded = re.findall(r'"([\w-]+)\.js"', re.search(r"importScripts\((.*?)\);", lib).group(1))
    assert loaded and set(loaded) | {"libreria-worker"} <= set(site_packs.OPENING) and "wasm-lib/mzlab_lib_wasm" in site_packs.OPENING_MODULES
    assert all((ROOT / "tools" / "moduli" / f"{m.split('/')[1]}.toml").is_file() for m in site_packs.OPENING_MODULES if m.startswith("wasm-feat/"))


def test_the_page_asks_by_itself_for_the_modules_no_pack_holds():
    lazy = (ROOT / "flow" / "lazy" / "flowplan-wasm.js").read_text(encoding="utf-8")
    assert "flowplan-wasm.js" in (ROOT / "flow" / "js" / "flow-tool.js").read_text(encoding="utf-8")
    assert all(f'man.{w.split("/")[-2]}.wasm' in lazy for w in site_packs.WARM)


@pytest.mark.skipif(shutil.which("zstd") is None, reason="zstd is not installed")
def test_a_pack_with_a_prefix_is_the_rest_of_one_zstd_frame():
    prefix, raw = bytes(range(256)) * 600, bytes(range(256)) * 300 + b"new"
    z, at, blocks = site_packs.zstd(raw, prefix), 0, b""
    while at < len(prefix):
        b = prefix[at:at + (1 << 17)]
        blocks += (len(b) << 3).to_bytes(3, "little") + b
        at += len(b)
    assert subprocess.run(["zstd", "-dc"], input=z[:6] + blocks + z[6:], capture_output=True, check=True).stdout == prefix + raw
    assert len(z) < 200 < len(site_packs.zstd(raw))


@pytest.mark.skipif(shutil.which("zstd") is None, reason="zstd is not installed")
def test_a_module_has_a_difference_from_each_earlier_copy_that_makes_it_small(tmp_path):
    out, old = site(tmp_path / "site"), tmp_path / "old"
    rng = random.Random(1)
    body = rng.randbytes(60_000)
    files = {"static/wasm/x.wasm": body + b"new", "static/wasm/y.wasm": rng.randbytes(9000), "static/wasm/same.wasm": b"\0asm same"}
    for root, change in ((out, {}), (old / "11", {"static/wasm/x.wasm": body}), (old / "12", {"static/wasm/x.wasm": b"older" + body, "static/wasm/y.wasm": rng.randbytes(9000), "static/wasm/gone.wasm": b"g"}), (old / "13", {"static/wasm/x.wasm": body})):
        for rel, b in {**files, **change}.items():
            f = root / (rel if root == out else rel.removeprefix("static/"))
            f.parent.mkdir(parents=True, exist_ok=True)
            f.write_bytes(b)
    build_site.seal_sw(out, packs=True, old=old)
    delta = json.loads((out / site_packs.DIR / "delta.json").read_text(encoding="utf-8"))
    assert list(delta) == ["static/wasm/x.wasm"], "y.wasm has nothing in common with its earlier copy, same.wasm did not change"
    way = delta["static/wasm/x.wasm"]
    assert way["size"] == 60_003 and set(way["from"]) == {hashlib.sha256(b).hexdigest() for b in (body, b"older" + body)}
    for before in (body, b"older" + body):
        name, sha = way["from"][hashlib.sha256(before).hexdigest()]
        z = (out / name).read_bytes()
        assert hashlib.sha256(z).hexdigest() == sha and len(z) < 200
        stored = z[:6] + (len(before) << 3).to_bytes(3, "little") + before + z[6:]
        assert subprocess.run(["zstd", "-dc"], input=stored, capture_output=True, check=True).stdout == before + files["static/wasm/x.wasm"]
    build_site.seal_sw(out, packs=True)
    assert not (out / site_packs.DIR / "delta.json").exists(), "no earlier modules: the whole packs only"


def test_the_modules_of_an_artifact_are_taken_only_with_the_digest_of_github(tmp_path):
    raw = io.BytesIO()
    with zipfile.ZipFile(raw, "w") as z:
        for name in ("wasm/a.wasm", "../out.wasm", "readme.txt"):
            z.writestr(name, name)
    body = raw.getvalue()
    assert ci_old_modules.unpack(body, "sha256:" + "0" * 64, tmp_path / "x" / "1") == 0 and not (tmp_path / "x").exists()
    assert ci_old_modules.unpack(body, "sha256:" + hashlib.sha256(body).hexdigest(), tmp_path / "x" / "1") == 2
    assert sorted(p.relative_to(tmp_path).as_posix() for p in tmp_path.rglob("*") if p.is_file()) == ["x/1/out.wasm", "x/1/wasm/a.wasm"], "nothing outside its folder"


def test_the_publication_goes_on_without_the_earlier_modules():
    flow = (ROOT / ".github" / "workflows" / "pages.yml").read_text(encoding="utf-8")
    step = flow.split("ci_old_modules.py old-modules")[0].rsplit("- name:", 1)[1]
    assert "continue-on-error: true" in step and "--packs --old-modules old-modules" in flow
    assert f"name: {ci_old_modules.NAME}" in flow, "the artifact the next versions read"


def test_the_worker_can_name_every_type_of_a_pack():
    sw = (ROOT / "mzlab" / "web" / "sw-packs.js").read_text(encoding="utf-8")
    mime = re.search(r"const MIME = \{(.*?)\};", sw).group(1)
    assert set(re.findall(r"(\w+): \"", mime)) == {t[1:] for t in (*site_packs.TEXT, ".wasm")}


@pytest.mark.skipif(shutil.which("zstd") is None, reason="zstd is not installed")
def test_seal_writes_packs_that_hold_the_files_of_the_manifest(tmp_path):
    out = site(tmp_path)
    build_site.seal_sw(out, packs=True)
    man, index = read(out, "sw-manifest.json"), json.loads((out / site_packs.DIR / "index.json").read_text(encoding="utf-8"))
    assert man["packs"] is True and not [p for p in man["files"] if p.startswith(site_packs.DIR)]
    names = [p for pk in index for p, _ in pk["files"]]
    assert sorted(names) == ["index.html", "static/a.js", "static/b.json", "static/lang/en.js", "static/wasm-feat/m/m_bg.wasm"]
    for pk in index:
        packed = (out / pk["file"]).read_bytes()
        assert hashlib.sha256(packed).hexdigest() == pk["sha256"]
        first = b"".join((out / p).read_bytes() for p, _ in pk.get("prefix", []))
        if first:
            packed = packed[:6] + (len(first) << 3).to_bytes(3, "little") + first + packed[6:]
        raw, at = subprocess.run(["zstd", "-dc"], input=packed, capture_output=True, check=True).stdout[len(first):], 0
        for p, n in pk["files"]:
            assert hashlib.sha256(raw[at:at + n]).hexdigest() == man["files"][p]
            at += n
        assert at == len(raw)
    build_site.write_manifest(out, "x")
    assert not [p for p in read(out, "manifest.json")["files"] if p.startswith(site_packs.DIR)], "the desktop app never downloads them"


@pytest.mark.skipif(shutil.which("zstd") is None, reason="zstd is not installed")
def test_the_drawing_editor_has_its_own_packs_with_the_hashes_of_its_files(tmp_path):
    out, files = site(tmp_path), {"index.html": b"<k>", "assets/a.js": b"k()", "assets/w.wasm": b"\0asm w", "LICENSE.txt": b"text", "assets/index.modern-1.js": b"rare()"}
    for rel, body in files.items():
        (out / site_packs.DRAW / rel).parent.mkdir(parents=True, exist_ok=True)
        (out / site_packs.DRAW / rel).write_bytes(body)
    build_site.seal_sw(out, packs=True)
    draw = json.loads((out / site_packs.DIR / "draw.json").read_text(encoding="utf-8"))
    assert [[p.removeprefix(site_packs.DRAW) for p, _ in pk["files"]] for pk in draw["packs"]] == [["index.html", "assets/a.js"], ["assets/w.wasm"]], "text first"
    assert draw["sums"] == {site_packs.DRAW + p: hashlib.sha256(b).hexdigest() for p, b in files.items() if p not in ("LICENSE.txt", "assets/index.modern-1.js")}, "a rare part travels when it is used"
    raw = [subprocess.run(["zstd", "-dc"], input=(out / pk["file"]).read_bytes(), capture_output=True, check=True).stdout for pk in draw["packs"]]
    assert raw == [b"<k>k()", b"\0asm w"]
    index = json.loads((out / site_packs.DIR / "index.json").read_text(encoding="utf-8"))
    assert not [p for pk in index for p, _ in pk["files"] if p.startswith(site_packs.DRAW)], "not in the copy of the program"


def test_the_sources_of_the_texts_stay_out_of_the_offline_copy_and_a_site_without_packs_says_nothing(tmp_path, monkeypatch):
    out = site(tmp_path)
    monkeypatch.setattr(site_packs.shutil, "which", lambda _: None)
    build_site.seal_sw(out, packs=True)
    man = read(out, "sw-manifest.json")
    assert "packs" not in man and not (out / site_packs.DIR).exists()
    assert man["nofill"] == ["static/esempi/x.json", "static/lang/contesto/x.json", "static/lang/en/x.json"] and "static/lang/en.js" not in man["nofill"]


def test_only_the_published_site_has_packs():
    """The desktop app and the site zip of the release have no service worker: packs there would be weight for nothing."""
    flows = {f.name for f in (ROOT / ".github" / "workflows").glob("*.yml") if re.search(r"build_site\.py --build-json[^\n]*--packs", f.read_text(encoding="utf-8"))}
    assert flows == {"pages.yml"}


def test_first_visit_pack_holds_the_small_files_of_the_start(tmp_path):
    """The worker takes ahead for a first visit only files of this build, by hash; the rest of the small ones travel in one pack, never fetched by the fill."""
    out = site(tmp_path)
    (out / "index.html").write_text('<script src="static/a.js"></script><script src="static/carica.js"></script>', encoding="utf-8")
    (out / "static" / "carica.js").write_text('var L = ["m:late.js"];', encoding="utf-8")
    (out / "static" / "late.js").write_text("late()", encoding="utf-8")
    (out / "static" / f"{site_packs.OPENING[0]}.js").write_text("opening()", encoding="utf-8")
    (out / "static" / "startup-pack-0123456789abcdef.json").write_text("[]", encoding="utf-8")
    (out / "sw.js").write_text('const APPV = "__APP__";\nconst EARLY = {};\n', encoding="utf-8")
    build_site.seal_sw(out)
    build_site.seal_sw(out)      # sealed again once the parts are in: still one pack
    pack, = [p.relative_to(out).as_posix() for p in (out / "static").glob("startup-pack-first-*.json")]
    opening, = [p.relative_to(out).as_posix() for p in (out / "static").glob("startup-pack-open-*.json")]
    early = json.loads(re.search(r"const EARLY = (.*);", (out / "sw.js").read_text(encoding="utf-8")).group(1))
    man = read(out, "sw-manifest.json")
    assert {"index.html", "static/a.js", "static/carica.js", "static/lang/en.js", site_packs.ENGINE, "static/startup-pack-0123456789abcdef.json", pack, opening} == set(early)
    assert all(man["files"][p] == h for p, h in early.items()) and {pack, opening} <= set(man["nofill"])
    assert read(out, opening.removeprefix("static/")) == [[f"static/{site_packs.OPENING[0]}.js", "opening()"]]
    assert ["static/late.js", "late()"] in read(out, pack.removeprefix("static/")) and not {p for p, _ in read(out, pack.removeprefix("static/"))} & set(early)


def test_the_service_worker_is_one_file():
    """A script it imports is a round trip before it can start; one renamed in sw.js must stop the build, not go back to that."""
    web = ROOT / "mzlab" / "web"
    text = build_site.join_sw((web / "sw.js").read_text(encoding="utf-8"), web)
    assert "importScripts(" not in text and "CACHE_APP" in text and "SWPACKS" in text
    with pytest.raises(SystemExit):
        build_site.join_sw("const APPV = 1;", web)


def test_every_script_of_an_opening_exists():
    """A script renamed or removed leaves the pack, and a first file would wait for it alone."""
    assert not [n for n in site_packs.OPENING if not (ROOT / "mzlab" / "web" / f"{n}.js").is_file()]
