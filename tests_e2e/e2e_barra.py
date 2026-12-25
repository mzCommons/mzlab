"""A1: the toolbar above the panels. Whole file name in the file menu, no «More» / «Merge the XICs», a side-panel icon for the file list."""
# covers: mzlab/web/barra.js, mzlab/web/eventi.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_barra.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
def blob(name, src): return {"name": name, "mimeType": "application/octet-stream", "buffer": open(mz(src), "rb").read()}
LONG = "Campione_con_un_nome_davvero_molto_lungo_per_la_prova_B_FullMass-t30 (2)"
r = Run(port=8836, wd="/tmp/wd_barra")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_viewport_size({"width": 1280, "height": 900})
        pg.set_input_files("#pick", [blob("B_FullMass-t30 (2).mzML", "B_FullMass-t15"), blob(LONG + ".mzML", "B_FullMass-t0")]); pg.wait_for_timeout(1000)
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("setTab('full',true)"); pg.wait_for_timeout(800)
        pg.evaluate("soloFile(E.files[E.cur])"); wait_for_js(pg, "E.browse")      # the file menu works with one file shown
        sel = lambda: pg.evaluate("(() => { const s = Q('#fsel'); return {t: s.options[s.selectedIndex].textContent, w: s.offsetWidth, title: s.title, opts: [...s.options].map(o => o.textContent), bar: Q('#tools').offsetWidth}; })()")
        def name():
            pg.evaluate("E.cur = tabFiles().find(f => /t30/.test(f.label) && !/Campione/.test(f.label)).k; renderNav()")
            wait_for_js(pg, "Q('#fsel').offsetWidth >= 220")
            s = sel(); assert "B_FullMass-t30 (2)" in s["t"], s
            assert s["w"] >= 220 and s["w"] <= 0.4 * 1280 + 2, s
            tw = pg.evaluate("(() => { const s = Q('#fsel'), g = document.createElement('canvas').getContext('2d'), cs = getComputedStyle(s); g.font = cs.fontSize + ' ' + cs.fontFamily; return g.measureText(s.options[s.selectedIndex].textContent).width; })()")
            assert tw <= s["w"] - 56, (tw, s["w"])      # padding and border (dot, arrow) leave the whole name visible
        step("1280 px: the whole name is readable", name)
        def long():
            pg.evaluate("E.cur = tabFiles().find(f => /Campione/.test(f.label)).k; renderNav()")
            s = sel(); assert LONG.split(".")[0] in s["t"] and "…" not in s["t"], s      # the list holds the full name
            assert LONG in s["title"], s
            assert s["w"] <= 0.4 * 1280 + 2, s
            mx = pg.evaluate("(() => { const s = Q('#fsel'), g = document.createElement('canvas').getContext('2d'), cs = getComputedStyle(s); g.font = cs.fontSize + ' ' + cs.fontFamily; return g.measureText('0'.repeat(36)).width + 66; })()")
            assert s["w"] <= mx + 2, (s["w"], mx)      # capped near 36 characters; the closed menu ellipsises
            assert pg.evaluate("getComputedStyle(Q('#fsel')).textOverflow") == "ellipsis"
        step("a very long name: full name in the list and tooltip, width capped, ellipsis when closed", long)
        def colour():
            v = pg.evaluate("(() => { renderNav(); const n = c => { const e = document.createElement('i'); e.style.color = c; return e.style.color; }, f = E.files.find(x => x.k === E.cur).color, s = Q('#fsel'); return {f: n(f), sw: n(s.style.getPropertyValue('--fc').trim()), op: n(s.options[s.selectedIndex].style.getPropertyValue('--fc').trim())}; })()")
            assert v["f"] and v["f"] == v["sw"] == v["op"], v
            assert not pg.evaluate("!!document.getElementById('fsw')")      # no solid block any more
            assert "radial-gradient" in pg.evaluate("getComputedStyle(Q('#fsel')).backgroundImage")
        step("the menu shows the colour of the file (round dot in the select and on each option)", colour)
        def gone():
            assert pg.evaluate("['np-more','np-merge','morepop'].every(i => !document.getElementById(i))")
            assert not pg.evaluate("!!document.getElementById('np-tile')")
            assert "More" not in pg.inner_text("#tools") and "Merge" not in pg.inner_text("#tools")
        step("no More / Merge; no Ordina button", gone)
        def fold():
            b = "#stbar [data-cmd=file]"
            assert pg.evaluate(f"!!Q('{b} svg')") and pg.evaluate(f"Q('{b}').title") == "Choose, hide, rename and color the loaded files"
            ready(pg)
            if pg.is_visible("#flst"):          # the drawer remembers its state: start from the closed one, so the click below opens it
                pg.click(b); wait_for_js(pg, "(() => { const e = Q('#flst'); return !e || e.getBoundingClientRect().width === 0 })()")
            pg.click(b)
            wait_for_js(pg, "(() => { const e = Q('#flst'); return !!e && e.getBoundingClientRect().width > 0 })()")
            assert pg.is_visible("#flst") and not pg.is_visible("#sb-x") and pg.is_visible("#sb-toggle")      # no second × on a wide screen: the panel button of the main header closes it
            close_side(pg)
            wait_for_js(pg, "(() => { const e = Q('#flst'); return !e || e.getBoundingClientRect().width === 0 })()")
            assert not pg.is_visible("#flst")
            # the only previous/next arrows left in the toolbar are the file arrows (SVG icons, named by their aria-label)
            assert pg.evaluate("[...document.querySelectorAll('#tools button')].filter(b => /previous|next/i.test(b.getAttribute('aria-label') || '')).map(b => b.id)") == ["fprev", "fnext"]
        step("side-panel icon for the file list", fold)
        def carets():
            # the scan/form groups have no entry outside HR data: a click, ArrowDown or Enter on them must open no empty menu and throw nothing
            n0 = len([e for e in r.errs if e[0] == "pageerror"])
            got = pg.evaluate("""(() => { const errs = []; const on = e => errs.push(String(e.message || e)); window.addEventListener('error', on); const out = [];
              const key = (b, k) => b.dispatchEvent(new KeyboardEvent('keydown', {key: k, bubbles: true}));
              for (const car of document.querySelectorAll('#stbar [data-cmd-car]')) {
                car.click(); const m = Q('#stmenu'); out.push({id: car.dataset.cmdCar, menu: !!m, buttons: m ? m.querySelectorAll('button').length : 0}); if (m) m.remove();
                const main = Q(`#stbar [data-cmd-main="${car.dataset.cmdCar}"]`); main.focus(); key(main, 'ArrowDown'); const m2 = Q('#stmenu');
                out.push({id: car.dataset.cmdCar + ' ArrowDown', menu: !!m2, buttons: m2 ? m2.querySelectorAll('button').length : 0}); if (m2) m2.remove();
                main.click();      // what Enter on the main button does
              }
              window.removeEventListener('error', on); return {out, errs}; })()""")
            assert got["out"] and all(o["buttons"] > 0 for o in got["out"] if o["menu"]), got
            assert not got["errs"], got
            assert len([e for e in r.errs if e[0] == "pageerror"]) == n0, r.errs[-3:]
        step("group carets: no empty menu, no page error (click, ArrowDown, Enter)", carets)
        def narrow():
            pg.set_viewport_size({"width": 780, "height": 900}); pg.wait_for_timeout(600)
            h = pg.evaluate("Q('#tools').offsetHeight"); s = sel()
            assert h < 45 and s["w"] <= 780 * 0.6 + 2, (h, s)       # one row down to the 760 px where the bar starts to wrap (e2e_app_narrow): the selector shrinks, the «+ panel» group scrolls (e2e_toolbar_wrap)
        step("narrow window: the bar stays on one row", narrow)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
bad = [s for s in steps if s[1] != "ok"]
r.errs = [e for e in r.errs if not str(e).startswith("('http4")] if hasattr(r, "errs") else []
print("--- ERRORS", r.errs[:5]); sys.exit(1 if bad else 0)
