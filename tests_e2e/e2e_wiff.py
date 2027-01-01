"""SCIEX .wiff + .wiff.scan dropped in the start page, on the built site with the Rust engine and WITHOUT Pyodide: the pair is matched by name
(also when its two files come in different loadings), a .wiff alone gets a notice, a .wiff with several samples gives one file per sample (read as they are, no mzML is made), the samples are
listed (with the button to save their mzML on request), are recognised as Full Scan / MS2 / MRM and Pyodide is never requested. Synthetic pairs of tools/wiff_riferimento.py and tools/wiff_grande.py (no laboratory data).
Needs the site and the .wasm: python tools/build_site.py; the .wasm is built here when cargo and wasm-bindgen exist (the CI builds it in site/static/wasm)."""
# covers: mzlab/web/rust-nativo, mzlab/web/nativo, mzlab/web/rust-, tools/wiff_riferimento.py, crates/
import hashlib, shutil, subprocess, sys, tempfile, time
from pathlib import Path
from playwright.sync_api import sync_playwright
from lib import diag, ROOT, PICK_AUTO, Steps

from lib import free_port; PORT = free_port()
PICK_ALL = PICK_AUTO.replace("b.dataset.auto='1';", "b.dataset.auto='1';document.querySelectorAll('#wiffchoose tbody input:not(:checked)').forEach(c=>c.click());")      # the empty and refused samples are unticked by default: these tests tick them, as a user who wants them would
errs = []
step = Steps(show=True)

wasm = ROOT / "site" / "static" / "wasm" / "mzlab_wasm.js"
if not (ROOT / "site" / "index.html").exists():
    print("  ", ("site", "FAIL site/ not built: python tools/build_site.py")); sys.exit(0)
if not wasm.exists():
    if shutil.which("cargo") and shutil.which("wasm-bindgen"):
        subprocess.run(["cargo", "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-wasm", "--config", 'target.wasm32-unknown-unknown.rustflags=["-C","target-feature=+simd128"]'], cwd=ROOT, check=True)
        subprocess.run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", str(wasm.parent), "target/wasm32-unknown-unknown/release/mzlab_wasm.wasm"], cwd=ROOT, check=True)
    else:
        print("  ", ("wasm", "FAIL site/static/wasm missing and no cargo + wasm-bindgen to build it")); sys.exit(0)

