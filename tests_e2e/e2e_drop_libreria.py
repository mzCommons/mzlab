"""A spectral library dropped anywhere in the window goes to the libraries (notice «Library: loading…» then «Library loaded»), found by content; a mixed drop sends the data file to the data list."""
# covers: mzlab/web/drop-unico, mzlab/web/drop-biblioteca, mzlab/web/libreria-corpo
import sys, os, base64; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import pathlib
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds, numpy as np
D = pathlib.Path(__file__).resolve().parent / "shots" / "drop_libreria_tmp"; D.mkdir(parents=True, exist_ok=True)
SRC = D / "Mixed_1.mzML"; ds.full_scan(SRC, 5, np.random.default_rng(4))
B64 = base64.b64encode(SRC.read_bytes()).decode()
MSP = "Name: Invented A\nPrecursorMZ: 301.1\nIon_mode: Positive\nNum Peaks: 3\n100.1\t999\n150.2\t500\n200.3\t100\n\nName: Invented B\nPrecursorMZ: 402.2\nIon_mode: Positive\nNum Peaks: 2\n90.5\t999\n180.6\t200\n"
# the same library with a name that says nothing: it is known by its content
TXT = MSP.replace("Invented", "Other")
DROP = """async ([items]) => {
    const dt = new DataTransfer();
    for (const [n, text, b64] of items) dt.items.add(new File([b64 ? Uint8Array.from(atob(b64), c => c.charCodeAt(0)) : text], n));
    window.__toasts = []; if (!window.__t0) { window.__t0 = window.toast; window.toast = (...a) => { window.__toasts.push(String(a[0])); return window.__t0(...a); }; }
    const ev = t => new DragEvent(t, { dataTransfer: dt, bubbles: true, cancelable: true, clientX: 300, clientY: 300 });
    document.body.dispatchEvent(ev('dragenter')); document.body.dispatchEvent(ev('dragover')); document.body.dispatchEvent(ev('drop'));
}"""
TARGET = """async ([text]) => {
    const dt = new DataTransfer(); dt.items.add(new File([text], "Target.msp"));
    window.__toasts = [];
    const ev = t => new DragEvent(t, { dataTransfer: dt, bubbles: true, cancelable: true });
    const el = document.getElementById("dfiles"); el.dispatchEvent(ev("dragover")); el.dispatchEvent(ev("drop"));
}"""
NAMES = "LIB.call('list').then(r => [...(r.voci || []).map(v => v.nome), ...r.libs.map(l => l.file || l.name)])"
steps = []
def step(n, f):
    try: f(); steps.append((n, "ok"))
    except Exception as e: steps.append((n, "FAIL " + " ".join(str(e).split("\n")[:6])[:400]))
