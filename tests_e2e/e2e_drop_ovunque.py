"""Files dragged over the window from any view: a window-wide overlay says they can be released, the drop opens them in the Data view; a file of another type gets a clear message instead."""
# covers: mzlab/web/drop-ovunque.js
import sys, os, base64; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import pathlib
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds, numpy as np
D = pathlib.Path(__file__).resolve().parent / "shots" / "drop_ovunque_tmp"; D.mkdir(parents=True, exist_ok=True)
SRC = D / "Drop_all_1.mzML"; ds.full_scan(SRC, 5, np.random.default_rng(3))
B64 = base64.b64encode(SRC.read_bytes()).decode()
FAKE = "const mk = (n, b) => { const dt = new DataTransfer(); dt.items.add(new File([b ? Uint8Array.from(atob(b), c => c.charCodeAt(0)) : 'x'], n)); return dt; };"
JS = FAKE + """async ([name, b64, kind, view]) => {
    const dt = mk(name, b64), ev = t => new DragEvent(t, { dataTransfer: dt, bubbles: true, cancelable: true, clientX: 300, clientY: 300 });
    const el = document.querySelector(view) || document.body;
    el.dispatchEvent(ev('dragenter')); for (let i = 0; i < 3; i++) { el.dispatchEvent(ev('dragover')); await new Promise(r => setTimeout(r, 120)); }
    const on = !document.getElementById('drop-all').hidden, txt = document.getElementById('drop-all').textContent;
    const icon = getComputedStyle(document.getElementById('drop-all'), '::before').maskImage !== 'none';
    if (kind === 'leave') { window.dispatchEvent(new DragEvent('dragleave', { dataTransfer: dt, relatedTarget: null })); }
    else if (kind === 'cancel') window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    else el.dispatchEvent(ev('drop'));
    return { on, txt, icon, after: !document.getElementById('drop-all').hidden };
}"""
step = steps = Steps()
r = Run(port=8966, wd="/tmp/wd_drop_ovunque")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1300, "height": 900})
        pg.wait_for_selector("#drop", timeout=60000)
        wait_for_js(pg, "typeof setView === 'function' && typeof upload === 'function'")
        def layout():
            # Separate controls inside one surface, Open folder and Open link side by side in its middle. The file picker also covers the space around Open folder.
            assert pg.locator("#dropwrap").evaluate("el => getComputedStyle(el).borderTopStyle") == "none"
            for w, h in ((1280, 800), (1024, 768), (768, 1024)):
                pg.set_viewport_size({"width": w, "height": h})
                frames(pg, 3)
                g = pg.evaluate("""() => { const d = document.querySelector('#drop').getBoundingClientRect(), b = document.querySelector('#cartpick').getBoundingClientRect();
                    const w = document.querySelector('#dropwrap').getBoundingClientRect(), l = document.querySelector('#linkpick').getBoundingClientRect();
                    const full = [w.left + 12, w.right - 12].every(x => [w.top + 12, w.bottom - 12].every(y =>
                        document.elementFromPoint(x, y)?.closest('#drop')));
                    const folder = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2)?.closest('#cartpick');
                    return { inside: b.top >= w.top && b.bottom <= w.bottom && b.left >= w.left && b.right <= w.right, centered: Math.abs((b.left + l.right) / 2 - w.left - w.width / 2) < 1 && b.top === l.top, full: full && !!folder && d.bottom <= b.top, nested: !!document.querySelector('#drop #cartpick'), over: document.documentElement.scrollWidth > innerWidth } }""")
                assert g["inside"] and g["centered"] and g["full"] and not g["nested"] and not g["over"], (w, g)
            pg.set_viewport_size({"width": 820, "height": 1180})
            pg.wait_for_selector("#sb-panel-file #demo")
            assert pg.is_visible("#drop") and not pg.is_visible("#np-method")
            with pg.expect_file_chooser() as add:
                pg.click("#addf")
            add.value.set_files([])
            pg.set_viewport_size({"width": 1300, "height": 900})
            with pg.expect_file_chooser() as picker:
                box = pg.locator("#dropwrap").bounding_box()
                pg.mouse.click(box["x"] + 12, box["y"] + 12)
            assert picker.value.is_multiple()
            picker.value.set_files([])
            pg.focus("#drop"); pg.keyboard.press("Tab")
            assert pg.evaluate("document.activeElement.id") == "cartpick"
            # Exercise the real folder button with the directory-input fallback.
            native_picker = pg.evaluate_handle("() => window.showDirectoryPicker")
            pg.evaluate("delete window.showDirectoryPicker")
            try:
                with pg.expect_file_chooser() as folder:
                    pg.click("#cartpick")
                assert folder.value.element.get_attribute("id") == "pickdir"
            finally:
                pg.evaluate("picker => { if (picker) window.showDirectoryPicker = picker; }", native_picker)
                native_picker.dispose()
        step("Open folder is inside the drop frame below the formats, full drop target, keyboard order drop then folder", layout)
        def long_name():
            assert pg.evaluate("ST.files.length") == 0
            name = "Long_" + "x" * 178 + ".mzML"
            pg.evaluate("name => upload([new File(['not a spectrum file'], name)], 'data')", name)
            wait_for_js(pg, f"document.body.textContent.includes('{name}')", 90000)
            for w, h in ((820, 1180), (1440, 900)):
                pg.set_viewport_size({"width": w, "height": h}); frames(pg, 3)
                assert pg.evaluate("document.documentElement.scrollWidth <= innerWidth"), (w, pg.evaluate("document.documentElement.scrollWidth"))
            pg.click("#unopen [data-a=close]")
            pg.set_viewport_size({"width": 1300, "height": 900})
        step("a long name of an unreadable file stays inside the empty screen", long_name)
        def cold():
            # Keep the overlay unresolved while the browser grants access to the data, then empty the drag store.
            pg.evaluate("setView('draw')")
            result = pg.evaluate(FAKE + """async b64 => {
                const load = window.loadScript;
                let release, requested = false;
                const gate = new Promise(resolve => { release = resolve; });
                window.loadScript = n => {
                    if (n !== 'drop-ovunque.js') return load(n);
                    requested = true;
                    return gate.then(() => load(n));
                };
                try {
                    const el = document.getElementById('nav'), dt = mk('Cold-A.mzML', b64);
                    dt.items.add(mk('Cold-B.mzML', b64).files[0]);
                    const send = type => el.dispatchEvent(new DragEvent(type, { dataTransfer: dt, bubbles: true, cancelable: true }));
                    send('dragover');
                    // Simulate the no-pack gap after window.load and before shell.js.
                    const original = window.upload;
                    let accepted;
                    try { window.upload = undefined; accepted = !send('drop'); }
                    finally { window.upload = original; }
                    dt.items.clear();
                    return [requested, accepted, !document.getElementById('drop-all')];
                } finally { window.loadScript = load; release(); }
            }""", B64)
            assert result == [True, True, True], result
            wait_for_js(pg, "S.view === 'data' && ST.files.length >= 2 && document.getElementById('drop-all')?.hidden", 90000)
            assert pg.evaluate("ST.files.map(f => f.name).sort()") == ["Cold-A.mzML", "Cold-B.mzML"]
        step("a fast first drop opens both files while the overlay script is delayed", cold)
        def local():
            result = pg.evaluate(FAKE + """b64 => {
                const el = document.getElementById('drop'), send = (type, dt) => el.dispatchEvent(new DragEvent(type, { dataTransfer: dt, bubbles: true, cancelable: true }));
                const row = new DataTransfer(); row.setData('text/plain', '0');
                const over = send('dragover', row), ignored = send('drop', row);
                const dt = mk('Local.mzML', b64), upload0 = window.upload;
                let calls = 0;
                try {
                    window.upload = (...args) => { calls++; return upload0(...args); };
                    send('dragover', dt);
                    const accepted = !send('drop', dt);
                    return [over, ignored, accepted, !el.classList.contains('over'), calls];
                } finally { window.upload = upload0; }
            }""", B64)
            assert result == [True, True, True, True, 1], result
            wait_for_js(pg, "ST.files.some(f => f.name === 'Local.mzML')", 90000)
            pg.evaluate(FAKE + """b64 => document.body.dispatchEvent(new DragEvent('drop',
                {dataTransfer: mk('Local.mzML', b64), bubbles: true, cancelable: true}))""", B64)
            wait_for_js(pg, "/already loaded/.test(document.getElementById('cartinfo').textContent)")
            pg.evaluate("OPENNOW.idle()")
            assert pg.evaluate("ST.files.map(f => f.name).sort()") == ["Cold-A.mzML", "Cold-B.mzML", "Local.mzML"]
        step("internal drags stay local, a data target imports once and a repeated drop keeps the existing rows", local)
        def folder():
            pg.evaluate(FAKE + """b64 => {
                const f = mk('Nested.mzML', b64).files[0];
                const entry = {isFile: true, name: f.name, file: ok => ok(f)};
                const root = {isDirectory: true, name: 'folder', createReader() {
                    const batch = [entry]; return {readEntries: ok => ok(batch.splice(0))};
                }};
                const items = [{kind: 'file', getAsFile: () => null, webkitGetAsEntry: () => root}];
                const ev = new Event('drop', {bubbles: true, cancelable: true});
                Object.defineProperty(ev, 'dataTransfer', {value: {files: [], items}});
                document.body.dispatchEvent(ev);
                items.length = 0;
            }""", B64)
            wait_for_js(pg, "ST.files.some(f => f.name === 'Nested.mzML')", 90000)
            assert pg.evaluate("ST.files.length") == 4
        step("a folder entry survives the end of the drag event", folder)
        def other():
            pg.evaluate("setView('draw')")
            assert pg.evaluate("S.view") == "draw"
            a = pg.evaluate(JS, ["Drop_all_1.mzML", B64, "leave", "body"])
            assert a["on"] and a["icon"] and "Release" in a["txt"], a
            assert not a["after"], "the overlay goes when the drag leaves"
            a = pg.evaluate(JS, ["Cancel.mzML", B64, "cancel", "body"])
            assert a["on"] and not a["after"], a
        step("in the Draw view a file drag shows the overlay and it goes when the drag leaves", other)
        def bad():
            a = pg.evaluate(JS, ["notes.txt", None, "drop", "body"])
            assert a["on"] and pg.evaluate("S.view") == "draw", a
            assert pg.locator("#drop-all").evaluate("el => getComputedStyle(el, '::before').content") == "none"
            assert "Not data files" in pg.inner_text("#drop-all") and pg.evaluate("ST.files.length") == 4
        step("a .txt dropped there is refused with a message, nothing opens", bad)
        def text_routes():
            routes = pg.evaluate(r"""async () => {
                const files = [new File(["Notes for the next run"], "notes.txt"),
                    new File(["Mass;Intensity\r\n1,1;5\n2;3\n3;2\n4;8\n5;1"], "peaks.TXT"),
                    new File(["Name: Synthetic\nNum Peaks: 1\n1 2"], "library.txt")];
                const names = a => a.map(f => f.name);
                const { libs, rest } = await DROPLIB.split(files, true);
                return [names(libs), names(rest), names((await DROPLIB.split(files)).rest)];
            }""")
            assert routes == [["library.txt"], ["peaks.TXT"], ["notes.txt", "peaks.TXT"]], routes
        step("global text drops keep spectra and libraries, direct targets retain diagnostic input", text_routes)
        pg.wait_for_function("() => document.getElementById('drop-all').hidden", timeout=8000)
        def good():
            pg.evaluate(JS, ["Drop_all_1.mzML", B64, "drop", "body"])
            wait_for_js(pg, "S.view === 'data' && ST.files.some(f => f.name === 'Drop_all_1.mzML')", 90000)
            assert pg.evaluate("document.getElementById('drop-all').hidden")
        step("an .mzML dropped there opens in the Data view and the overlay is gone", good)
        def nested():
            a = pg.evaluate(JS, ["Drop_all_1.mzML", B64, "leave", "#nav"])
            assert a["on"], a
        step("over the navigation bar too", nested)
        def same_everywhere():
            # With files open, the same overlay shows over the side panel, the work area and the bar, with no second effect of its own,
            # and it stays up (no flicker) while the pointer goes from one part to the other.
            r = pg.evaluate(FAKE + """async b64 => {
                const dt = mk('Another.mzML', b64), all = () => document.getElementById('drop-all');
                const ev = (t, o = {}) => new DragEvent(t, { dataTransfer: dt, bubbles: true, cancelable: true, clientX: 300, clientY: 300, ...o });
                const out = {}, sel = ['#dfiles', '#v-workspace', '#nav', 'body'];
                for (const q of sel) {
                    const el = document.querySelector(q);
                    el.dispatchEvent(ev('dragenter')); el.dispatchEvent(ev('dragover'));
                    for (let i = 0; i < 100 && !(all() && !all().hidden); i++) await new Promise(r => setTimeout(r, 50));
                    out[q] = [!all().hidden, all().textContent, !!document.querySelector('#fl-dz:not([hidden]), .ws-drop, .dz-over, #drop.over')];
                    if (q !== 'body') el.dispatchEvent(ev('dragleave', { relatedTarget: document.body }));    // no hide between two parts of the window
                }
                const a = document.querySelector('#dfiles'), b = document.querySelector('#v-workspace');
                a.dispatchEvent(ev('dragover')); a.dispatchEvent(ev('dragleave', { relatedTarget: b })); const mid = !all().hidden;
                b.dispatchEvent(ev('dragenter')); const mid2 = !all().hidden;
                window.dispatchEvent(ev('dragleave', { relatedTarget: null }));    // Safari: no relatedTarget but the pointer is inside
                const safari = !all().hidden;
                window.dispatchEvent(ev('dragleave', { relatedTarget: null, clientX: 0, clientY: 0 }));
                const gone = all().hidden;
                return { out, mid, mid2, safari, gone };
            }""", B64)
            for q, v in r["out"].items():
                assert v == [True, "Release to add the files", False], (q, v)
            assert r["mid"] and r["mid2"] and r["safari"] and r["gone"], r
        step("with files open the same overlay shows over every part of the window, with no local effect, and does not flicker between them", same_everywhere)
        def native_hint():
            # The app: no HTML drag events, the shell calls DROP.hint. The overlay stays while nothing moves (no dragover) and ends with hint(false).
            pg.evaluate("document.getElementById('drop-all').hidden = true; DROP.hint(true)")
            assert pg.evaluate("!document.getElementById('drop-all').hidden && document.getElementById('drop-all').textContent") == "Release to add the files"
            frames(pg, 60)
            assert pg.evaluate("!document.getElementById('drop-all').hidden"), "held while nothing moves"
            pg.evaluate("DROP.hint(true); DROP.hint(false)")
            assert pg.evaluate("document.getElementById('drop-all').hidden")
        step("the app's native drag events hold the same overlay (DROP.hint)", native_hint)
        pg.evaluate("document.getElementById('drop-all').hidden = true")
        def empty_and_long():
            # no readable entry: a data target says what the page says, and no row appears
            pg.set_viewport_size({"width": 820, "height": 1180})
            rows = pg.evaluate("ST.files.length")
            for target in ("#drop", "body"):
                pg.evaluate("""sel => { const ev = new Event('drop', {bubbles: true, cancelable: true});
                    Object.defineProperty(ev, 'dataTransfer', {value: {types: ['Files'], files: [], items: []}});
                    document.querySelector(sel).dispatchEvent(ev); }""", target)
                wait_for_js(pg, "!document.getElementById('drop-all').hidden && /Not data files/.test(document.getElementById('drop-all').textContent)")
                assert pg.evaluate("ST.files.length") == rows
                pg.wait_for_function("() => document.getElementById('drop-all').hidden", timeout=15000)
            pg.set_viewport_size({"width": 1300, "height": 900})
        step("an empty drop is told on a data target as on the page, and adds no row", empty_and_long)
finally:
    r.close()
bad = [s for s in steps if s[1] != "ok"]
for s in steps: print(s)
sys.exit(1 if bad else 0)