D = Path(tempfile.mkdtemp(prefix="wiff_e2e_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_riferimento.py"), str(D)], check=True, capture_output=True)
subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_grande.py"), str(D / "parts"), "--name", "parts", "--samples", "3", "--scans", "40", "--points", "50"], check=True, capture_output=True)
srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(ROOT / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(1)
JSON = """async u => { const r = await fetch(u); return { status: r.status, eng: r.headers.get("X-Engine"), j: await r.json() }; }"""
def pyodide(reqs): return [u for u in reqs if "/pyodide/" in u or u.endswith("mzlab.zip")]
def names(pg): return pg.evaluate("Array.from(document.querySelectorAll('#flist tr:not(.grp)')).slice(1).map(tr=>tr.children[1].textContent.trim().split(' ')[0])")
def shown(pg, n): pg.wait_for_function(f"document.querySelectorAll('#flist input[data-k=use]').length >= {n}", timeout=120000)

try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=__import__("os").environ.get("MZLAB_CHROMIUM") or None)
        c = b.new_context(viewport={"width": 1500, "height": 1800}); c.set_default_timeout(120000); reqs = []
        c.on("request", lambda r: reqs.append(r.url)); pg = c.new_page()
        pg.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")      # Tabui exists only in the administrator mode
        pg.goto(f"http://127.0.0.1:{PORT}/")
        pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.MZLAB_LR !== undefined && !!document.getElementById('pick').onchange", timeout=60000)
        def alone():
            pg.set_input_files("#pick", [str(D / "one.wiff")])
            pg.wait_for_function("document.querySelector('#unopen') && !document.querySelector('#unopen').hidden", timeout=60000)
            t = pg.inner_text("#unopen")
            assert "one.wiff" in t and ".wiff.scan" in t, t
            assert pg.locator("#flist input[data-k=use]").count() == 0
        step("a .wiff alone gets a notice and nothing is loaded", alone)
        def late_scan():
            pg.set_input_files("#pick", [str(D / "one.wiff.scan")])
            shown(pg, 1)
            assert names(pg) == ["one"], names(pg)
        step("its .wiff.scan arrives in another loading: the pair is converted into one.mzML", late_scan)
        def twins():                                     # loose files of two folders with one name: no folder pairs them, neither pair is opened
            for d in ("a", "b"):
                (D / d).mkdir(exist_ok=True)
                for x in ("wiff", "wiff.scan"): shutil.copy(D / f"one.{x}", D / d / f"twin.{x}")
            pg.set_input_files("#pick", [str(D / d / f"twin.{x}") for d in ("a", "b") for x in ("wiff", "wiff.scan")])
            pg.wait_for_function("document.querySelector('#unopen') && !document.querySelector('#unopen').hidden && document.querySelector('#unopen').innerText.includes('twin.wiff')", timeout=60000)
            assert ".wiff.scan" in pg.inner_text("#unopen"), pg.inner_text("#unopen")
            assert names(pg) == ["one"], names(pg)
        step("two same-named pairs without folders in one pick: an error, neither is opened", twins)
        def several():
            pg.evaluate("window.__rows = new Set(); new MutationObserver(() => document.querySelectorAll('#fl-up [aria-busy=true]').forEach(r => window.__rows.add(r.dataset.up))).observe(document.getElementById('flst'), { childList: true, subtree: true })")
            pg.set_input_files("#pick", [str(D / "two.wiff.scan"), str(D / "two.wiff"), str(D / "serie.wiff"), str(D / "serie.wiff.scan")])
            shown(pg, 4)
            assert sorted(names(pg)) == ["one", "serie", "two_s1", "two_s2"], names(pg)
        step("a .wiff with two samples gives one mzML per sample (either order of the files)", several)
        def rows_while_converting():                     # each pair is in the list as soon as it is paired, then each sample, until its mzML is in the list
            seen = set(pg.evaluate("Array.from(window.__rows)"))
            assert {"two.wiff", "serie.wiff"} <= seen, (seen, diag(pg))
            # the last row leaves its busy state a moment after its mzML is listed (the engine may still be answering the first requests of the opened files)
            try: pg.wait_for_function("!document.querySelector('#fl-up [aria-busy=true]') && CONVROWS.running().length === 0", timeout=30000)
            except Exception: raise AssertionError(diag(pg))
        step("the pairs and the samples are listed (in conversion) before their mzML is ready", rows_while_converting)
        def rows_progress():                             # the bar of a row moves without drawing the list again
            pg.evaluate("CONVROWS.add('x_s1.mzML', 'wait'); CONVROWS.add('x_s2.mzML', 'wait'); CONVROWS.set('x_s1.mzML', 'run', 0)")
            try:
                pg.evaluate("CONVROWS.set('x_s1.mzML', 'run', 40)")
                # the bars are repainted at most every 100 ms (CONVROWS.queue), so the new value is polled for, not read at once
                pg.wait_for_function("""() => { const c = document.querySelector("#fl-up [data-up='x_s1.mzML']"), b = c && c.querySelector('[role=progressbar]'), t = c && c.querySelector('[data-uptxt]');
                    return !!b && b.getAttribute('aria-valuenow') === '40' && !!t && c.textContent.includes('40'); }""", timeout=10000)
                assert pg.evaluate("document.querySelector(\"#fl-up [data-up='x_s2.mzML'] [data-uptxt]\").textContent").strip() != ""
            finally:                                     # also when a check fails: a row left behind would break the steps after this one
                pg.evaluate("CONVROWS.drop('x_s1.mzML'); CONVROWS.drop('x_s2.mzML')")
            assert pg.locator("#fl-up [aria-busy=true]").count() == 0
        step("a row of the list shows its state and a bar that moves", rows_progress)
        def downloads():
            assert pg.locator("#flist [data-dl]").count() == 4 and pg.locator("#dlall").count() == 1
        step("the converted mzML can be saved", downloads)
        def kinds():
            st = pg.evaluate(JSON, "api/state")["j"]
            f = {x["name"]: x for x in st["files"]}
            assert set(f) == {"one.mzML", "serie.mzML", "two_s1.mzML", "two_s2.mzML"}, list(f)
            groups = pg.evaluate("Array.from(document.querySelectorAll('#flist tr[data-grp]')).map(tr=>tr.dataset.grp)")
            assert any(g.endswith(":mrm") for g in groups) and any(g.endswith(":full") for g in groups), (groups, st["files"][0])
        step("the experiment type is recognised (Full Scan and MRM rows)", kinds)
        def listed_without_python():
            assert not pyodide(reqs), pyodide(reqs)[:3]
        step("conversion and list: Pyodide was not requested", listed_without_python)
        def opens():
            for n in ("one", "two_s1", "two_s2"):        # tiny files and MRM chromatograms are not what this test shows
                pg.evaluate("n => Array.from(document.querySelectorAll('#flist tr:not(.grp)')).find(tr => tr.children[1].textContent.trim().startsWith(n)).querySelector('input[data-k=use]').click()", n)
            pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
            k = pg.evaluate("E.files.find(f => !f.gone && f.file === 'serie.mzML').k")      # the one left open, whatever its place in the session
            tic = pg.evaluate(JSON, f"api/chrom?k={k}&level=1")["j"]
            assert len(tic["rt"]) == 80 and max(tic["y"]) > 10 * min(tic["y"]), tic["rt"][:3]
            # an unticked open file is removed with «Undo»: the engine keeps it until the undo expires, the list shows only the one left
            shown_ = pg.evaluate("E.files.filter(f => !f.gone).map(f => f.file)")
            assert shown_ == ["serie.mzML"], shown_
        step("the files open as a session with their chromatograms", opens)
        def lonely():
            pg.set_input_files("#pick", [str(D / "lonely.wiff")])
            pg.wait_for_function("document.querySelector('#unopen') && document.querySelector('#unopen').innerText.includes('lonely')", timeout=60000)
        step("a second .wiff without scan gets its own notice", lonely)
        def nopy():
            assert not pyodide(reqs), (pyodide(reqs)[:3], pg.evaluate("window.MZLAB_LR_MISS || []"), pg.evaluate("window.MZLAB_LR_ERR || null"))
            assert not errs, errs
        step("opening the Full Scan series without Pyodide, and no page error", nopy)
        def product_spectrum():                          # product-ion files: sample 2 holds two precursors (229.1, 305.0) in interleaved cycles, sample 1 only 305.0; the panel of 229.1 is drawn on either, also when its window holds only scans of the other precursor
            c2 = b.new_context(viewport={"width": 1500, "height": 1800}); c2.set_default_timeout(120000); pg = c2.new_page()          # a clean session of its own
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
            pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")      # Tabui exists only in the administrator mode
            pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.MZLAB_LR !== undefined && !!document.getElementById('pick').onchange", timeout=60000)
            pg.set_input_files("#pick", [str(D / "prodotto.wiff"), str(D / "prodotto.wiff.scan")])
            pg.wait_for_function("Array.from(document.querySelectorAll('#flist tr:not(.grp)')).filter(tr => /^prodotto/.test(tr.children[1].textContent.trim())).length === 2", timeout=120000)
            pg.click("#opbtn"); pg.wait_for_function("E.files.length === 2 && E.pending.length === 0 && E.panels.some(q => q.type === 'spec')", timeout=120000); pg.wait_for_timeout(1500)
            for prec, r0, r1 in ((229.1, 3.7, 3.702), (305, 3.7, 3.702), ("305", 1.0, 1.001), (229.1, 6.0, 6.001)):          # narrow windows, most of them without a scan of the precursor
                pg.evaluate("""([prec, r0, r1]) => { const p = E.panels.find(q => q.type === 'spec'); p._a = null; p.all = false; p.link = null; E.browse = false; p.k = E.files.findIndex(f => /_s2/.test(f.label));
                  p.level = 2; p.prec = prec; p.r0 = r0; p.r1 = r1; drawSoon(p); }""", [prec, r0, r1])
                pg.wait_for_function("(() => { const p = E.panels.find(q => q.type === 'spec'); return !!(p && p._a && p._a.lbls); })()", timeout=60000)
            assert not errs, errs
            c2.close()
        step("the product-ion spectrum of a precursor is drawn for a file with two precursors and for a file with another one", product_spectrum)
        def empty_injection():                           # an injection in the sample table that acquired nothing (no Idx): listed as an empty sample under its number, as `mzlab-cli file convert` writes gaps-2.mzML
            c5 = b.new_context(viewport={"width": 1500, "height": 1800}, pick_dialog=True); c5.set_default_timeout(120000); pg = c5.new_page()
            pg.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
            pg.add_init_script(PICK_ALL); pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
            pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.MZLAB_LR !== undefined && !!document.getElementById('pick').onchange", timeout=60000)
            pg.set_input_files("#pick", [str(D / "gaps.wiff"), str(D / "gaps.wiff.scan")])
            got = "ST.files.map(f => [f.name, f.kind || ''])"
            try: pg.wait_for_function("ST.files.length === 3 && ST.files.every(f => f.kind) && UPBUSY === 0", timeout=60000)
            except Exception: raise AssertionError(pg.evaluate(got))
            assert sorted(pg.evaluate(got)) == [["gaps_s1.mzML", "full"], ["gaps_s2.mzML", "empty"], ["gaps_s3.mzML", "full"]], pg.evaluate(got)
            assert not errs, errs
            c5.close()
        step("an injection that acquired nothing is listed as an empty sample under its own number", empty_injection)
        def refused_sample():                            # one pair: a sample read, one that acquired nothing, one the engine refuses (a scan type no reader reads): the refused one is told with its reason, never as an empty injection (H6-15)
            c7 = b.new_context(viewport={"width": 1500, "height": 1800}, pick_dialog=True); c7.set_default_timeout(120000); pg = c7.new_page()
            pg.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
            pg.add_init_script(PICK_ALL); pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
            pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.MZLAB_LR !== undefined && !!document.getElementById('pick').onchange", timeout=60000)
            pg.set_input_files("#pick", [str(D / "rifiutato.wiff"), str(D / "rifiutato.wiff.scan")])
            told = r"Array.from(document.querySelectorAll('.fi')).filter(e => /rifiutato_s3/.test(e.innerText) && /(code|codice) 14\b/.test(e.innerText)).length"
            got = "[ST.files.map(f => [f.name, f.kind || '']), Array.from(document.querySelectorAll('.fi')).map(e => e.innerText.slice(0, 200))]"
            try: pg.wait_for_function(told + " > 0 && UPBUSY === 0", timeout=60000)
            except Exception: raise AssertionError(pg.evaluate(got))
            assert sorted(pg.evaluate(got)[0]) == [["rifiutato_s1.mzML", "full"], ["rifiutato_s2.mzML", "empty"]], pg.evaluate(got)
            assert not errs, errs
            c7.close()
        step("a sample the engine refuses is told with its reason, apart from the empty injection of the same pair", refused_sample)
        def source_sha1():                               # each sample is copied with its own byte ranges (zeros elsewhere): the mzML still lists the SHA-1 of the user's files, as the CLI writes them
            c9 = b.new_context(viewport={"width": 1500, "height": 1800}, pick_dialog=True); c9.set_default_timeout(120000); pg = c9.new_page()
            pg.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
            pg.add_init_script(PICK_ALL); pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
            pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.MZLAB_LR !== undefined && !!document.getElementById('pick').onchange", timeout=60000)
            pair = [D / "parts" / "parts.wiff", D / "parts" / "parts.wiff.scan"]
            pg.set_input_files("#pick", [str(x) for x in pair])
            pg.wait_for_function("ST.files.length === 3 && ST.files.every(f => f.kind) && UPBUSY === 0", timeout=60000)
            got = pg.evaluate("""async () => { const rb = window.MZLAB_RUST, out = []; for (const n of rb.nativeNames()) { const t = await (await rb.nativeToMzml(n, 0, null, new AbortController().signal, "standard")).text();
                out.push(Array.from(t.matchAll(/name="SHA-1" value="([0-9a-f]{40})"/g), m => m[1])); } return out; }""")
            want = [hashlib.sha1(x.read_bytes()).hexdigest() for x in pair]
            assert got == [want] * 3, (got, want)
            assert not errs, errs
            c9.close()
        step("the mzML of a sample copied in part lists the SHA-1 of the user's files", source_sha1)
        def worker_lost():                               # the engine's worker is lost while it lists the samples of a pair: the row names the .wiff and says the engine stopped, never «type not accepted» with a bare {name}
            c8 = b.new_context(viewport={"width": 1500, "height": 1800}); c8.set_default_timeout(120000); pg = c8.new_page()
            pg.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
            pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.MZLAB_LR !== undefined && !!document.getElementById('pick').onchange && !!window.MZLAB_RUST && !!window.MZLAB_RUST.nativeSamples", timeout=60000)
            pg.evaluate("""async () => { const { makeNativo } = await import('./static/rust-nativo-pagina.js'), rb = window.MZLAB_RUST;
              rb.nativeSamples = makeNativo({ rpc: async () => ({ dead: true }), base: n => n, current: () => null, abort: () => {} }).nativeSamples; }""")
            pg.set_input_files("#pick", [str(D / "one.wiff"), str(D / "one.wiff.scan")])
            told = r"Array.from(document.querySelectorAll('.fi, #unopen')).map(e => e.innerText).filter(t => /one\.wiff/.test(t) && /engine stopped/.test(t))"
            got = "Array.from(document.querySelectorAll('.fi, #unopen')).map(e => e.innerText.slice(0, 300))"
            try: pg.wait_for_function(told + ".length > 0 && UPBUSY === 0", timeout=60000)
            except Exception: raise AssertionError(pg.evaluate(got))
            t = " ".join(pg.evaluate(told))
            assert "{" not in t and not __import__("re").search("not accepted|non accettato", t), t
            assert pg.evaluate("ST.files.length") == 0, pg.evaluate("ST.files.map(f => f.name)")
            assert not errs, errs
            c8.close()
        step("a worker lost while a pair is listed: the row names the .wiff and says the engine stopped", worker_lost)
        def variant():                                  # a QTRAP 5500 file (survey, EPI, precursor-ion and neutral-loss experiments, two block versions): the engine reads it through the sciex module, as it is (no mzML in OPFS)
            if not (ROOT / "site" / "static" / "wasm-lettori" / "manifest.json").exists():
                print("   (variante: skipped, build the modules: tools/build_lettori_wasm.sh site/static)"); return
            c3 = b.new_context(viewport={"width": 1500, "height": 1800}); c3.set_default_timeout(120000); asked = []; c3.on("request", lambda r: asked.append(r.url)); pg = c3.new_page()
            pg.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
            pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")      # Tabui exists only in the administrator mode
            pg.add_init_script("window.MZLAB_TRACE = [];")      # the requests the page makes, with their timing: said by the message of a red run
            pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.MZLAB_LR !== undefined && !!document.getElementById('pick').onchange", timeout=60000)
            pg.set_input_files("#pick", [str(D / "variante.wiff"), str(D / "variante.wiff.scan")])
            shown(pg, 1)
            assert names(pg) == ["variante"], names(pg)
            assert any("wasm-lettori/sciex" in u for u in asked), "the sciex module was not requested"
            assert pg.evaluate("async () => (await window.MZLAB_RUST_READY).isNative('variante.mzML')"), "the variant pair is not read as it is"
            opfs = pg.evaluate("""async () => { const out = {}; const walk = async (h, p) => { for await (const [n, c] of h.entries()) { if (c.kind === 'file') out[p + n] = (await c.getFile()).size; else await walk(c, p + n + '/'); } };
              await walk(await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab'), ''); return out; }""")
            print(f"   variante OPFS: {sum(opfs.values())} B in {len(opfs)} files; pair {sum((D / n).stat().st_size for n in ('variante.wiff', 'variante.wiff.scan'))} B")
            assert not [k for k in opfs if k.startswith("conv/")] and not [k for k, v in opfs.items() if k.startswith("files/") and not k.startswith("files/nat~") and v > 4096], opfs
            miss = pg.evaluate("window.MZLAB_LR_MISS || []")
            assert not pyodide(asked) and not miss, (miss, pg.evaluate("(window.MZLAB_TRACE || []).slice(-40)"), pg.evaluate("window.MZLAB_LR_ERR || null"), diag(pg))
            assert not errs, errs
            c3.close()
        step("a .wiff of another instrument (QTRAP 5500) is read as it is through the sciex module, no mzML in OPFS", variant)
        def rejected_named():                            # a pair the engine and the module both refuse (a scan type no reader reads): the error is told under the dropped .wiff, not under the «tof.mzML» that stood for it
            if not (ROOT / "site" / "static" / "wasm-lettori" / "manifest.json").exists():
                print("   (rejected: skipped, build the modules: tools/build_lettori_wasm.sh site/static)"); return
            c6 = b.new_context(viewport={"width": 1500, "height": 1800}); c6.set_default_timeout(120000); pg = c6.new_page()
            pg.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
            pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.MZLAB_LR !== undefined && !!document.getElementById('pick').onchange", timeout=60000)
            pg.set_input_files("#pick", [str(D / "tdf.wiff"), str(D / "tdf.wiff.scan")])
            pg.wait_for_function(r"document.querySelector('#unopen') && /(code|codice) 14\b/.test(document.querySelector('#unopen').innerText)", timeout=120000)   # the page speaks Italian or English
            told = pg.evaluate("document.querySelector('#unopen').innerText")
            assert "tdf.wiff" in told and "tdf.mzML" not in told, told
            assert not errs, errs
            c6.close()
        step("a pair the module refuses is named by its .wiff in the notice", rejected_named)
        def download_is_convert():                       # «Download .mzML» of a sample the engine reads: written by the sciex module as `mzlab-cli file convert` writes it (indexed, TIC and BPC of the Full Scan and of the EPI experiment)
            if not (ROOT / "site" / "static" / "wasm-lettori" / "manifest.json").exists():
                print("   (download: skipped, build the modules: tools/build_lettori_wasm.sh site/static)"); return
            c4 = b.new_context(viewport={"width": 1500, "height": 1800}, accept_downloads=True); c4.set_default_timeout(120000); pg = c4.new_page()
            pg.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
            pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.MZLAB_LR !== undefined && !!document.getElementById('pick').onchange", timeout=60000)
            pg.set_input_files("#pick", [str(D / "one.wiff"), str(D / "one.wiff.scan")])
            shown(pg, 1)
            with pg.expect_download(timeout=120000) as d:
                pg.evaluate("CONV.download('one.mzML')")
            t = Path(d.value.path()).read_text(encoding="utf-8")
            assert t.rstrip().endswith("</indexedmzML>") and 'id="BPC"' in t, (t[:300], t[-300:])
            assert not errs, errs
            c4.close()
        step("«Download .mzML» of a .wiff sample is the file of mzlab-cli file convert (sciex module)", download_is_convert)
        b.close()
finally:
    srv.terminate()
    shutil.rmtree(D, ignore_errors=True)
