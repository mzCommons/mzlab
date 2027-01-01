"""Download of the public library packages on the built site (WebAssembly engine): the catalog and the pieces are synthetic (a real .mzlib cut into small pieces by
tools/librerie_pacchetti.py) and served from site/static/librerie/. Nothing is requested before the click; a corrupt piece is fetched again; an interrupted
download resumes from the first missing piece; the old package stays until the new one is verified; a cancel keeps the verified pieces; «update available» is known
at the next visit without asking the network.
Needs the site: python tools/build_site.py and the engine in site/static/wasm-lib (built here when cargo and wasm-bindgen exist; the CI builds it in pages.yml)."""
# covers: mzlab/web/libreria
import base64, json, os, shutil, subprocess, sys, tempfile, time
from pathlib import Path
from playwright.sync_api import sync_playwright
from lib import ROOT, Steps
from lib import frames
from lib_copie import copy_site_file
from lib_faults import FaultyServer, hold_libraries

sys.path.insert(0, str(ROOT / "tools"))
import librerie_pacchetti as lp

errs = []
step = Steps(show=True)

wasm = ROOT / "site" / "static" / "wasm-lib" / "mzlab_lib_wasm.js"
if not (ROOT / "site" / "index.html").exists():
    print("  ", ("site", "FAIL site/ not built: python tools/build_site.py")); sys.exit(0)
if not wasm.exists():
    if shutil.which("cargo") and shutil.which("wasm-bindgen"):
        subprocess.run(["cargo", "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-lib-wasm"], cwd=ROOT, check=True)
        subprocess.run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", str(wasm.parent), "target/wasm32-unknown-unknown/release/mzlab_lib_wasm.wasm"], cwd=ROOT, check=True)
    else:
        print("  ", ("wasm", "FAIL site/static/wasm-lib missing and no cargo + wasm-bindgen to build it")); sys.exit(0)
for f in ("libreria-worker.js", "libreria.js", "libreria-cartella.js", "libreria-rete.js", "libreria-scarica.js", "libreria-pulizia.js", "libreria-package.js", "libreria-tip.js"):
    copy_site_file(ROOT / "mzlab" / "web" / f, ROOT / "site" / "static" / f)
# the area files only: lang/en.js of the site is the bundled first part (tools/build_site.py bundle_lang), and the loader of the source would replace it for every test that runs after this one in the shard
for f in (ROOT / "mzlab" / "web" / "lang").rglob("*/*.js"):
    (ROOT / "site" / "static" / "lang" / f.relative_to(ROOT / "mzlab" / "web" / "lang")).parent.mkdir(parents=True, exist_ok=True)
    copy_site_file(f, ROOT / "site" / "static" / "lang" / f.relative_to(ROOT / "mzlab" / "web" / "lang"))

def rec(name, prec, peaks):
    return f"Name: {name}\nPrecursorMZ: {prec}\nIon_mode: Positive\nPrecursor_type: [M+H]+\nNum Peaks: {len(peaks)}\n" + "\n".join(f"{m:.4f}\t{i:.1f}" for m, i in peaks) + "\n"
PEAKS = [(60.5, 100), (100.1, 400), (150.2, 900), (200.3, 300), (250.4, 200), (280.7, 150)]
MSP1 = "\n".join(rec(f"Voce{i}", 300.1 + i * 7, [(m + i, v) for m, v in PEAKS]) for i in range(40))
MSP2 = MSP1 + "\n" + rec("SoloNellaV2", 300.1, PEAKS)
QPEAKS = [list(p) for p in PEAKS]
OUT = ROOT / "site" / "static" / "librerie"
lp.PIECE = 2048

