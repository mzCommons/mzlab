"""Start-up packs of the built site (tools/startup_packs.py): which scripts travel in them, what the loader will run for each, and what
the build writes (pack files named after their content, their ids and the CSP hash of every script in index.html). The page side is
tests_e2e/e2e_startup_packs.py."""
import base64
import hashlib
import json
import re
import shutil
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
WEB = ROOT / "mzlab" / "web"
sys.path.insert(0, str(ROOT / "tools"))
import startup_packs as sp  # noqa: E402

CSP = ('<meta http-equiv="Content-Security-Policy" content="default-src \'self\'; script-src \'self\' \'sha256-AAAA=\' \'wasm-unsafe-eval\' blob:; '
       'worker-src \'self\' blob:">')
LOADER = ('(function () {\n  var L = ["m:mod.js","one.js","avvio-progressivo.js","two.js","lazy.js","three.js","own.js","after.js"];\n'
          '  s.text = \'' + sp.PROBE + '\';\n  document.querySelector(\'meta[name="' + sp.META + '"]\');\n'
          '  document.querySelector(\'meta[name="' + sp.FILES + '"]\');\n  fetch("static/' + sp.PREFIX + '" + h + ".json");\n})();\n')


def site(tmp_path, loader=LOADER, html=None):
    out = tmp_path / "site"
    static = out / "static"
    static.mkdir(parents=True)
    (static / "carica.js").write_text(loader, encoding="utf-8")
    texts = {"mod.js": "export const m = 1;\n", "one.js": '"use strict";\nvar one = "é \\" </script>";', "avvio-progressivo.js": "window.AVVIO = {};\n",
             "two.js": "var two = `a\nb`; // tail", "lazy.js": 'var lazy = () => import ("./mod.js");\n', "three.js": "var three = 3;\n",
             "own.js": "var base = document.currentScript.src;\n", "after.js": "var after = 1; // reimport(x) is not an import\n"}
    for name, text in texts.items():
        (static / name).write_text(text, encoding="utf-8")
    (out / "index.html").write_text(html if html is not None else f"<!doctype html><html><head>{CSP}<title>t</title></head><body></body></html>", encoding="utf-8")
    return out, texts


def test_members_of_the_test_site(tmp_path):
    out, _ = site(tmp_path)
    # no module, not the script the page ran before the loader, not the two that depend on their own address
    assert sp.members(out / "static") == ["one.js", "two.js", "three.js", "after.js"]
    assert sp.classic(out / "static") == ["one.js", "two.js", "lazy.js", "three.js", "own.js", "after.js"]


def test_members_of_the_real_list():
    names = sp.loader_list((WEB / "carica.js").read_text(encoding="utf-8"))
    got = sp.members(WEB)
    classic = [n for n in names if not n.startswith("m:")]
    assert got and got == [n for n in classic if n in got], "order of the list kept"
    assert not set(got) & set(sp.HEAD)
    kept = [n for n in classic if n not in got and n not in sp.HEAD]
    for n in kept:
        assert re.search(r"document\.currentScript|\bimport\s*\(", (WEB / n).read_text(encoding="utf-8")), n
    assert "tpmine-loader.js" in kept and "composizione-voci.js" in kept, "one that reads its <script>, one with a dynamic import"
    assert len(got) > 100 and len(kept) < 15, "most of the list travels in the packs"


def test_head_is_what_the_loader_marks_done():
    """HEAD names the scripts carica.js takes as already run (its `done[...] = Promise.resolve(...)` lines): a new one there must be added here."""
    src = (WEB / "carica.js").read_text(encoding="utf-8")
    marked = set(re.findall(r'done\["([\w.-]+)"\] = Promise\.resolve', src))
    for group in re.findall(r"\[([^\]]*)\]\.forEach\(function \(f\) \{ done\[f\] = Promise\.resolve", src):
        marked |= set(re.findall(r'"([\w.-]+)"', group))
    assert marked == set(sp.HEAD)


def test_loader_and_tool_agree():
    src = (WEB / "carica.js").read_text(encoding="utf-8")
    assert sp.PROBE in src and f'meta[name="{sp.META}"]' in src and f'meta[name="{sp.FILES}"]' in src and f'"static/{sp.PREFIX}"' in src


@pytest.mark.parametrize("sizes, n, want", [
    ([10, 10, 10, 10, 10, 10], 3, [2, 2, 2]),
    ([10] * 7, 6, [1, 1, 2, 1, 1, 1]),
    ([100, 1, 1, 1], 2, [1, 3]),
    ([5], 6, [1]),
    ([], 6, []),
])
def test_split_keeps_order_and_balance(sizes, n, want):
    rows = [[f"s{i}.js", "x" * k] for i, k in enumerate(sizes)]
    packs = sp.split(rows, n)
    assert [len(p) for p in packs] == want
    assert [r for p in packs for r in p] == rows


