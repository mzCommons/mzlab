"""Spectral libraries with the WebAssembly engine (crates/mzlab-lib-wasm) on the built site: a synthetic MSP is imported into a .mzlib in OPFS, identity and
analogues are searched, the library survives a reload, an old MZL1 archive (seeded in OPFS) is converted once and its old files go (one that cannot be converted stays listed with its reason), a dead engine is
replaced, an engine that does not start gives an error with the cause and no other scores, the .wasm stays within its cap (tools/moduli/librerie.toml), and an iPad with the Mac user agent gets the
block cache of tablets (the page names the device to the worker).
Needs the site: python tools/build_site.py; the .wasm is built here when cargo and wasm-bindgen exist (the CI builds it in site/static/wasm-lib)."""
# covers: mzlab/web/libreria, crates/
from pathlib import Path
import json, os, re, shutil, subprocess, sys, time
from playwright.sync_api import sync_playwright
from lib import ROOT
sys.path.insert(0, str(ROOT / "tools"))
import moduli
LIMIT = moduli.tollerato(moduli.load_manifests()["librerie"]["tetto"])
from lib_copie import copy_site_file

from lib import free_port; PORT = free_port()
errs = []
def step(name, fn):
    try: fn(); print("  ", (name, "ok"))
    except Exception as e: print("  ", (name, "FAIL " + str(e)[:400]))

wasm = ROOT / "site" / "static" / "wasm-lib" / "mzlab_lib_wasm.js"
if not (ROOT / "site" / "index.html").exists():
    print("  ", ("site", "FAIL site/ not built: python tools/build_site.py")); sys.exit(0)
built_here = False
if not wasm.exists():
    if shutil.which("cargo") and shutil.which("wasm-bindgen"):
        built_here = True
        subprocess.run(["cargo", "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-lib-wasm"], cwd=ROOT, check=True)
        subprocess.run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", str(wasm.parent), "target/wasm32-unknown-unknown/release/mzlab_lib_wasm.wasm"], cwd=ROOT, check=True)
        if shutil.which("wasm-opt"):
            bg = str(wasm.parent / "mzlab_lib_wasm_bg.wasm")
            subprocess.run(["wasm-opt", "-Oz", "--enable-bulk-memory", "--enable-sign-ext", "--enable-mutable-globals", "--enable-nontrapping-float-to-int", "-o", bg, bg], cwd=ROOT, check=True)
            built_here = False                                         # the final size can be checked
    else:
        print("  ", ("wasm", "FAIL site/static/wasm-lib missing and no cargo + wasm-bindgen to build it")); sys.exit(0)
# the page of the site is a copy: make sure it is the current worker
for f in ("libreria-worker.js", "libreria.js", "libreria-cartella.js", "libreria-pulizia.js", "libreria-package.js"):
    copy_site_file(ROOT / "mzlab" / "web" / f, ROOT / "site" / "static" / f)

def rec(name, prec, peaks, extra="Ion_mode: Positive\nPrecursor_type: [M+H]+\nCollision_energy: 30\nInstrument_type: QTRAP\n"):
    return f"Name: {name}\nPrecursorMZ: {prec}\n{extra}Num Peaks: {len(peaks)}\n" + "\n".join(f"{m:.4f}\t{i:.1f}" for m, i in peaks) + "\n"
PEAKS = [(60.5, 100), (100.1, 400), (150.2, 900), (200.3, 300), (250.4, 200), (280.7, 150)]
MSP = "\n".join([rec("Match", 300.1, PEAKS), rec("Spostato", 300.1, [(m + 40, i) for m, i in PEAKS]), rec("Parziale", 300.1, PEAKS[:3]), rec("Lontano", 400.1, PEAKS),
                 rec("Negativo", 300.1, PEAKS, "Ion_mode: Negative\nPrecursor_type: [M-H]-\n"), "Name: Senza precursore\nNum Peaks: 1\n100 100\n"])