r = Run(port=8967, wd="/tmp/wd_drop_libreria")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1300, "height": 900})
        pg.wait_for_selector("#drop", timeout=60000)
        wait_for_js(pg, "typeof setView === 'function' && typeof upload === 'function' && !!window.LIB")
        def only_lib():
            # Firefox asks the person whether the storage may be kept: the question stays open here, and the library must not wait for the answer
            pg.evaluate("() => { navigator.storage.persisted = () => Promise.resolve(false); navigator.storage.persist = () => new Promise(() => {}); }")
            pg.evaluate(DROP, [[["Invented_lib.msp", MSP, None]]])
            wait_for_js(pg, "window.__toasts.some(m => /Library loaded/.test(m))", 60000)
            t = pg.evaluate("window.__toasts")
            assert any("Library: loading" in m for m in t) and t.index(next(m for m in t if "Library: loading" in m)) < t.index(next(m for m in t if "Library loaded" in m)), t
            assert not any("Not data files" in m for m in t), t
            assert any("Invented_lib" in n for n in pg.evaluate(NAMES)), pg.evaluate(NAMES)
        step("an MSP dropped on the page is imported into the libraries with the two notices", only_lib)
        def by_content():
            pg.evaluate(DROP, [[["notes.txt", TXT, None]]])
            wait_for_js(pg, "window.__toasts.some(m => /Library loaded/.test(m))", 60000)
            assert any("notes" in n for n in pg.evaluate(NAMES)), pg.evaluate(NAMES)
        step("a .txt that holds an MSP library is known by its content", by_content)
        def mixed():
            pg.evaluate(DROP, [[["Second.msp", MSP, None], ["Mixed_1.mzML", None, B64]]])
            wait_for_js(pg, "ST.files.some(f => f.name === 'Mixed_1.mzML')", 90000)
            wait_for_js(pg, "window.__toasts.some(m => /Library loaded/.test(m))", 60000)
            assert any("Second" in n for n in pg.evaluate(NAMES)), pg.evaluate(NAMES)
        step("a mixed drop: the data file in the data list, the library in the libraries", mixed)
        def on_target():
            # the data list is a drop target of its own: a library released there goes to the libraries too
            pg.evaluate(TARGET, [MSP])
            wait_for_js(pg, "window.__toasts.some(m => /Library loaded/.test(m))", 60000)
            assert any("Target" in n for n in pg.evaluate(NAMES)), pg.evaluate(NAMES)
        step("a library released on the data list goes to the libraries", on_target)
        def graph_stays():
            # a saved fragmentation graph has a «peaks» key too but is not a library
            g = '{"schema":"msn-graph/1","spectra":[{"peaks":[[100.1,5]]}]}'
            assert pg.evaluate("async t => await DROPLIB.isLibrary(new File([t], 'g.json'))", g) is False
            assert pg.evaluate("async t => await DROPLIB.isLibrary(new File([t], 'g.json'))", '[{"name":"x","peaks_json":"[[1,2]]"}]') is True
        def mzlib_page_drop():
            # a package is a library by its name: a broken one says so and adds nothing; a good one is loaded
            assert pg.evaluate("async () => await DROPLIB.isLibrary(new File(['x'], 'a.mzlib'))") is True
            pg.evaluate(DROP, [[["Broken.mzlib", "this is not a library at all", None]]])
            wait_for_js(pg, "window.__toasts.some(m => /Broken\\.mzlib/.test(m))", 60000)
            t = pg.evaluate("window.__toasts"); assert any("damaged" in m.lower() for m in t) and not any("Library loaded" in m for m in t), t
            assert not any("Broken" in n for n in pg.evaluate(NAMES)), pg.evaluate(NAMES)
            b64 = pg.evaluate("""async () => { const d = await (await (await navigator.storage.getDirectory()).getDirectoryHandle("librerie")).getDirectoryHandle(".mzlab");
                const f = await (await d.getFileHandle("Invented_lib.msp.mzlib")).getFile(), u = new Uint8Array(await f.arrayBuffer()); let s = ""; for (let i = 0; i < u.length; i += 8192) s += String.fromCharCode(...u.subarray(i, i + 8192)); return btoa(s); }""")
            pg.evaluate(DROP, [[["Packed.mzlib", None, b64]]])
            wait_for_js(pg, "window.__toasts.some(m => /Library loaded/.test(m))", 60000)
            assert any("Packed" in n for n in pg.evaluate(NAMES)), pg.evaluate(NAMES)
            # a broken package with the name of the loaded one (junk, or one flipped byte inside the blocks) replaces nothing: the library stays and a notice says so
            raw = bytearray(base64.b64decode(b64)); raw[len(raw) // 2] ^= 0xFF
            for junk in (("Packed.mzlib", "this is not a library at all", None), ("Packed.mzlib", None, base64.b64encode(bytes(raw)).decode())):
                pg.evaluate(DROP, [[list(junk)]])
                wait_for_js(pg, "window.__toasts.some(m => /Packed\\.mzlib/.test(m))", 60000)
                t = pg.evaluate("window.__toasts"); assert any("damaged" in m.lower() for m in t) and not any("Library loaded" in m for m in t), t
                assert any("Packed" in n for n in pg.evaluate(NAMES)), pg.evaluate(NAMES)
                # one loaded (searchable) entry with its spectra: a damaged one is left out of `libs`, so an empty list must fail
                assert pg.evaluate("LIB.call('list').then(r => { const a = r.libs.filter(l => /Packed/.test(l.file || l.name)); return a.length === 1 && a[0].n > 0; })"), "the loaded library was replaced"
        step("a .mzlib dropped on the page: a broken one fails with a notice, a good one is loaded", mzlib_page_drop)
        step("an msn-graph JSON is not taken for a library, a peaks_json library is", graph_stays)
finally:
    r.close()
bad = [s for s in steps if s[1] != "ok"]
for s in steps: print(s)
sys.exit(1 if bad else 0)