def test_pack_site_writes_packs_ids_and_hashes(tmp_path):
    out, texts = site(tmp_path)
    scripts, packs, grown = sp.pack_site(out)
    html = (out / "index.html").read_text(encoding="utf-8")
    ids = re.search(rf'<meta name="{sp.META}" content="([^"]*)">', html).group(1).split()
    assert (scripts, packs) == (4, len(ids)) and grown > 0
    assert re.search(rf'<meta name="{sp.FILES}" content="([^"]*)">', html).group(1) == "lazy.js own.js", "the files the loader fetches ahead"
    rows = []
    for i in ids:
        data = (out / "static" / f"{sp.PREFIX}{i}.json").read_bytes()
        assert hashlib.sha256(data).hexdigest()[:16] == i, "a pack is named after its content"
        rows += json.loads(data)
    assert sorted(p.name for p in (out / "static").glob(sp.PREFIX + "*")) == sorted(f"{sp.PREFIX}{i}.json" for i in ids)
    assert [n for n, _ in rows] == ["one.js", "two.js", "three.js", "after.js"]
    csp = re.search(r'Content-Security-Policy" content="([^"]*)"', html).group(1)
    script_src = next(d for d in csp.split(";") if d.strip().startswith("script-src"))
    for name, text in rows:
        assert text == texts[name] + f"\n//# sourceURL=static/{name}\n", "the served script as it is, then its address"
        digest = base64.b64encode(hashlib.sha256(text.encode("utf-8")).digest()).decode()
        assert f"'sha256-{digest}'" in script_src
    assert sp.csp_hash(sp.PROBE) in script_src
    # what the page allowed before is still there, in the same order, and nothing else changed in the policy
    assert script_src.strip().startswith("script-src 'self' 'sha256-AAAA=' ") and script_src.endswith(" 'wasm-unsafe-eval' blob:")
    assert csp.endswith("worker-src 'self' blob:") and script_src.count("'sha256-") == 1 + 1 + 4
    for kept in ("own.js", "lazy.js", "mod.js", "one.js"):
        assert (out / "static" / kept).read_text(encoding="utf-8") == texts[kept], "the files stay as they were"


def test_pack_site_is_deterministic_and_follows_the_content(tmp_path):
    a, _ = site(tmp_path / "a")
    b, _ = site(tmp_path / "b")
    sp.pack_site(a), sp.pack_site(b)
    assert (a / "index.html").read_text(encoding="utf-8") == (b / "index.html").read_text(encoding="utf-8")
    c, _ = site(tmp_path / "c")
    (c / "static" / "three.js").write_text("var three = 4;\n", encoding="utf-8")
    sp.pack_site(c)
    ids = lambda o: re.search(rf'name="{sp.META}" content="([^"]*)"', (o / "index.html").read_text(encoding="utf-8")).group(1)   # noqa: E731
    assert ids(c) != ids(a), "a changed script is a pack with another name"


def test_pack_site_refuses(tmp_path):
    out, _ = site(tmp_path / "twice")
    sp.pack_site(out)
    with pytest.raises(sp.PackError, match="already"):
        sp.pack_site(out)
    out, _ = site(tmp_path / "nocsp", html="<!doctype html><html><head><title>t</title></head></html>")
    with pytest.raises(sp.PackError, match="Content-Security-Policy"):
        sp.pack_site(out)
    out, _ = site(tmp_path / "loader", loader=LOADER.replace(sp.PROBE, "nothing"))
    with pytest.raises(sp.PackError, match="carica.js"):
        sp.pack_site(out)
    with pytest.raises(sp.PackError, match="list L"):
        sp.loader_list("var M = [];")


def test_nothing_to_pack_leaves_the_site_alone(tmp_path):
    out, _ = site(tmp_path, loader=LOADER.replace('"one.js","avvio-progressivo.js","two.js","lazy.js","three.js","own.js","after.js"', '"avvio-progressivo.js","lazy.js","own.js"'))
    before = (out / "index.html").read_text(encoding="utf-8")
    assert sp.pack_site(out) == (0, 0, 0)
    assert (out / "index.html").read_text(encoding="utf-8") == before and not list((out / "static").glob(sp.PREFIX + "*"))


def test_real_page_takes_the_packs(tmp_path):
    """The real index.html and the real list, shrunk as the build serves them: one CSP <meta> gets the hashes, every packed script once."""
    import js_min
    out = tmp_path / "site"
    static = out / "static"
    static.mkdir(parents=True)
    names = sp.loader_list((WEB / "carica.js").read_text(encoding="utf-8"))
    for n in ["carica.js"] + [n[2:] if n.startswith("m:") else n for n in names]:
        (static / n).parent.mkdir(parents=True, exist_ok=True)
        (static / n).write_text(js_min.minify((WEB / n).read_text(encoding="utf-8")), encoding="utf-8")
    shutil.copy2(WEB / "index.html", out / "index.html")
    scripts, packs, grown = sp.pack_site(out)
    assert scripts == len(sp.members(static)) and 1 <= packs <= sp.PACKS and grown < 12_000
    html = (out / "index.html").read_text(encoding="utf-8")
    assert html.count("Content-Security-Policy") == 1 and html.count(f'name="{sp.META}"') == 1
    sizes = [p.stat().st_size for p in static.glob(sp.PREFIX + "*")]
    assert max(sizes) < 2 * min(sizes), "packs of about the same size"