ANA = "\n".join([rec("Analogo", 300.1, PEAKS), rec("Estraneo", 310.0, [(55.0, 100), (95.0, 300), (120.0, 800), (180.0, 300), (222.0, 100)])])
QPEAKS = [list(p) for p in PEAKS]
APEAKS = [[m + 16 if m > 120 else m, i] for m, i in PEAKS]          # the analogue plus 16 Da on the last peaks
ADD = """async ([name, text]) => { const r = await LIB.call("add", { file: new File([text], name, { type: "text/plain" }) }); return r.info; }"""
SEARCH = """async ([peaks, prec, pol]) => { const r = await LIB.call("search", { peaks, prec, pol, tol: { v: 10, unit: "ppm" }, frag: 0.01 }); return { names: r.results.map(x => x.name), ent: r.results.map(x => x.ent), cos: r.results.map(x => x.cos), shared: r.results.map(x => x.shared), lic: r.results.map(x => x.lib), q: r.query.mz.length, massOnly: r.massOnly }; }"""
FILES = """async () => { const out = []; const walk = async (d, pre) => { for await (const [n, h] of d.entries()) { out.push(pre + n); if (h.kind === "directory") await walk(h, pre + n + "/"); } }; await walk(await navigator.storage.getDirectory(), ""); return out.sort(); }"""

srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(ROOT / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(1)
URL = f"http://127.0.0.1:{PORT}/"
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None); ctx = b.new_context(viewport={"width": 1400, "height": 1000}); pg = ctx.new_page()
        pg.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
        pg.on("response", lambda r: errs.append(("http%d" % r.status, r.url)) if r.status >= 400 else None)
        def boot(url=URL):
            pg.goto(url); pg.wait_for_function("window.LIB !== undefined && LIB.engine !== undefined", timeout=60000)
        def engine():
            boot(); e = pg.evaluate("LIB.engine.info()"); assert e["wasm"] is True, e
            size = (ROOT / "site" / "static" / "wasm-lib" / "mzlab_lib_wasm_bg.wasm").stat().st_size
            # the cap of tools/moduli/librerie.toml with the tolerance of the build step (tools/moduli.py: up to 5 % over is a warning there, not a failure); built here without wasm-opt: the size is only checked in the CI, which optimises it
            if not built_here: assert size <= LIMIT, f"the .wasm is {size} bytes (limit {LIMIT}: the cap of tools/moduli/librerie.toml and its 5 % tolerance)"
        step("the WebAssembly engine loads (the .wasm is within its cap)", engine)
        def tablet():
            # iPadOS Safari sends the Mac user agent; only the page sees its touch points (a worker has no maxTouchPoints), so the page names the device
            mac = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.4 Safari/605.1.15"
            for touch, small in ((5, True), (0, False)):
                c = b.new_context(user_agent=mac, viewport={"width": 1180, "height": 820})
                c.add_init_script("Object.defineProperty(Navigator.prototype,'platform',{get:()=>'MacIntel'});Object.defineProperty(Navigator.prototype,'maxTouchPoints',{get:()=>%d});" % touch)
                q = c.new_page(); q.goto(URL); q.wait_for_function("window.LIB !== undefined && LIB.engine !== undefined", timeout=60000)
                e = q.evaluate("LIB.engine.info()"); c.close()
                assert e["wasm"] is True and e["small"] is small and e["cache_mb"] == (32 if small else 64), (touch, e)
        step("an iPad with the Mac user agent gets the 32 MB block cache of tablets, a Mac the 64 MB", tablet)
        def imp():
            info = pg.evaluate(ADD, ["prova.msp", MSP])
            assert info["store"] == "mzlib" and info["n"] == 5 and info["dropped"] == 1 and info["noPrec"] == 1 and info["pos"] == 4 and info["neg"] == 1 and info["cut"] == 0, info
            f = pg.evaluate(FILES); assert any(x.endswith(".mzlib") for x in f) and not any((x.endswith(".tmp") and x != "probe.tmp") or x.endswith(".idx") for x in f) and any(x.startswith("librerie/.mzlab/prova.msp.") for x in f), f
        step("import: an index in `.mzlab/` of the OPFS folder, no temporary file, one record discarded", imp)
        def search():
            r = pg.evaluate(SEARCH, [QPEAKS, 300.1, 1])
            assert r["names"][0] == "Match" and "Negativo" not in r["names"] and "Lontano" not in r["names"] and "Parziale" in r["names"] and "Spostato" not in r["names"], r   # the shifted spectrum shares no peak: counted in massOnly, not listed
            assert r["massOnly"] == 1, r
            assert r["ent"][0] > 0.999 and r["cos"][0] > 0.999 and r["shared"][0] == 6, r
            assert r["ent"] == sorted(r["ent"], reverse=True) and r["q"] == 6, r
        step("identity: Match first, other polarity and far precursor left out", search)
        def listing():
            pg.evaluate("LIB.open()"); pg.wait_for_selector("#libdlg #lib-list table", timeout=20000)
            t = pg.inner_text("#libdlg #lib-list"); assert "prova" in t and "5" in t, t
            pg.click("#lib-x")
        step("the Libraries window lists it", listing)
        def analogs():
            info = pg.evaluate(ADD, ["analoghi.msp", ANA]); assert info["n"] == 2, info
            r = pg.evaluate("""async (q) => { const r = await LIB.call("analogs", { peaks: q, prec: 316.1, pol: 1, frag: 0.01, maxDelta: 200, max: 10 }); return r.results.map(x => ({ name: x.name, mcos: x.mcos, delta: x.delta, shifted: x.shifted, matched: x.matched })); }""", APEAKS)
            a = [x for x in r if x["name"] == "Analogo"]
            assert a and a[0]["mcos"] > 0.99 and abs(a[0]["delta"] - 16.0) < 1e-6 and a[0]["shifted"] == 4 and a[0]["matched"] == 6 and not any(x["name"] == "Estraneo" for x in r), r
        step("analogues: the shifted neighbour with delta 16 and 4 shifted peaks", analogs)
        def reload_():
            boot(); l = pg.evaluate("LIB.call('list').then(r => r.libs.map(x => [x.name, x.store, x.n]))")
            assert ["prova", "mzlib", 5] in l and ["analoghi", "mzlib", 2] in l, l
            r = pg.evaluate(SEARCH, [QPEAKS, 300.1, 1]); assert r["names"][0] == "Match", r
        step("after a reload the libraries are still there and searchable", reload_)
        def replaced():
            info = pg.evaluate(ADD, ["prova.msp", rec("Nuovo", 300.1, PEAKS)]); assert info["n"] == 1, info
            r = pg.evaluate(SEARCH, [QPEAKS, 300.1, 1]); assert "Nuovo" in r["names"] and not {"Match", "Parziale"} & set(r["names"]), r      # the engine still had the first file open
        step("a file of the same name imported again after a search: only its spectra answer", replaced)
        def remove():
            for x in pg.evaluate("LIB.call('list').then(r => r.libs.map(x => x.id))"): pg.evaluate("id => LIB.call('remove', { id })", x)
            f = pg.evaluate(FILES); assert not any(n.endswith((".mzlib", ".info.json")) or (n.endswith(".tmp") and n != "probe.tmp") for n in f), f
        step("remove: every file of the library goes", remove)
        def cut():
            big = rec("Molti", 900.1, [(50 + i * 0.001, 10) for i in range(200_001)]) + "\n" + rec("Pochi", 900.2, PEAKS)
            pg.evaluate("LIB.open()"); pg.wait_for_selector("#libdlg #lib-file", state="attached", timeout=20000)
            pg.set_input_files("#libdlg #lib-file", files=[{"name": "molti.msp", "mimeType": "text/plain", "buffer": big.encode()}])
            want = pg.evaluate("I18N.t('lib.cutN', { n: I18N.num(1), max: I18N.num(200000) })")
            pg.wait_for_function("() => !document.querySelector('#libdlg #lib-st progress') && !!document.querySelector('#libdlg #lib-st div')", timeout=60000)
            st = pg.inner_html("#libdlg #lib-st"); assert want in st and "class=\"err\"" not in st, st
            l = pg.evaluate("LIB.call('list').then(r => r.libs.map(x => [x.name, x.n, x.cut, x.id]))"); assert [x[:3] for x in l] == [["molti", 2, 1]], l
            pg.click("#lib-x"); pg.evaluate("id => LIB.call('remove', { id })", l[0][3])
        step("a spectrum over the engine's peak cap: one calm line in the import summary names the cap and what was kept", cut)
        SEED = """async ([name, specs, bad]) => {
          const d = await navigator.storage.getDirectory(), id = "lib" + name, put = async (n, data) => { const s = await (await d.getFileHandle(n, { create: true })).createWritable(); await s.write(data); await s.close(); };
          const n = specs.length, pad8 = x => (x + 7) & ~7, ord = [...Array(n).keys()].sort((a, b) => specs[a].prec - specs[b].prec || a - b);
          const o1 = 16, o2 = o1 + n * 8, o3 = o2 + pad8(n * 4), o4 = o3 + pad8(n), buf = new ArrayBuffer(pad8(o4 + (n + 1) * 4)), off = [0]; let tot = 0;
          specs.forEach(s => { tot += s.peaks.length; off.push(tot); });
          new Uint32Array(buf, 0, 4).set([bad ? 0 : 0x4d5a4c31, n, tot, 0]); new Float64Array(buf, o1, n).set(ord.map(i => specs[i].prec)); new Uint32Array(buf, o2, n).set(ord);
          new Int8Array(buf, o3, n).set(specs.map(s => s.pol)); new Uint32Array(buf, o4, n + 1).set(off);
          const pk = new Float32Array(tot * 2); let k = 0; specs.forEach(s => { const mx = Math.max(...s.peaks.map(p => p[1])); s.peaks.forEach(p => { pk[k++] = p[0]; pk[k++] = p[1] / mx; }); });
          await put(id + ".idx", buf); await put(id + ".peaks", pk.buffer); await put(id + ".meta.json", JSON.stringify(specs.map(s => [s.name, "[M+H]+", "30", "QTRAP", "", "", "", "", "", ""])));
          await put(id + ".info.json", JSON.stringify({ id, name, file: name + ".msp", size: 1, n, pos: n, neg: 0, dropped: 0, noPrec: 0, noPeaks: 0, broken: 0, peaks: tot, date: Date.now(), fmt: "msp" })); return id; }"""
        OLD = [{"name": "Match", "prec": 300.1, "pol": 1, "peaks": PEAKS}, {"name": "Spostato", "prec": 300.1, "pol": 1, "peaks": [(m + 40, i) for m, i in PEAKS]},
               {"name": "Parziale", "prec": 300.1, "pol": 1, "peaks": PEAKS[:3]}]
        def migrate():
            boot(); pg.evaluate(SEED, ["vecchia", OLD, False])
            l = pg.evaluate("LIB.call('list').then(r => r.libs.map(x => [x.name, x.store, x.n]))")
            assert l == [["vecchia", "mzlib", 3]], l
            f = pg.evaluate(FILES); assert any(x.endswith(".mzlib") for x in f) and not any(x.endswith((".idx", ".peaks", ".meta.json")) for x in f), f
            r1 = pg.evaluate(SEARCH, [QPEAKS, 300.1, 1]); assert r1["names"][0] == "Match" and r1["ent"][0] > 0.99 and "Parziale" in r1["names"] and "Spostato" not in r1["names"] and r1["massOnly"] == 1, r1
            pg.evaluate("LIB.call('list').then(r => Promise.all(r.libs.map(x => LIB.call('remove', { id: x.id }))))")
        step("an old MZL1 archive is converted once, the old files go, the search still works", migrate)
        def migrate_big():
            five = [{"name": f"C{i}", "prec": 200.1 + 50 * i, "pol": 1, "peaks": [(m + 7 * i, k) for m, k in PEAKS]} for i in range(5)]
            boot(); pg.evaluate(SEED, ["grande", five, False])
            pg.evaluate("""async () => { const h = await (await navigator.storage.getDirectory()).getFileHandle("libgrande.peaks"), w = await h.createWritable({ keepExistingData: true }); await w.truncate(200e6 + 8); await w.close(); }""")      # over the size read whole: the peaks come through the window
            assert pg.evaluate("LIB.call('list').then(r => r.libs.map(x => [x.name, x.store, x.n]))") == [["grande", "mzlib", 5]]
            for s in five:
                r = pg.evaluate(SEARCH, [s["peaks"], s["prec"], 1]); assert r["names"] == [s["name"]] and r["ent"][0] > 0.99, (s["name"], r)
            pg.evaluate("LIB.call('list').then(r => Promise.all(r.libs.map(x => LIB.call('remove', { id: x.id }))))")
        step("a large old archive is read through a window: every spectrum keeps its own peaks", migrate_big)
        def migrate_fails():
            boot(); pg.evaluate(SEED, ["rotta", OLD, True])
            l = pg.evaluate("LIB.call('list').then(r => r.libs.map(x => [x.name, x.store || null, x.legacyError && x.legacyError.key]))")
            assert l == [["rotta", None, "lib.err.archive"]], l
            f = pg.evaluate(FILES); assert any(x.endswith(".idx") for x in f) and not any(x.endswith(".mzlib") for x in f), f
            r = pg.evaluate(SEARCH, [QPEAKS, 300.1, 1]); assert r["names"] == [], r                    # listed with its reason, never searched by another engine
            pg.evaluate("LIB.open()"); pg.wait_for_selector("#libdlg #lib-list table", timeout=20000)
            t = pg.inner_text("#libdlg #lib-list"); assert "rotta" in t and "not converted" in t, t
            pg.click("#lib-x"); pg.evaluate("LIB.call('remove', { id: 'librotta' })")
            f = pg.evaluate(FILES); assert not any(x.startswith("librotta") for x in f), f
        step("an old archive the engine cannot convert stays listed with its reason and is not searched", migrate_fails)
        def die_once():
            pg.evaluate("LIB.engine.crash()")
            r = pg.evaluate(SEARCH, [QPEAKS, 300.1, 1]); assert r["names"] == [] or r["names"][0] == "Match", r
            assert pg.evaluate("LIB.engine.info().then(e => e.wasm)") is True
        step("the engine dies: a new worker answers", die_once)
        def no_engine():
            c2 = b.new_context(viewport={"width": 1200, "height": 800}); c2.route("**/wasm-lib/**", lambda r: r.abort()); q = c2.new_page()
            q.goto(URL); q.wait_for_function("window.LIB !== undefined && LIB.engine !== undefined", timeout=60000)
            e = q.evaluate("LIB.engine.info()"); assert e["wasm"] is False and e["error"], e
            add = """async () => LIB.call("add", { file: new File([%s], "x.msp", { type: "text/plain" }) }).then(r => "ok", e => e.key)""" % json.dumps(MSP)
            got = q.evaluate(add); assert got == "lib.err.engineStopped", got
            said = q.locator("#toast-container .toast-msg").all_inner_texts(); assert any("stopped again" in t for t in said) and not any("{" in t for t in said), said      # the notice names the cause
            assert q.evaluate("LIB.call('search', { peaks: [[100, 1]], prec: 300.1, pol: 1, tol: { v: 10, unit: 'ppm' }, frag: 0.01 }).then(r => r.results.length)") == 0, "empty search"      # no library: nothing to start
            c2.unroute("**/wasm-lib/**")
            got = q.evaluate(add); assert got == "ok", got                                                  # the next action retries the engine: that is the retry
            c2.close()
        step("the engine does not start: the page gets an error with the cause (no JavaScript scores), the next action retries", no_engine)
        def package_idb():
            # a browser without synchronous OPFS handles (Safari before 15.2) and no folder: the worker is served without createSyncAccessHandle, so the libraries go to IndexedDB
            pkg = list((ROOT / "crates" / "mzlab-lib" / "tests" / "data" / "v1_small.mzlib").read_bytes())
            c3 = b.new_context(viewport={"width": 1200, "height": 800}, service_workers="block")
            c3.route(re.compile(r"libreria-worker\.js"), lambda r: r.fulfill(response=r.fetch(), body="delete FileSystemFileHandle.prototype.createSyncAccessHandle;\n" + r.fetch().text()))
            q = c3.new_page(); q.goto(URL); q.wait_for_function("window.LIB !== undefined && LIB.engine !== undefined", timeout=60000)
            add = """async ([name, bytes]) => LIB.call("add", { file: new File([new Uint8Array(bytes)], name) }).then(r => "ok:" + r.info.n, e => e.key)"""
            libs = lambda: q.evaluate("LIB.call('list').then(r => r.libs.map(x => [x.file, x.store, x.n]))")
            got = q.evaluate(add, ["a.mzlib", pkg]); assert got == "ok:4", got
            assert libs() == [["a.mzlib", "mzlib", 4]], libs()
            names = q.evaluate(SEARCH, [[[60.5, 0.25], [90.25, 1.0], [120.125, 0.5], [182.1, 2.0]], 200.1, 1])["names"]; assert "V1 spectrum 0" in names, names
            flipped = list(pkg); flipped[len(flipped) // 2] ^= 0xFF
            for bad in (flipped, list(b"this is not a package")):
                assert q.evaluate(add, ["a.mzlib", bad]) == "lib.err.corrupt"
            assert libs() == [["a.mzlib", "mzlib", 4]], libs()          # a package that does not read adds nothing
            c3.close()
        step("no folder and no synchronous OPFS: a .mzlib is checked and stored in IndexedDB, a broken one adds nothing", package_idb)
        BIG = r"""([n]) => { const parts = []; for (let i = 0; i < n; i++) { let t = `Name: S${i}\nPrecursorMZ: ${200 + i * 0.01}\nIon_mode: Positive\nPrecursor_type: [M+H]+\nNum Peaks: 100\n`; for (let j = 0; j < 100; j++) t += `${50 + j * 2 + i * 0.0001}\t${100 + j}\n`; parts.push(t + "\n"); } window.__big = new File(parts, "big.msp", { type: "text/plain" }); return window.__big.size; }"""
        ctx = b.new_context(viewport={"width": 1400, "height": 1000}); pg = ctx.new_page()          # a fresh origin storage: only this test's files are in the root
        pg.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
        LEFT = lambda: [x for x in pg.evaluate(FILES) if re.fullmatch(r"lib[a-z0-9]+\.(tmp|mzlib|peaks|idx|meta\.json|info\.json(\.new)?)", x)]
        def interrupted():
            boot(); pg.evaluate(BIG, [30000])
            pg.evaluate("(() => { window.__p = LIB.call('add', { file: window.__big }); window.__p.catch(() => {}); return 1; })()")
            pg.evaluate("async () => { const d = await navigator.storage.getDirectory(); for (;;) { for await (const [n] of d.entries()) if (/^lib.*\\.tmp$/.test(n)) return; await new Promise(ok => setTimeout(ok, 10)); } }")
            pg.reload(); boot(); pg.evaluate("LIB.call('list')")
            pg.evaluate("async () => { const d = await navigator.storage.getDirectory(); for (let t = 0; t < 400; t++) { let any = false; for await (const [n] of d.entries()) if (/^lib[a-z0-9]+\\./.test(n)) any = true; if (!any) return; await new Promise(ok => setTimeout(ok, 50)); } }")
            assert not LEFT(), LEFT()
        step("an import interrupted by a reload leaves no lib* file in the OPFS root after the next load", interrupted)
        def quota_full():
            cdp = ctx.new_cdp_session(pg); size = pg.evaluate(BIG, [8000])
            cdp.send("Storage.overrideQuotaForOrigin", {"origin": URL.rstrip("/"), "quotaSize": 1 << 20})
            try:
                got = pg.evaluate("async () => LIB.call('add', { file: window.__big }).then(() => 'ok', e => e.key)")
                free = pg.evaluate("navigator.storage.estimate().then(s => s.quota - s.usage)")
            finally:
                cdp.send("Storage.overrideQuotaForOrigin", {"origin": URL.rstrip("/")})
            assert size > (1 << 20) and got == ("error.quotaWrite" if free >= size else "error.quota"), (size, got, free)
            assert not LEFT(), LEFT()
        step("storage full: the import answers error.quota (error.quotaWrite when the browser claims room) and leaves an empty root", quota_full)
        step("no page errors", lambda: [(_ for _ in ()).throw(AssertionError(str(errs[:3]))) for _ in [0] if errs])
        b.close()
finally:
    srv.terminate()