alone = hold_libraries()
srv = FaultyServer(ROOT / "site"); URL, hits, plan = srv.url, srv.hits, srv.plan
JS = """
window.T = {
  wipe: async () => { const root = await navigator.storage.getDirectory(); try { await root.removeEntry("librerie", { recursive: true }); } catch (e) {} },
  names: async () => { const out = []; const walk = async (d, pre) => { for await (const [n, h] of d.entries()) { out.push(pre + n); if (h.kind === "directory") await walk(h, pre + n + "/"); } }; try { await walk(await (await navigator.storage.getDirectory()).getDirectoryHandle("librerie"), ""); } catch (e) {} return out.sort(); },
  stamp: async ([on, checked]) => { const d = await (await navigator.storage.getDirectory()).getDirectoryHandle("librerie", { create: true }); const m = await d.getDirectoryHandle(".mzlab", { create: true }); const w = await (await m.getFileHandle("autoupdate.json", { create: true })).createWritable(); await w.write(JSON.stringify(on === false ? { v: 1, on, checked } : { v: 2, checked })); await w.close(); },
  autoState: async () => { try { return JSON.parse(await (await (await (await (await navigator.storage.getDirectory()).getDirectoryHandle("librerie")).getDirectoryHandle(".mzlab")).getFileHandle("autoupdate.json")).getFile().then(f => f.text())); } catch (e) { return null; } },
  states: async () => (await LIB.call("list")).voci.map(v => [v.nome, v.tipo, v.stato, v.versione || null]),
  search: async ([q, prec]) => { const r = await LIB.call("search", { peaks: q, prec: prec || 300.1, pol: 1, tol: { v: 10, unit: "ppm" }, frag: 0.01 }); return r.results.map(x => x.name); },
  b64: async (path) => { const parts = path.split("/"); let d = await (await navigator.storage.getDirectory()).getDirectoryHandle("librerie"); for (const p of parts.slice(0, -1)) d = await d.getDirectoryHandle(p); const b = new Uint8Array(await (await (await d.getFileHandle(parts[parts.length - 1])).getFile()).arrayBuffer()); let s = ""; for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192)); return btoa(s); },
};"""
RESTORE = """async ([a, b, c]) => { const w = async (p, s) => { const parts = p.split("/"); let d = await (await navigator.storage.getDirectory()).getDirectoryHandle("librerie", { create: true }); for (const q of parts.slice(0, -1)) d = await d.getDirectoryHandle(q, { create: true });
    const f = await (await d.getFileHandle(parts[parts.length - 1], { create: true })).createWritable(); await f.write(Uint8Array.from(atob(s), ch => ch.charCodeAt(0))); await f.close(); };
  await w("prova-pos.mzlib", a); await w(".mzlab/prova-pos.mzlib.pkg.json", b); await w(".mzlab/catalogo.json", c); }"""
RAW = []
def as_ei(tech):
    """The catalogue on the site says the technique of the package among its sources (`None`: no sources)."""
    f = OUT / "catalogo.json"; c = json.loads(f.read_text(encoding="utf-8")); c.pop("sources", None)
    if tech: c["sources"] = [{"id": "prova-pos", "tech": tech, "mode": "site", "name": "Prova", "group": "base", "url": "https://example.org"}]
    f.write_text(json.dumps(c), encoding="utf-8")


def publish(msp, version, wrong_total=False):
    """A package whose .mzlib is built by the engine of the page from `msp`: cut into pieces of 2 KiB and described in catalogo.json."""
    pg.evaluate("T.wipe()"); boot(); pg.evaluate("""async (t) => { await LIB.call("add", { file: new File([t], "x.msp", { type: "text/plain" }) }); }""", msp)
    raw = base64.b64decode(pg.evaluate("T.b64", ".mzlab/x.msp.mzlib")); RAW.append(raw)
    with tempfile.TemporaryDirectory() as d:
        f = Path(d) / "p.mzlib"; f.write_bytes(raw)
        if OUT.exists(): shutil.rmtree(OUT)
        e = lp.entry("prova-pos", "Prova ESI+ MS2", 1, version, "Test", "https://example.org", "CC0; prova", {"CC0": 1}, {"Prova": 1}, f, OUT, "Attribuzione di prova " + version)
    if wrong_total: e["sha256"] = "0" * 64
    e["description"] = "Test package with its own one-line description."
    (OUT / "catalogo.json").write_text(json.dumps({"format": "libraries/2", "piece": lp.PIECE, "libraries": [e], "external": []}), encoding="utf-8")
    pg.evaluate("T.wipe()"); boot()
    return e

