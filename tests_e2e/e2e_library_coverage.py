"""«Choose experimental MS² packages» in the Libraries window: the polarity buttons and the single packages choose what is downloaded and nothing else, the sizes shown are those
of the choice, each package says at how many collision energies its spectra were taken and what became of the repeats, before and after the install, an own library stays, computed and EI packages are not offered there, and with 16 active libraries every one is searched while a larger choice is refused in words.
Every value is invented. Needs the site (tools/build_site.py)."""
# covers: mzlab/web/libreria-pick.js, mzlab/web/libreria-match.js
import base64
import hashlib
import json
import os
import shutil
import struct
import sys
import tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
from lib import ROOT
from lib_faults import FaultyServer, hold_libraries

sys.path.insert(0, str(ROOT / "tools"))
import librerie_pacchetti as lp  # noqa: E402

errs, OUT = [], ROOT / "site" / "static" / "librerie"
PEAKS = [(60.5, 100), (100.1, 400), (150.2, 900), (200.3, 300)]


def step(name, fn):
    try:
        fn(); print("  ", (name, "ok"))
    except Exception as e:  # noqa: BLE001
        print("  ", (name, "FAIL " + str(e)[:500]))


if not (ROOT / "site" / "index.html").exists() or not (ROOT / "site/static/wasm-lib/mzlab_lib_wasm.js").exists():
    print("  ", ("site", "FAIL site/ not built: python tools/prepara_sito.py")); sys.exit(0)


def msp(name, sign, n=3):
    key = "".join(chr(65 + int(c, 16)) for c in hashlib.sha256(name.encode()).hexdigest()[:14])      # an invented compound for each name
    mode = "Positive" if sign > 0 else "Negative"
    return "\n".join(f"Name: {name}-{i}\nPrecursorMZ: {300.1 + i * 5}\nInChIKey: {key}-UHFFFAOYSA-N\nIon_mode: {mode}\nNum Peaks: 4\n" + "\n".join(f"{m + i / 100:.4f}\t{v + len(name)}" for m, v in PEAKS) + "\n" for i in range(n))


JS = """window.T = {
  wipe: async () => { try { await (await navigator.storage.getDirectory()).removeEntry("librerie", { recursive: true }); } catch (e) { /* not there */ } },
  add: async ([name, text]) => { await LIB.call("add", { file: new File([text], name, { type: "text/plain" }) }); },
  read: async rel => { let d = await (await navigator.storage.getDirectory()).getDirectoryHandle("librerie"); const p = rel.split("/"); for (const q of p.slice(0, -1)) d = await d.getDirectoryHandle(q);
    const u = new Uint8Array(await (await (await d.getFileHandle(p[p.length - 1])).getFile()).arrayBuffer()); let s = ""; for (const b of u) s += String.fromCharCode(b); return btoa(s); },
  names: async () => (await LIB.call("list")).voci.filter(v => v.stato === "pronta").map(v => v.nome).sort(),
  q: pol => ({ peaks: [[60.5, 100], [100.1, 400], [150.2, 900], [200.3, 300]], prec: 300.1, pol, tol: { v: 10, unit: "ppm" }, frag: 0.01 }),
  search: async pol => (await LIB.call("search", T.q(pol))).results.map(x => x.name).sort(),
  match: async pol => { try { const r = await LIB.call("match", { ...T.q(pol), top: 50 }); return { n: r.ids.length, text: r.text }; } catch (e) { return { key: e.key, text: e.message }; } },
}; 0"""


def describe(libs):
    libs[2].update(profile="single", energies={"one": 3, "several": 0, "unstated": 0}, replicates="kept")
    libs[5].update(optional=True, caution="wrong_names", description="More libraries, with more wrong best candidates.")
    libs[1].update(energies={"one": 1, "several": 1, "unstated": 1}, replicates="merged", repeats_left_out=4)


def content(pg):
    assert pg.inner_text("#lib-pk-mzlab-neg-2") == "1 at one energy, 1 at several energies, 1 with no energy stated, 4 repeats left out"
    assert pg.inner_text("#lib-pk-extra-pos-2") == "3 at one energy, repeats kept"
    assert pg.locator("#lib-pk-mzlab-pos-2").count() == 0      # a catalogue that does not say: nothing is made up
    box = pg.get_by_role("checkbox", name="Test extra-pos", exact=True); assert "repeats kept" in box.evaluate("n => n.getAttribute('aria-describedby').split(' ').map(i => document.getElementById(i).textContent).join(' ')")


