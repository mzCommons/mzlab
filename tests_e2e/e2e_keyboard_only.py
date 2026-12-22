"""The page used with the keyboard alone, on the example files.
- the letters of a spectrum (X) and its menu (Shift+F10) act on the peak chosen with the arrows, not on the tallest one; the peak is read with its numbers apart;
- a menu opened with Enter has the focus inside and gives it back with Esc; a click of the mouse leaves the focus where it is;
- the question window, the ion rows, the range fields and the close buttons have a name; a wrong ion row is marked;
- the arrows inside the two toolbars walk their buttons and never move the cursor of the chart; on the chart they still do;
- Apply and Cancel of an edited integration leave the focus on the chart; Tab stays in the open Settings;
- the peak that I integrates and the sight moved on the map are said; the view in use is marked and the fields of the sample table name their file."""
# covers: mzlab/web/azioni.js, mzlab/web/eventi.js, mzlab/web/scroll.js, mzlab/web/peak-info.js, mzlab/web/integra-confronto.js, mzlab/web/integra-clic.js, mzlab/web/settings.js, mzlab/web/shell.js, mzlab/web/mappa-cursore.js, mzlab/web/azioni-barra.js, mzlab/web/pannelli.js
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).replace("\n", " ")[:500]))
SPEC, CHROM, MAP, XIC = ("E.panels.find(p => p.type === '%s')" % t for t in ("spec", "chrom", "map", "xic"))
IN_MENU = "!!document.activeElement.closest('#ctx') && !document.querySelector('#ctx').hidden"
r = Run(port=9291, wd="/tmp/wd_keyboard_only")
try:
    with sync_playwright() as p:
        pg = r.page(p); key = pg.keyboard.press
        focus = lambda sel: pg.evaluate("s => { const e = document.querySelector(s); e.scrollIntoView({ block: 'center' }); e.focus(); }", sel)
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML"), str(EX / "FullScan-5min.mzML")]); pg.click("text=Load data"); ready(pg)

        # a chosen peak that is not the tallest: [chosen, tallest]
        def choose():
            pg.evaluate(SPEC + ".cv.focus()"); key("ArrowDown"); key("Shift+ArrowRight"); key("Shift+ArrowLeft"); key("Shift+ArrowLeft"); frames(pg)
            m, top = pg.evaluate(f"(() => {{ const p = {SPEC}, a = p._a, d = a.data[0].d; let b = -1; for (let i = 0; i < d.mz.length; i++) if (d.mz[i] >= a.x0 && d.mz[i] <= a.x1 && (b < 0 || d.y[i] > d.y[b])) b = i; return [p._pk.m, d.mz[b]]; }})()")
            assert abs(m - top) > 1.2, ("the arrows stayed on the tallest peak", m, top); return m
        def chosen():
            m = choose(); said = pg.evaluate(SPEC + "._pklive.textContent")
            key("Shift+F10"); wait_for_js(pg, IN_MENU); head = pg.evaluate("document.querySelector('#ctx').firstElementChild.textContent")
            assert abs(float(re.search(r"[\d.]+$", head)[0]) - m) < 0.06, ("Shift+F10", head, m)
            key("Escape"); m = choose(); old = pg.evaluate("E.panels.filter(p => p.type === 'xic').map(p => p.id)")
            key("x"); wait_for_js(pg, f"E.panels.some(p => p.type === 'xic' && !{old}.includes(p.id) && p.traces?.length)"); ready(pg)
            mz = pg.evaluate(f"E.panels.find(p => p.type === 'xic' && !{old}.includes(p.id)).traces[0].mz"); assert abs(mz - m) < 0.51, ("X", mz, m); assert re.search(r"m/z \d+\.\d+ ", said), said
        step("X and Shift+F10 use the peak chosen with the arrows", chosen)

        def menus():
            dl, iall = "#dpanels .pnl [data-a=dl]", "#pbar [data-a=iall]"
            pg.evaluate(CHROM + ".cv.focus()"); wait_for_js(pg, f"!!document.querySelector('{iall}')")
            for sel in (dl, iall):
                focus(sel); key("Enter"); wait_for_js(pg, IN_MENU, 5000); key("ArrowDown"); assert pg.evaluate(IN_MENU), sel
                key("Escape"); assert pg.evaluate(f"document.activeElement === document.querySelector('{sel}')"), (sel, "Esc")
            pg.locator(dl).first.click(); wait_for_js(pg, "!document.querySelector('#ctx').hidden"); assert not pg.evaluate(IN_MENU), "a click of the mouse moved the focus"
            key("Escape"); pg.evaluate("document.querySelector('#ctx').hidden = true")
        step("a menu opened with Enter has the focus and gives it back", menus)

        def names():
            """the question window, the ion rows, the range fields and the close buttons have a name that says what they are"""
            name = lambda sel: pg.locator(sel).first.evaluate("e => (e.getAttribute('aria-labelledby') ? document.getElementById(e.getAttribute('aria-labelledby')).textContent : e.getAttribute('aria-label') || '').trim()")
            pg.evaluate("(window.__q = ask('New name of the file'), 1)"); assert name("#askin") == name("#askdlg") == "New name of the file"; key("Escape"); pg.evaluate("window.__q")
            pg.evaluate("openXic(null, { mz: 200.1 })"); rows = pg.locator("#xic-rows .mzf"); assert [rows.nth(i).get_attribute("aria-label") for i in (0, 1)] == ["Ion 1", "Ion 2"]
            rows.nth(1).fill("250.8-"); pg.click("#xic-go"); wait_for_js(pg, "document.querySelectorAll('#xic-rows .mzf')[1].getAttribute('aria-invalid') === 'true'")
            assert rows.nth(0).get_attribute("aria-invalid") is None and pg.evaluate("document.activeElement === document.querySelectorAll('#xic-rows .mzf')[1]"), "only the wrong row is marked"
            rows.nth(1).fill(""); wait_for_js(pg, "!document.querySelector('#xic-rows [aria-invalid]')"); pg.click("#xic-no")
            got = pg.evaluate("['mz0', 'mz1', 'rt0', 'rt1'].map(k => document.querySelector(`[data-o=${k}]`)?.getAttribute('aria-label'))"); assert got == ["m/z from", "m/z to", "RT from", "RT to"], got
            assert name("#dpanels .pnl .hd .x") == "Close panel" and name("#bigx") == name("#refx") == name("#calcx") == "Close"
            assert pg.locator("#dpanels .pnl [data-a=dl]").first.get_attribute("aria-haspopup") == "menu"
            old = pg.evaluate("E.panels.map(p => p.id)"); pg.evaluate("openXic(null, { mz: 200.1 })"); rows.nth(1).fill("250.1"); pg.click("#xic-go"); NEW = f"E.panels.find(p => !{old}.includes(p.id))"
            wait_for_js(pg, f"{NEW}?.leg?.querySelectorAll('button[data-r]').length === 2"); ready(pg)
            gone = pg.evaluate(f"[...{NEW}.leg.querySelectorAll('button[data-r]')].map(b => b.getAttribute('aria-label'))"); assert gone == ["Remove ion: m/z 199.8–200.8", "Remove ion: m/z 249.8–250.8"], gone
            pg.evaluate(f"{NEW}.el.querySelector('.hd .x').click()")
            pg.evaluate("LIB.open()"); pg.wait_for_selector("#libdlg[open]"); assert name("#libdlg") == "Spectral libraries"; pg.click("#lib-x")
        step("fields and close buttons have their own names", names)

        def arrows():
            pg.evaluate(f"(() => {{ const p = {CHROM}, a = p._a; p.cur = (a.x0 + a.x1) / 2; draw(p); p.cv.focus(); p.cv.dataset.ptr = ''; }})()"); cur = lambda: pg.evaluate(CHROM + ".cur")
            t = cur(); key("ArrowRight"); wait_for_js(pg, f"{CHROM}.cur !== {t}")
            for bar in ("#stbar", "#pbar"):
                focus(bar + " button:not([hidden]):not([disabled])[tabindex='0']"); frames(pg); t = cur(); at = pg.evaluate("(window.__at = document.activeElement, 1)")
                key("ArrowRight"); frames(pg, 4); assert pg.evaluate("document.activeElement !== window.__at"), (bar, "the focus did not move")
                assert cur() == t, (bar, "the cursor moved", t, cur()); key("ArrowLeft"); frames(pg, 4); assert cur() == t, (bar, t, cur())
        step("the arrows in a toolbar never move the cursor of the chart", arrows)

        def compare():
            pg.evaluate(f"(() => {{ const p = {XIC}, s = p._a.sr[0]; let b = 0; s.y.forEach((v, i) => {{ if (v > s.y[b]) b = i; }}); p.cur = s.x[b]; draw(p); p.cv.focus(); }})()")
            key("i"); wait_for_js(pg, XIC + ".ints.length > 0"); wait_for_js(pg, f"/area/.test({XIC}.el.querySelector('.iep-live')?.textContent || '')", 8000)
            for b in (".icmp-ok", ".icmp-no"):
                pg.evaluate(f"{XIC}.el.querySelector('.iep:not([hidden])').focus()"); key("ArrowRight"); wait_for_js(pg, f"!!{XIC}.el.querySelector('{b}:not([disabled])')")
                pg.evaluate(f"{XIC}.el.querySelector('{b}').focus()"); key("Enter"); wait_for_js(pg, f"!{XIC}.el.querySelector('.icmp')")
                assert pg.evaluate(f"document.activeElement === {XIC}.cv"), (b, pg.evaluate("document.activeElement.tagName"))
        step("an integrated peak is said; Apply and Cancel leave the focus on the chart", compare)

        def settings():
            pg.focus("#np-set"); key("Enter"); pg.wait_for_selector("#uipset"); IN = "!!document.activeElement.closest('#uipset')"
            for k, n in (("Tab", 25), ("Shift+Tab", 25)):
                seen = set()
                for _ in range(n): key(k); assert pg.evaluate(IN), (k, pg.evaluate("document.activeElement.id")); seen.add(pg.evaluate("document.activeElement.id"))
                assert {"uip-x", "uip-reset", "uip-pal"} <= seen, (k, seen)
            key("Escape"); assert pg.evaluate("!document.querySelector('#uipset') && document.activeElement.id === 'np-set'")
        step("Tab stays in the open Settings, Esc gives the focus back", settings)

        def names():
            nav = lambda: pg.evaluate("[...document.querySelectorAll('#nav [aria-current]')].map(b => b.dataset.v + ' ' + b.getAttribute('aria-current'))")
            assert nav() == ["data page"], nav()
            pg.click('#nav button[data-v="draw"]'); wait_for_js(pg, "S.view === 'draw'"); assert nav() == ["draw page"], nav(); pg.click('#nav button[data-v="data"]')
        step("the view in use is marked", names)

        def sight():
            pg.click("#np-map"); ready(pg); wait_for_js(pg, f"!!{MAP}?._mz?.sp && !!{MAP}._a"); pg.evaluate(MAP + ".cv.focus()"); key("ArrowUp")
            wait_for_js(pg, f"/^RT [\\d.]+ min · m\\/z [\\d.]+$/.test({MAP}._mz.grid.querySelector('[role=status]')?.textContent || '')", 8000)
        step("the sight moved on the map is said", sight)

        def samples():
            pg.set_input_files("#pick", [str(EX / f"MRM-Std-{c}ppm.mzML") for c in ("2.4", "7.2")])
            wait_for_js(pg, "document.querySelectorAll('#flist [data-rm]').length >= 4 && document.querySelectorAll('#flist [data-mv]').length >= 4")
            rows = pg.evaluate("""() => [...document.querySelectorAll('#flist tbody tr[data-nm]')].map(t => [t.dataset.nm, ...['[data-k=conc]', '[data-exp]', '[data-mv]', '[data-rm]'].map(s => t.querySelector(s)?.getAttribute('aria-label') ?? null)])""")
            assert len(rows) >= 4 and sum(1 for q in rows if q[1]) >= 2, rows
            for n, *lab in rows: assert lab[2] and lab[3] and all(v is None or n in v for v in lab), (n, lab)
        step("the fields of the sample table name their file", samples)
        bad = [e for e in r.errs if e[0] == "pageerror"]; assert not bad, bad[:3]
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any("FAIL" in s for _, s in steps) else 0)