try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None); ctx = b.new_context(viewport={"width": 1400, "height": 1000}, locale="en-US"); ctx.add_init_script("window.MZLAB_AUTO_CATALOGS = true"); pg = ctx.new_page()
        pg.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
        reqs = []
        pg.on("request", lambda r: reqs.append(r.url) if "/static/librerie/" in r.url else None)
        def boot(stamp=True):
            pg.wait_for_load_state("networkidle")      # WebKit reports the scripts a page was still loading when it is left as page errors
            pg.goto(URL); pg.wait_for_function("window.LIB !== undefined && LIB.engine !== undefined", timeout=60000); pg.evaluate(JS)
            if stamp: pg.evaluate("T.stamp", [True, int(time.time() * 1000)])      # «checked just now»: the weekly update stays out of the steps that drive the downloads by hand
        boot()
        e1 = publish(MSP1, "1"); assert len(e1["pieces"]) >= 3, len(e1["pieces"])
        boot()
        def no_network():
            pg.evaluate("LIB.open()"); pg.wait_for_selector("#libdlg [data-one='prova-pos']", timeout=20000); pg.wait_for_selector("#libdlg #lib-list p.muted", timeout=20000)
            assert not any(u.endswith(".bin") for u in reqs), reqs
            assert "None yet" in pg.inner_text("#libdlg #lib-list")
        step("opening the window loads the list of the site and no package", no_network)
        def reg_visible():
            pg.click("#lib-tab-reg")
            pg.wait_for_selector("#libdlg #lib-reg-check", state="visible", timeout=10000)
            pg.click("#lib-tab-spectra")
        step("the regulatory controls are visible in the real dialog (its CSS hides only the legend)", reg_visible)
        def show():
            t = pg.text_content("#lib-avail-list"); tip = pg.get_attribute("#lib-avail-list td.num", "title"); assert "Prova ESI+ MS2" in t, t
            assert "CC0" in tip and "Attribuzione di prova 1" in tip, tip
            assert any(u.endswith("catalogo.json") for u in reqs) and not any(u.endswith(".bin") for u in reqs), reqs
            # the list has only the names: the description of a package or a web link is in its tooltip, and spectra and disk space are not under the name
            seen = pg.inner_text("#lib-avail-list")
            assert "one-line description" not in seen and "Records curated" not in seen and "spectra" not in seen and "on disk" not in seen and "·" not in seen, seen
            row = pg.locator("#lib-avail-list tr", has_text="Prova ESI+ MS2"); t1 = row.locator(".lib-tip")
            row.locator("td").first.hover(); t1.wait_for(state="visible", timeout=5000)
            assert "Test package with its own one-line description." in t1.inner_text(), t1.inner_text()
            t1.hover(); frames(pg, 30); assert t1.is_visible(), "WCAG 1.4.13: stays while the pointer is over it"
            pg.hover("#lib-about"); t1.wait_for(state="hidden", timeout=5000)
            # keyboard: the focus of the link shows its tooltip, Esc closes only the tooltip
            row.locator("[data-one]").focus(); pg.keyboard.press("Tab")
            t2 = pg.locator("#lib-tip-massbank"); t2.wait_for(state="visible", timeout=5000)
            assert "Records curated one by one" in t2.inner_text() and "MassBank_NIST.msp" in t2.inner_text(), t2.inner_text()
            assert pg.evaluate("document.activeElement.getAttribute('aria-describedby')") == "lib-tip-massbank"
            pg.keyboard.press("Escape"); t2.wait_for(state="hidden", timeout=5000); assert pg.evaluate("document.getElementById('libdlg').open")
            for w, h in ((1440, 900), (820, 1180)):
                pg.set_viewport_size({"width": w, "height": h}); assert pg.evaluate("(() => { const d = document.querySelector('#libdlg'); return d.scrollWidth <= d.clientWidth + 1; })()"), (w, h)
            pg.set_viewport_size({"width": 1400, "height": 1000})
        step("the list shows only names; the description is in the tooltip (pointer and keyboard), version, licence and attribution in the one of the size", show)
        def resize_tip():
            # a hover tooltip waits 350 ms: when the window changes size meanwhile it must not open, pinned to the bottom, over the progress of a download
            pg.mouse.move(2, 2)
            row = pg.locator("#lib-avail-list tr", has_text="Prova ESI+ MS2")
            row.locator("td").first.dispatch_event("pointerover", {"pointerType": "mouse", "bubbles": True})
            pg.set_viewport_size({"width": 1400, "height": 320}); frames(pg, 60)
            try:
                assert row.locator(".lib-tip").is_hidden(), row.locator(".lib-tip").bounding_box()
            finally:
                pg.set_viewport_size({"width": 1400, "height": 1000})
        step("a change of size puts away a tooltip, also one still waiting to open", resize_tip)
        def touch_tip():
            # a finger has no hover: the «i» of the row opens its tooltip and closes it again, and the tooltip stays inside the screen
            for w, h in ((1180, 820), (820, 1180)):
                c2 = b.new_context(viewport={"width": w, "height": h}, has_touch=True, is_mobile=True, locale="en-US"); c2.add_init_script("window.MZLAB_AUTO_CATALOGS = true"); g = c2.new_page()
                g.goto(URL); g.wait_for_function("window.LIB !== undefined && LIB.engine !== undefined", timeout=60000); g.evaluate("LIB.open()")
                i = g.locator("#lib-avail-list tr", has_text="Prova ESI+ MS2").locator(".lib-i"); i.wait_for(state="visible", timeout=20000)
                g.wait_for_selector("#lib-ff #lib-ff-go", timeout=20000); i.tap(); t = g.locator("#lib-tip-prova-pos"); t.wait_for(state="visible", timeout=5000)
                r = t.bounding_box(); assert i.get_attribute("aria-expanded") == "true" and r["x"] >= 0 and r["y"] >= 0 and r["x"] + r["width"] <= w and r["y"] + r["height"] <= h, r
                i.tap(); t.wait_for(state="hidden", timeout=5000); c2.close()
        step("on a touch screen the «i» of a row opens and closes its description", touch_tip)
        def for_this_file():
            # no file open: both polarities; the button names the size and starts nothing by itself
            pg.wait_for_selector("#lib-ff #lib-ff-go", timeout=20000)
            t = pg.inner_text("#lib-ff"); assert "For this file" in t and "MB" in t and "No file open" not in t and "No file open" in pg.text_content("#lib-tip-ff"), t
            assert not any(u.endswith(".bin") for u in reqs), reqs
        step("«For this file» offers the compatible packages with their size and downloads nothing on open", for_this_file)
        def gc_file():
            # an open file whose scan filters say «EI …» is GC-MS: no LC package is offered, the line says why
            pg.evaluate("window.__F = window.fetch; window.fetch = (u, o) => (String(u).includes('api/filters?k=99') ? Promise.resolve(new Response(JSON.stringify({ filters: [{ key: 'EI Scan' }] }))) : window.__F(u, o)); E.files.push({ k: 99, file: 'gc.raw', polarity: 'positive', label: 'gc' }); LIB.open(); 0")
            pg.wait_for_function("document.querySelector('#lib-ff')?.innerText.includes('GC-EI')", timeout=20000)
            assert pg.locator("#lib-ff #lib-ff-go").count() == 0
            # with an EI package in the catalogue (`tech` of its source) the same line offers that one, as it does for an LC file
            as_ei("gc_ei"); pg.evaluate("LIB.open(); 0")
            go = pg.locator("#lib-ff #lib-ff-go"); go.wait_for(timeout=20000)
            t = pg.inner_text("#lib-ff"); assert "EI" in t and "ESI" not in t and "MB" in t and go.get_attribute("title") == "Prova ESI+ MS2", t
            assert not any(u.endswith(".bin") for u in reqs), reqs
            as_ei(None); pg.evaluate("window.fetch = window.__F; E.files.pop(); LIB.open(); 0")
        step("a GC-EI file gets no LC download button; it gets the one of the EI package when the catalogue has it", gc_file)
        def interrupted():
            plan["prova-pos/001.bin"] = lambda n: "corrupt" if n == 1 else "ok"
            # half the piece once, then nothing: a browser may throw away the bytes that come together with the end of the line, so a second half could count as progress and start the tries again
            plan["prova-pos/002.bin"] = lambda n: "cut" if n == 1 else "drop"
            pg.click("#libdlg [data-one='prova-pos']")
            pg.wait_for_function("document.querySelector('#lib-avail-st').innerText.includes('No connection')", timeout=30000)
            assert hits["prova-pos/000.bin"] == 1 and hits["prova-pos/001.bin"] == 2, hits           # the corrupt piece was fetched again
            assert hits["prova-pos/002.bin"] == 5, hits           # asked again four times before the download gives up
            names = pg.evaluate("T.names()"); assert [n for n in names if n.endswith(".piece")] == [".mzlab/prova-pos.000.piece", ".mzlab/prova-pos.001.piece"], names
            assert "prova-pos.mzlib" not in names and pg.evaluate("T.states()") == []
        step("a corrupt piece is fetched again; an interruption keeps the verified pieces and installs nothing", interrupted)
        def resumed():
            pg.evaluate("window.__again = 0; LIB.pending = () => { window.__again++; }; 0")      # ends with a value that is not a function: Playwright would call a function result      # a search that found no library waits for the download
            plan.clear()
            pg.click("#libdlg [data-one='prova-pos']")
            pg.wait_for_function("document.querySelector('#lib-avail-st').innerText.includes('Downloaded and verified: 1')", timeout=30000)
            assert hits["prova-pos/000.bin"] == 1 and hits["prova-pos/001.bin"] == 2 and hits["prova-pos/002.bin"] == 6, hits   # only what was missing
            pg.wait_for_function("window.__again === 1", timeout=10000); assert pg.evaluate("LIB.pending") is None and not pg.evaluate("document.getElementById('libdlg').open")      # it ran once, on the new package
            pg.evaluate("LIB.open()"); pg.wait_for_selector("#libdlg[open] #lib-list", timeout=10000)      # the window closed for the rerun: the checks below read it, so open it again
            names = pg.evaluate("T.names()"); assert "prova-pos.mzlib" in names and not any(n.endswith((".piece", ".new")) for n in names), names
            s = pg.evaluate("T.states()"); assert s == [["prova-pos.mzlib", "pacchetto", "pronta", "1"]], s
            cell = pg.locator("#lib-list td[title='prova-pos.mzlib']")
            cell.wait_for(state="visible")
            assert pg.locator("#lib-avail-list [data-one]").count() == 0
            pol = cell.locator("xpath=..").locator("td").nth(3); assert pol.inner_text().startswith("ESI+"), pol.inner_text()
            # the catalogue comes after the list of the packages: its words are in the rows all the same (LIB-LIST-BEFORE-CATALOG)
            as_ei("gc_ei"); plan["catalogo.json"] = lambda n: "hold"; pg.evaluate("LIB.open(); 0")
            pg.evaluate("LIB.call('list').then(() => 0)"); frames(pg, 10)
            assert pol.inner_text().startswith("ESI+"), pol.inner_text()
            plan.clear(); srv.release()
            pg.wait_for_function("[...document.querySelectorAll('#lib-list tr')].some(r => r.cells[3].innerText === 'EI')", timeout=20000)      # electron ionisation has no ESI polarity
            as_ei(None); pg.evaluate("LIB.open(); 0")
            try:
                for width, height in [(1440, 900), (1280, 800), (820, 1180), (1180, 820)]:
                    pg.set_viewport_size({"width": width, "height": height})
                    assert cell.inner_text() == "Prova ESI+ MS2", cell.inner_text()
                    assert cell.evaluate("el => el.scrollWidth <= el.clientWidth + 1"), width
            finally:
                pg.set_viewport_size({"width": 1400, "height": 1000})
            r = pg.evaluate("T.search", [[[m + 3, v] for m, v in PEAKS], 321.1]); assert "Voce3" in r, r
        step("the download resumes from the first missing piece and the package is ready and searchable", resumed)
        # a second version, published while the first one is installed
        def update_flow():
            # keep the installed v1, publish a v2 whose total is wrong: the pieces are fine one by one, the whole is not
            keep = pg.evaluate("T.b64", "prova-pos.mzlib"); side = pg.evaluate("T.b64", ".mzlab/prova-pos.mzlib.pkg.json"); cat = pg.evaluate("T.b64", ".mzlab/catalogo.json")
            pg.evaluate("""async ([a, b, c]) => { const w = async (p, s) => { const parts = p.split("/"); let d = await (await navigator.storage.getDirectory()).getDirectoryHandle("librerie", { create: true }); for (const q of parts.slice(0, -1)) d = await d.getDirectoryHandle(q, { create: true });
                const f = await (await d.getFileHandle(parts[parts.length - 1], { create: true })).createWritable(); await f.write(Uint8Array.from(atob(s), ch => ch.charCodeAt(0))); await f.close(); };
              await w("prova-pos.mzlib", a); await w(".mzlab/prova-pos.mzlib.pkg.json", b); await w(".mzlab/catalogo.json", c); }""", [keep, side, cat])
            e2 = publish(MSP2, "2", wrong_total=True)
            pg.evaluate("""async ([a, b, c]) => { const w = async (p, s) => { const parts = p.split("/"); let d = await (await navigator.storage.getDirectory()).getDirectoryHandle("librerie", { create: true }); for (const q of parts.slice(0, -1)) d = await d.getDirectoryHandle(q, { create: true });
                const f = await (await d.getFileHandle(parts[parts.length - 1], { create: true })).createWritable(); await f.write(Uint8Array.from(atob(s), ch => ch.charCodeAt(0))); await f.close(); };
              await w("prova-pos.mzlib", a); await w(".mzlab/prova-pos.mzlib.pkg.json", b); await w(".mzlab/catalogo.json", c); }""", [keep, side, cat])
            boot()
            s = pg.evaluate("T.states()"); assert s == [["prova-pos.mzlib", "pacchetto", "pronta", "1"]], s              # the cached catalog is the old one: nothing to update yet
            pg.evaluate("LIB.open()"); pg.wait_for_selector("#libdlg [data-one='prova-pos']", timeout=20000)
            assert "Update available" in pg.text_content("#lib-avail-list"), pg.text_content("#lib-avail-list")
            assert pg.evaluate("T.states()")[0][2] == "aggiornamento"
            pg.click("#libdlg [data-one='prova-pos']")
            pg.wait_for_function("document.querySelector('#lib-avail-st').innerText.includes('Invalid piece or file')", timeout=30000)
            s = pg.evaluate("T.states()"); assert s[0][0] == "prova-pos.mzlib" and s[0][3] == "1", s                      # the old package is untouched
            names = pg.evaluate("T.names()"); assert not any(n.endswith((".piece", ".new")) for n in names), names
            assert pg.evaluate("T.b64", "prova-pos.mzlib") == keep
            # the right total: the update replaces it
            e2["sha256"] = hashlib_sha(OUT, e2); (OUT / "catalogo.json").write_text(json.dumps({"format": "libraries/2", "piece": lp.PIECE, "libraries": [e2], "external": []}), encoding="utf-8")
            pg.evaluate("LIB.open()"); pg.wait_for_selector("#libdlg [data-one='prova-pos']"); pg.click("#libdlg [data-one='prova-pos']")
            pg.wait_for_function("document.querySelector('#lib-avail-st').innerText.includes('Downloaded and verified: 1')", timeout=30000)
            s = pg.evaluate("T.states()"); assert s == [["prova-pos.mzlib", "pacchetto", "pronta", "2"]], s
            assert "SoloNellaV2" in pg.evaluate("T.search", [QPEAKS, 300.1])
        def hashlib_sha(out, e):
            import hashlib
            return hashlib.sha256(b"".join((out / p["file"]).read_bytes() for p in e["pieces"])).hexdigest()
        step("an update with a wrong total fails and leaves the old package; with the right one it replaces it", update_flow)
        def known_next_visit():
            e3 = json.loads((OUT / "catalogo.json").read_text(encoding="utf-8"))["libraries"][0]; e3["version"] = "3"
            (OUT / "catalogo.json").write_text(json.dumps({"format": "libraries/2", "piece": lp.PIECE, "libraries": [e3], "external": []}), encoding="utf-8")
            pg.evaluate("LIB.open()"); pg.wait_for_function("document.querySelector('#lib-avail-list').innerText.includes('Update available')", timeout=20000)
            before = len(reqs); boot()
            s = pg.evaluate("T.states()"); assert s == [["prova-pos.mzlib", "pacchetto", "aggiornamento", "2"]], s
            assert len(reqs) == before, "no network call without a click"
        step("«update available» is known at the next visit without asking the network", known_next_visit)
        def local_name():
            pg.evaluate("""async () => {
                const dir = await (await navigator.storage.getDirectory()).getDirectoryHandle("librerie");
                const src = await (await dir.getFileHandle("prova-pos.mzlib")).getFile();
                const out = await (await dir.getFileHandle("local-copy.mzlib", {create:true})).createWritable();
                await out.write(src);
                await out.close();
                LIB.open();
            }""")
            assert pg.locator("#lib-list td[title='local-copy.mzlib']").inner_text() == "local-copy"
            assert pg.locator("#lib-list td[title='prova-pos.mzlib']").inner_text() == "Prova ESI+ MS2"
        step("a local package keeps its file stem beside the catalog title", local_name)
        def first_piece():
            pg.wait_for_function("T.names().then(n => n.includes('.mzlab/prova-pos.000.piece'))", timeout=20000); assert "Downloading: " in pg.inner_text("#lib-avail-st"), pg.inner_text("#lib-avail-st")
        def cancel():
            pg.evaluate("T.wipe()"); boot(); srv.reset()
            plan["prova-pos/001.bin"] = lambda n: "hold"
            pg.evaluate("LIB.open()")
            # The installed list above the button and the catalogue load independently.
            # Finish both before aiming the pointer. Keep the rescan during the press.
            pg.wait_for_selector("#libdlg[data-auto='recent'] #lib-list > p")
            pg.wait_for_selector("#libdlg [data-one='prova-pos']")
            pg.evaluate("document.fonts.ready.then(() => true)")
            # the list is drawn again while the button is held down: the click must not be lost
            pg.hover("#libdlg [data-one='prova-pos']"); pg.mouse.down(); pg.evaluate("document.querySelector('#lib-fscan').onclick()"); frames(pg, 60); pg.mouse.up()
            pg.wait_for_selector("#lib-avail-cancel:not([hidden])"); first_piece()
            # in a window lower than the list, at the top and at the end of it, the progress and Cancel stay in view
            for w, h in ((1440, 420), (820, 420)):
                pg.set_viewport_size({"width": w, "height": h})
                for y in (0, 99999):
                    seen = pg.evaluate("""y => { const d = document.querySelector('#libdlg'); d.scrollTop = y; return [d.scrollHeight > d.clientHeight, ...['#lib-avail-cancel', '#lib-avail-st [data-r=bar]'].map(q => {
                        const e = document.querySelector(q), r = e.getBoundingClientRect(); return r.height > 0 && r.top >= 0 && r.bottom <= innerHeight && e.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)); })]; }""", y)
                    assert seen == [True, True, True], (w, h, y, seen)
            pg.set_viewport_size({"width": 1400, "height": 1000})
            pg.click("#lib-avail-cancel")
            pg.wait_for_function("document.querySelector('#lib-avail-st').innerText.includes('cancelled')", timeout=30000)
            names = pg.evaluate("T.names()"); assert "prova-pos.mzlib" not in names and ".mzlab/prova-pos.000.piece" in names, names
            srv.release()
        step("cancel stops the download, keeps the verified pieces and installs nothing", cancel)
        def queue_others():
            # while one package downloads the other rows stay usable: a click queues them and they run after it
            pg.evaluate("T.wipe()"); plan.clear(); hits.clear()
            with tempfile.TemporaryDirectory() as d:
                f = Path(d) / "p.mzlib"; f.write_bytes(RAW[0])
                if OUT.exists(): shutil.rmtree(OUT)
                ea = lp.entry("prova-pos", "Prova ESI+ MS2", 1, "1", "Test", "https://example.org", "CC0; prova", {"CC0": 1}, {"Prova": 1}, f, OUT, "A")
                eb = lp.entry("prova-due", "Seconda · ESI+ · MS2", 1, "1", "Test", "https://example.org", "CC0; prova", {"CC0": 1}, {"Prova": 1}, f, OUT, "B")
            (OUT / "catalogo.json").write_text(json.dumps({"format": "libraries/2", "piece": lp.PIECE, "libraries": [ea, eb], "external": []}), encoding="utf-8")
            boot(); plan["prova-pos/001.bin"] = lambda n: "hold"
            pg.evaluate("LIB.open()"); pg.wait_for_selector("#libdlg [data-one='prova-due']")
            pg.click("#libdlg [data-one='prova-pos']"); first_piece()
            assert pg.is_disabled("#libdlg [data-one='prova-pos']") and pg.is_enabled("#libdlg [data-one='prova-due']") and pg.is_enabled("#libdlg [data-one='prova-due']")
            pg.click("#libdlg [data-one='prova-due']")
            pg.wait_for_function("document.querySelector(\"#libdlg [data-one='prova-due']\").innerText.includes('Queued')", timeout=5000)
            plan.clear(); srv.release()
            pg.wait_for_function("document.querySelector('#lib-avail-list').innerText.length > 0 && !document.querySelector('#libdlg [data-one]')", timeout=60000)
            s = pg.evaluate("T.states()"); assert sorted(x[0] for x in s) == ["prova-due.mzlib", "prova-pos.mzlib"], s
        step("other rows stay usable while a package downloads: they queue and run after it", queue_others)
        def app_events():
            # the app says the progress with events; `event` is beside `core` in window.__TAURI__, and this stand-in has the same shape
            pg.evaluate("T.wipe()"); plan.clear(); boot(); pg.evaluate("LIB.open()"); pg.wait_for_selector("#libdlg[data-auto='recent'] #lib-list > p"); pg.wait_for_selector("#libdlg [data-one='prova-pos']")
            pg.evaluate("""() => { let tell = null; window.gone = 0;
              const ended = new Promise(ok => { window.finish = ok; });
              window.__TAURI__ = { event: { listen: async (name, f) => { if (name === "lib-progress") tell = p => f({ payload: p }); return () => { gone++; }; } },
                core: { invoke: async c => { if (c === "lib_download" || c === "lib_install_zip") { tell({ id: "prova-pos", piece: 1, pieces: 4, bytes: 5e6, total: 1e7 }); await ended; return JSON.stringify({ done: [], failed: [] }); } return "{}"; } } }; }""")
            pg.click("#libdlg [data-one='prova-pos']")
            pg.wait_for_function("document.querySelector('#lib-avail-st').innerText.includes('Downloading: 5 of 10 MB')", timeout=5000)
            pg.wait_for_function("(() => { const b = document.querySelector('#lib-avail-st [data-r=bar]'); return b.querySelector('i').getBoundingClientRect().width > b.getBoundingClientRect().width / 3; })()", timeout=5000)
            pg.evaluate("""async () => { const box = document.createElement("div"); box.id = "zip-try"; document.querySelector("#libdlg").append(box);
              (await import(new URL("static/libreria-zip.js", document.baseURI))).mount(box, { T: () => __TAURI__.core, errText: k => k, refresh: async () => {}, reload: async () => {} }); box.querySelector("#lib-zip-go").click(); }""")
            pg.wait_for_function("document.querySelector('#zip-try [aria-live]').innerText.includes('prova-pos: piece 1 of 4')", timeout=5000)
            pg.evaluate("finish()"); pg.wait_for_function("gone === 2", timeout=5000)
        step("in the app the events of the engine move the bar of the download and the line of «Install from file»", app_events)
        def auto_update():
            # LIB-UPDATE-AUTO: version 1 installed, version 2 on the site, the last check older than a week -> the window updates by itself, once, and says so
            pg.evaluate("T.wipe()"); plan.clear(); hits.clear()
            publish(MSP1, "1")
            pg.evaluate("LIB.open()")
            pg.wait_for_selector("#libdlg[data-auto='recent'] #lib-list > p")
            pg.click("#libdlg [data-one='prova-pos']")
            pg.wait_for_function("document.querySelector('#lib-avail-st').innerText.includes('Downloaded and verified: 1')", timeout=30000)
            keep, side, cat = pg.evaluate("T.b64", "prova-pos.mzlib"), pg.evaluate("T.b64", ".mzlab/prova-pos.mzlib.pkg.json"), pg.evaluate("T.b64", ".mzlab/catalogo.json")
            publish(MSP2, "2")
            pg.evaluate("T.wipe()"); pg.evaluate(RESTORE, [keep, side, cat]); boot(False)                      # v1 installed, no check recorded yet, v2 on the site
            assert pg.evaluate("T.autoState()") is None and pg.evaluate("T.states()")[0][3] == "1"
            n_bins = len([u for u in reqs if u.endswith(".bin")])
            pg.evaluate("LIB.open()")
            pg.wait_for_function("document.querySelector('#lib-avail-st').innerText.includes('Downloaded and verified: 1')", timeout=60000)
            assert "Weekly update of the libraries" in pg.inner_text("#lib-avail-st"), pg.inner_text("#lib-avail-st")
            s = pg.evaluate("T.states()"); assert s == [["prova-pos.mzlib", "pacchetto", "pronta", "2"]], s
            assert "SoloNellaV2" in pg.evaluate("T.search", [QPEAKS, 300.1])
            st = pg.evaluate("T.autoState()"); assert "on" not in st and abs(st["checked"] - time.time() * 1000) < 120000, st
            assert len([u for u in reqs if u.endswith(".bin")]) > n_bins
            # the window sums up the space and the browser's answer about keeping the data is one calm line (hidden when it was granted)
            s = pg.locator("#libdlg .lib-sum"); assert s.inner_text() == "1 library" and " MB" in s.get_attribute("title"), s.inner_text()
            assert pg.is_hidden("#lib-fpersist") == pg.evaluate("navigator.storage.persisted()")
            if not pg.is_hidden("#lib-fpersist"): assert "does not guarantee" in pg.inner_text("#lib-fpersist")
            shots = os.environ.get("MZLAB_SHOTS")
            if shots:      # the window as the user sees it: libraries installed, switch on, the browser's answer about keeping the data
                Path(shots).mkdir(parents=True, exist_ok=True)
                for name, w, h in (("desktop-1440", 1440, 900), ("tablet-landscape", 1180, 820), ("tablet-portrait", 820, 1180)):
                    pg.set_viewport_size({"width": w, "height": h}); pg.screenshot(path=str(Path(shots) / f"finestra-{name}.png"))
                pg.set_viewport_size({"width": 1400, "height": 1000})
            # version 3 appears: the check was made a moment ago, so nothing is downloaded by itself and the row says «Update available»
            e3 = json.loads((OUT / "catalogo.json").read_text(encoding="utf-8"))["libraries"][0]; e3["version"] = "3"; e3["sha256"] = "1" * 64
            (OUT / "catalogo.json").write_text(json.dumps({"format": "libraries/2", "piece": lp.PIECE, "libraries": [e3], "external": []}), encoding="utf-8")
            n_bins = len([u for u in reqs if u.endswith(".bin")]); pg.evaluate("LIB.open()"); pg.wait_for_function("document.querySelector('#lib-avail-list').innerText.includes('Update available')", timeout=20000)
            pg.wait_for_selector("#libdlg[data-auto='recent']", timeout=20000); assert len([u for u in reqs if u.endswith(".bin")]) == n_bins, "no automatic download inside the week"
            # there is no switch in the window; the file of the old window with the update switched off is read as «on»: the next open, a week on, checks again
            assert pg.locator("#libdlg #lib-auto").count() == 0 and "once a week" not in pg.inner_text("#lib-avail-list")
            pg.evaluate("T.stamp", [False, 0]); boot(False); pg.evaluate("LIB.open()")
            pg.wait_for_selector("#libdlg[data-auto='update']", timeout=20000)
            assert "on" not in pg.evaluate("T.autoState()"), "the saved file has no switch any more"
        step("the weekly update installs the newer package once, stays quiet inside the week and ignores an old off switch", auto_update)
        step("no page errors", lambda: [(_ for _ in ()).throw(AssertionError(str(errs[:3]))) for _ in [0] if errs])
        b.close()
finally:
    srv.close()
    shutil.rmtree(OUT, ignore_errors=True)