def content_installed(pg):
    row = pg.locator("#lib-list tr", has_text="Test mzlab-neg"); row.hover(); tip = row.locator(".lib-tip"); tip.wait_for(state="visible", timeout=5000)
    assert "1 at several energies" in tip.inner_text() and pg.locator("#lib-list tr:has([title='own.msp']) .lib-tip").count() == 0


def caution(pg):
    row = pg.locator("#lib-avail-list tr", has_text="Test mzlab-gnps-pos"); badge = row.locator(".sbadge")
    assert badge.inner_text() == "More wrong names" and "Check each name" in badge.get_attribute("title") and pg.locator("#lib-avail-list .sbadge").count() == 1
    assert "mzlab-gnps" not in pg.inner_text("#lib-ff") and pg.locator("#lib-ff-go[title*='gnps']").count() == 0
    row.locator("[data-one]").click(); mine = pg.locator("#lib-list tr", has_text="Test mzlab-gnps-pos"); mine.wait_for(timeout=30000)
    assert "More wrong names" in mine.inner_text() and pg.locator("#lib-list", has_text="More wrong names").count() == 1


def main(b, srv):
    ctx = b.new_context(viewport={"width": 1280, "height": 900}, service_workers="block"); ctx.add_init_script("window.MZLAB_AUTO_CATALOGS = true"); pg = ctx.new_page()
    pg.on("pageerror", lambda e: errs.append(str(e)))

    def boot():
        pg.wait_for_load_state("networkidle")
        pg.goto(srv.url); pg.wait_for_function("window.LIB !== undefined && LIB.engine !== undefined", timeout=60000); pg.evaluate(JS)

    def fresh():
        srv.reset(); pg.evaluate("T.wipe()"); boot()

    def package(pid, sign, kind=None):
        pg.evaluate("T.add", ["x.msp", msp(pid, sign)]); raw = base64.b64decode(pg.evaluate("T.read", ".mzlab/x.msp.mzlib"))
        with tempfile.TemporaryDirectory() as d:
            f = Path(d) / "p.mzlib"; f.write_bytes(raw)
            e = lp.entry(pid, f"Test {pid}", sign, "1", f"Source of {pid}", "https://example.org", "CC0", {"CC0": 1}, {"Test": 1}, f, OUT, "Test")
        assert struct.unpack_from("<I", raw, 8)[0] == e["spectra"] == 3
        return {**e, **({"kind": kind} if kind else {})}

    def open_choice():
        pg.evaluate("LIB.open()"); pg.wait_for_selector("#libdlg[data-auto] #lib-coverage details", timeout=20000)
        if not pg.evaluate("document.querySelector('#lib-coverage details').open"):
            pg.click("#lib-coverage summary")

    def ticked():
        return pg.eval_on_selector_all("#lib-coverage input:checked", "a => a.map(x => x.dataset.package)")

    def go(n):
        pg.click("#lib-coverage .go"); pg.wait_for_function("n => document.querySelector('#lib-avail-st').innerText.includes('Downloaded and verified: ' + n)", arg=n, timeout=30000)

    boot(); fresh(); shutil.rmtree(OUT, ignore_errors=True)
    libs = [package("mzlab-pos", 1), package("mzlab-neg", -1), package("extra-pos", 1, "experimental"), package("pred-pos", 1, "predicted"), package("mzlab-ei", 1, "ei"), package("mzlab-gnps-pos", 1)]
    describe(libs)
    (OUT / "catalogo.json").write_text(json.dumps({"format": "libraries/2", "piece": lp.PIECE, "libraries": libs, "external": []}), encoding="utf-8")
    size = {x["id"]: x["size"] for x in libs}

    def offered():
        fresh(); pg.evaluate("T.add", ["own.msp", msp("own", 1)]); open_choice()
        assert ticked() == ["mzlab-pos", "mzlab-neg", "extra-pos"], ticked()
        rows = pg.inner_text("#lib-coverage"); assert "Source of extra-pos" in rows and "ESI−" in rows and "pred-pos" not in rows and "mzlab-ei" not in rows and "mzlab-gnps" not in rows, rows
        content(pg)
        for pol, want in (("ESI+", ["mzlab-pos", "extra-pos"]), ("ESI−", ["mzlab-neg"]), ("All", ["mzlab-pos", "mzlab-neg", "extra-pos"])):
            pg.click(f"#lib-coverage button:text-is('{pol}')"); assert ticked() == want, (pol, ticked())
            info = pg.inner_text("#lib-coverage [aria-live]"); assert f"{3 * len(want)} " in info, (pol, info)
            assert pg.get_attribute(f"#lib-coverage button:text-is('{pol}')", "aria-pressed") == "true"
        assert not srv.pieces(), srv.hits
    step("the choice lists the measured packages with source, polarity and spectra; a polarity button ticks only its own; nothing downloads", offered)

    def one_polarity():
        pg.click("#lib-coverage button:text-is('ESI−')"); go(1)
        assert pg.evaluate("T.names()") == ["mzlab-neg.mzlib", "own.msp"], pg.evaluate("T.names()")
        assert {k.split("/")[0] for k in srv.hits if k.endswith(".bin")} == {"mzlab-neg"}, srv.hits
        assert pg.evaluate("T.search", -1) == ["mzlab-neg-0"] and pg.evaluate("T.search", 1) == ["own-0"]
        pg.wait_for_function("!document.querySelector(\"#lib-coverage [data-package='mzlab-neg']\")", timeout=10000)      # an installed package is in the list above
        content_installed(pg)
    step("ESI− alone installs only that package; the own library stays and both are searched by polarity", one_polarity)

    def single():
        assert ticked() == []      # what was not chosen stays not chosen
        pg.check("#lib-coverage [data-package='extra-pos']"); assert ticked() == ["extra-pos"], ticked()
        go(1); srv.offline = True; boot()
        assert pg.evaluate("T.names()") == ["extra-pos.mzlib", "mzlab-neg.mzlib", "own.msp"]
        assert pg.evaluate("T.search", 1) == ["extra-pos-0", "own-0"]
        srv.offline = False; pg.evaluate("T.add", ["copy.msp", msp("extra-pos", 1)])      # the same spectra from two sources: one compound, each spectrum with its library
        r = json.loads(pg.evaluate("T.match", 1)["text"]); same = [c for c in r["compounds"] if c["name"] == "extra-pos-0"]
        where = [x["library"] for c in same for x in c["spectra"]]; assert len(same) == 1 and where == [2, 3], where
    step("a single package by hand; after a reload without the server's packages everything is still searched; a spectrum in two libraries is one compound that shows both", single)

    step("an optional package with a caution is only in the list, never in a choice made for the user; its badge is there before the download and after the install", lambda: (open_choice(), caution(pg)))
    def limit():
        fresh()
        for i in range(15):
            pg.evaluate("T.add", [f"own{i:02}.msp", msp(f"own{i:02}", 1)])
        open_choice(); pg.wait_for_function("document.querySelector('#lib-coverage .go').disabled", timeout=10000)
        assert "16 active libraries" in pg.inner_text("#lib-coverage [aria-live]")
        pg.uncheck("#lib-coverage [data-package='mzlab-neg']"); pg.uncheck("#lib-coverage [data-package='extra-pos']"); assert pg.is_enabled("#lib-coverage .go"); go(1)
        want = sorted([f"own{i:02}-0" for i in range(15)] + ["mzlab-pos-0"])
        assert pg.evaluate("T.search", 1) == want
        r = pg.evaluate("T.match", 1); assert r["n"] == 16 and all(n in r["text"] for n in want), r["text"][:300]
        pg.evaluate("T.add", ["own15.msp", msp("own15", 1)])
        assert len(pg.evaluate("T.search", 1)) == 17
        r = pg.evaluate("T.match", 1); assert "17" in r["text"] and "16" in r["text"], r
    step("15 libraries and a choice of 3: refused in words; one more makes 16 and all are searched; with 17 the shared search says the limit", limit)
    step("no page errors", lambda: [(_ for _ in ()).throw(AssertionError(str(errs[:3]))) for _ in [0] if errs])


alone = hold_libraries()
site = FaultyServer(ROOT / "site")
try:
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
        main(browser, site)
        browser.close()
finally:
    site.close(); shutil.rmtree(OUT, ignore_errors=True)
