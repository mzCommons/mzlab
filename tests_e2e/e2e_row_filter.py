"""One filter rule for the lists and tables of the page (rowfilter/1 through mzlab/web/row-filter.js): the points table under the map, the target screening hits and
the neutral losses window take words in any order and conditions on their numeric columns. The instrument log, the MSn list and the reference lists are in
e2e_registro.py, e2e_hr_msnelenco.py and e2e28.py. Synthetic Orbitrap file and invented hits."""
# covers: mzlab/web/row-filter.js, mzlab/web/mappa-tabella.js, mzlab/web/liste-target.js, mzlab/web/tables.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools"))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_row_filter.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
M = "E.panels.find(q=>q.type==='map')"
Q = ".pnl.map .mztab [data-t=q]"
D = synth("mappa_gruppi")
SHOTS = os.environ.get("MZLAB_SHOTS")
r = Run(port=9200, wd="/tmp/wd_row_filter")
def shot(pg, name):
    if SHOTS: pg.screenshot(path=f"{SHOTS}/{name}.png")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 950})
        def rule():
            v = pg.evaluate("""async () => { const { filterRows: f } = await import(new URL('row-filter.js', document.querySelector('script[src*="liste.js"]')?.src || new URL('static/', location.href)).href);
              const rows = ['Caf\\u00e9 acid', 'acid blue', 'green'], cols = { mz: [300.5, 305.12, null], rt: [4, 6, 5] };
              const k = async t => { const s = await f(t, rows, cols); return s && [...s]; };
              return [await k(' '), await k('ACID cafe'), await k('mz > 300,6'), await k('acid rt 4-5'), await k('305.12 5 ppm'), await k('mz >')]; }""")
            assert v == [None, [0], [1], [0], [1], [0, 1, 2]], v
        step("words in any order without accents, open and closed ranges, a ppm window, a missing value, an unfinished condition", rule)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        pg.evaluate("document.querySelectorAll('#tour-invito button').forEach(b => b.textContent.trim() === 'Not now' && b.click())")
        pg.evaluate("setTab('full',true)"); ready(pg)
        pg.evaluate("reveal(addPanel('map', { k: E.files.find(f => f.kind === 'full').k }))"); ready(pg)
        wait_for_js(pg, M + "?._mz?.grid && " + M + "._a", 30000)
        shown = "[...document.querySelectorAll('.pnl.map .mztab tbody tr[data-i]')].filter(t => !t.hidden).map(t => +t.dataset.i).join()"
        def map_table():
            for rt, mz in ((9.0, 300.2), (14.3, 410.1), (14.31, 411.1)): pg.evaluate(f"MAPPA.addPointAt({M}, {rt}, {mz}, 0.01)")
            wait_for_js(pg, f"({M}._mz.rows || []).length === 3 && !!document.querySelector('{Q}')", 15000); ready(pg)
            wait_for_js(pg, shown + ".split(',').length === 3")
            every = pg.evaluate(shown); assert len(every.split(",")) == 3, every
            pg.fill(Q, "mz > 400"); wait_for_js(pg, shown + ".split(',').length === 2")
            assert "2/3" in pg.inner_text(".pnl.map .mztab [data-n]")
            pg.fill(Q, "mz < 400"); wait_for_js(pg, shown + " === '0'")
            assert pg.locator(".pnl.map .mztab tr.mzgr:visible").count() == 0, "a group without rows keeps its line"
            pg.click(".pnl.map .mztab th[data-c=mz]"); wait_for_js(pg, "/[▲▼]/.test(document.querySelector('.pnl.map .mztab th[data-c=mz]').textContent)")     # the table is drawn again: the text and its effect stay
            assert pg.input_value(Q) == "mz < 400"; wait_for_js(pg, shown + " === '0'")
            pg.focus(Q); pg.evaluate(f"window.__q = document.querySelector('{Q}'); window.__q.setSelectionRange(2, 2); window.__th = document.querySelector('.pnl.map .mztab th[data-c=mz]'); window.__th.click()")
            wait_for_js(pg, "!window.__th.isConnected"); assert pg.evaluate("document.activeElement === window.__q && window.__q.isConnected && window.__q.selectionStart === 2"), "a redraw took the field away from who is typing"
            pg.fill(Q, ""); wait_for_js(pg, shown + ".split(',').length === 3")
        step("map points table: a condition hides rows and empty groups, stays through a redraw, an empty field shows all", map_table)
        def sizes():
            for w, h in ((1440, 900), (1280, 800), (1180, 820), (820, 1180)):
                pg.set_viewport_size({"width": w, "height": h}); frames(pg, 20)
                pg.locator(Q).scroll_into_view_if_needed(); b = pg.locator(Q).bounding_box(); shot(pg, f"rowfilter-map-{w}")
                assert b and b["height"] >= 24 and b["width"] >= 90 and b["x"] >= 0 and b["x"] + b["width"] <= w, (w, b)
            pg.set_viewport_size({"width": 1440, "height": 950})
        step("map points table: the field fits on desktop and tablet, both orientations", sizes)
        def losses():
            pg.evaluate("window.__bar = window.BARRA; window.BARRA = null; QQQRef.open('ls')"); pg.wait_for_selector("#nl-q")
            n = "document.querySelectorAll('#refbody #nl-list .nlr').length"; wait_for_js(pg, n + " > 5"); every = pg.evaluate(n)
            pg.fill("#refbody #nl-q", "water"); wait_for_js(pg, f"{n} > 0 && {n} < {every}")
            assert "H2O" in pg.evaluate("[...document.querySelectorAll('#refbody #nl-list .nlr')].map(r => r.dataset.f)")
            pg.fill("#refbody #nl-q", "dm 40-50"); wait_for_js(pg, "[...document.querySelectorAll('#refbody #nl-list .nlm')].every(e => +e.firstChild.textContent >= 40 && +e.firstChild.textContent <= 50)")
            assert pg.evaluate(n) > 0; shot(pg, "rowfilter-losses")
            pg.fill("#refbody #nl-q", "18.0106"); wait_for_js(pg, f"{n} === {every} && document.querySelectorAll('#refbody #nl-list .nlr.hit').length > 0")        # a number lights up, it does not filter
            pg.evaluate("document.querySelector('#refdlg').close(); window.BARRA = window.__bar; 0")
        step("neutral losses window: words and ranges filter, a plain number still lights its losses up", losses)
        def targets():
            pg.evaluate("localStorage.setItem(NOMI.KEY('dev.targetscreening'), '1')")
            pg.evaluate("LISTE.openTargetScreening({})"); pg.wait_for_selector("#ts-start", timeout=20000)
            pg.evaluate("""(async () => { LISTE.ensure(); await LISTE.ready(); const mz0 = LISTE.ensure().pos[0].mz, sp = [];
              for (let i = 0; i < 60; i++) { const rt = 1 + i * 0.05, g = Math.exp(-Math.pow((rt - 2.5) / 0.15, 2) / 2); sp.push({ level: 1, rt, mz: [mz0, mz0 + 1.003355], intensity: [1e6 * g + 50, 2e5 * g + 40] }); }
              window.MZLAB_SPECTRA_CACHE = sp; })()""")
            pg.select_option("#ts-list-sel", "keller"); pg.click("#ts-start")
            wait_for_js(pg, "document.querySelector('#ts-status').textContent.includes('finished')", 60000)
            n = "document.querySelectorAll('#ts-tbody tr[data-m-idx]').length"; wait_for_js(pg, n + " > 0"); every = pg.evaluate(n)
            pg.fill("#ts-filter-txt", "rt > 5"); wait_for_js(pg, n + " === 0")
            pg.fill("#ts-filter-txt", "rt 2-3"); wait_for_js(pg, n + f" === {every}"); shot(pg, "rowfilter-targets")
        step("target screening: the hits are filtered by retention time", targets)
        def failed():
            pg.evaluate("window.__f0 = window.fetch; window.__asked = 0; window.fetch = (u, o) => String(u).includes('api/read') ? ++window.__asked && Promise.resolve(new Response('{}', { status: 500 })) : window.__f0(u, o); 0")
            pg.fill("#ts-filter-txt", "rt > 5"); wait_for_js(pg, "window.__asked > 0"); frames(pg, 10)
            assert pg.locator("#ts-tbody tr[data-m-idx]").count() > 0, "a failed filter hid the rows"
            pg.evaluate("window.fetch = window.__f0; 0")
            r.errs[:] = [e for e in r.errs if "row filter" not in str(e)]
        step("a filter that cannot be answered keeps every row", failed)
finally:
    r.close()
for s in steps: print("  ", s)
r.report()
real_errs = [e for e in r.errs if "can escape its sandboxing" not in str(e)]
sys.exit(0 if all(s[1] == "ok" for s in steps) and not real_errs else 1)
