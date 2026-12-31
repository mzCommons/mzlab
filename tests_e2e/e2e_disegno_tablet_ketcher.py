"""Draw tab on tablets: no scroll jump on open, no keyboard trap from Ketcher's hidden textarea, 16 px fields (no iOS zoom), a reachable top bar in split view, stable rotation,
a tap on Copy that reaches Copy (its options triangle sits beside it) and a «Show panels» pill that covers no control of the top bar."""
# covers: mzlab/web/disegno-tablet.js, mzlab/web/draw.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
r = Run(port=8861, wd="/tmp/wd_disegno_tablet_k")
K = "document.querySelector('#kframe').contentWindow.ketcher"
INIT = "try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}"
READY = "document.getElementById('kframe').classList.contains('kwait') === false && !!(window.TPDraw && TPDraw.ready())"
def open_draw(ctx):
    pg = ctx.new_page(); pg.add_init_script(INIT)
    pg.goto(f"http://127.0.0.1:{r.port}/"); wait_for_js(pg, "!!document.querySelector('#nav [data-v=draw]')")
    pg.click("#nav [data-v=draw]"); wait_for_js(pg, READY, timeout=60000); hold(pg, 2000)
    return pg
TOPBOX = "(() => { const f = document.getElementById('kframe'), t = f.contentDocument.querySelector('[class*=App-module_top]'); const b = t.getBoundingClientRect(), fb = f.getBoundingClientRect(); return {y: b.top + fb.top, bottom: b.bottom + fb.top, vh: innerHeight}; })()"
try:
    with sync_playwright() as p:
        r.b = p.chromium.launch()
        def scroll_top():
            for w, h, touch in ((820, 1180, True), (1180, 820, True), (768, 1024, True), (1024, 700, False)):
                ctx = r.b.new_context(viewport={"width": w, "height": h}, has_touch=touch, is_mobile=touch)
                pg = open_draw(ctx)
                sy = pg.evaluate("scrollY"); assert sy == 0, f"{w}x{h}: scrollY {sy}"
                b = pg.evaluate(TOPBOX); assert b["y"] >= 0 and b["bottom"] <= b["vh"], f"{w}x{h}: top bar not in view {b}"
                ctx.close()
        step("1 scrollY 0 and top bar in view", scroll_top)
        ctx = r.b.new_context(viewport={"width": 820, "height": 1180}, has_touch=True, is_mobile=True)
        pg = open_draw(ctx)
        def tabs():
            ca = pg.evaluate("(() => { const c = document.getElementById('kframe').contentDocument.querySelector('.cliparea'); return c && [c.getAttribute('tabindex'), c.getAttribute('inputmode')]; })()")
            assert ca == ["-1", "none"], f"cliparea attributes {ca}"
            pg.evaluate("document.getElementById('kframe').contentDocument.body.focus()")
            for _ in range(80):
                pg.keyboard.press("Tab")
                bad = pg.evaluate("(() => { const f = document.getElementById('kframe'); const a = f.contentDocument.activeElement; return !!(a && a.classList.contains('cliparea')); })()")
                assert not bad, "Tab reached .cliparea"
        step("2 cliparea is not a Tab stop", tabs)
        def fields():
            for sel in ("#ex-smi", "#ex-name"):
                fs = pg.evaluate(f"parseFloat(getComputedStyle(document.querySelector('{sel}')).fontSize)"); assert fs >= 16, f"{sel} font {fs}"
            at = pg.evaluate("(() => { const e = document.querySelector('#ex-smi'); return ['autocapitalize', 'autocorrect', 'spellcheck', 'enterkeyhint'].map(a => e.getAttribute(a)); })()")
            assert at == ["off", "off", "false", "go"], f"ex-smi attrs {at}"
            assert pg.evaluate("document.querySelector('#ex-name').getAttribute('autocapitalize')") == "off"
        step("3 fields 16 px and keyboard hints", fields)
        # 5 first, on the same page: rotation keeps the structure and the zoom
        def rotate():
            pg.evaluate(f"{K}.setMolecule('c1ccccc1')"); hold(pg, 500)
            n0 = pg.evaluate(f"{K}.editor.struct().atoms.size"); z0 = pg.evaluate(f"{K}.editor.zoom()")
            pg.set_viewport_size({"width": 1180, "height": 820}); hold(pg, 800)
            pg.set_viewport_size({"width": 820, "height": 1180}); hold(pg, 800)
            assert pg.evaluate(f"{K}.editor.struct().atoms.size") == n0, "structure changed"
            z1 = pg.evaluate(f"{K}.editor.zoom()"); assert abs(z1 - z0) < 1e-6, f"zoom {z0} -> {z1}"
            assert pg.evaluate("scrollY") == 0, "scrollY after rotation"
        step("5 rotation", rotate)
        def rotate_export():
            frame = pg.frame_locator("#kframe")
            more = frame.locator("[data-tp=more]")
            pg.evaluate(f"{K}.setMolecule('C[C@H](N)C(=O)O')")
            assert "@" in pg.evaluate(f"{K}.getSmiles()")
            original = pg.evaluate(f"{K}.getKet()")
            pg.evaluate(f"{K}.addFragment('CO')")
            assert pg.evaluate(f"{K}.getKet()") != original
            frame.locator("[data-testid=undo]").tap()
            assert pg.evaluate(f"{K}.getKet()") == original
            rings = frame.locator("#tp-bar [data-tp=rings]")
            rings.press("ArrowDown")
            pg.keyboard.press("Escape")
            for w, h in ((1180, 820), (820, 1180)):
                pg.set_viewport_size({"width": w, "height": h})
                frames(pg, 8)
                assert rings.evaluate("b => b.classList.contains('tp-sel')")
                assert pg.evaluate(f"{K}.getKet()") == original
            more.press("Enter")
            pg.locator("#ctx").wait_for(state="visible")
            pg.keyboard.press("End")
            assert pg.evaluate("document.activeElement.dataset.row") == "export"
            pg.keyboard.press("Enter")
            assert pg.locator("#ex-save:focus").count() == 1
            with pg.expect_download() as download:
                pg.keyboard.press("Enter")
            assert download.value.path().read_text() == original, "Export changed the drawing"
            frame.locator("[data-tp=more]:focus").wait_for(state="visible", timeout=3000)
        step("Export the whole drawing after an edit, touch undo and tablet rotation", rotate_export)
        ctx.close()
        def split():
            for w in (375, 440):
                ctx = r.b.new_context(viewport={"width": w, "height": 1024}, screen={"width": 1024, "height": 1366}, has_touch=True, is_mobile=True)
                pg = open_draw(ctx); cdp = ctx.new_cdp_session(pg)
                n = pg.evaluate("(() => { const d = document.getElementById('kframe').contentDocument, t = d.querySelector('[class*=App-module_top]'); return [...t.querySelectorAll('button')].filter(b => b.offsetParent).length; })()")
                assert n > 8, f"{w}: only {n} buttons"
                miss = pg.evaluate("""(() => { const f = document.getElementById('kframe'), d = f.contentDocument, W = d.defaultView.innerWidth, out = [];
                  for (const b of d.querySelector('[class*=App-module_top]').querySelectorAll('button')) { if (!b.offsetParent) continue; b.scrollIntoView({inline: 'center', block: 'nearest'});
                    const x = b.getBoundingClientRect(); if (x.left < -1 || x.right > W + 1 || x.width < 1) out.push(b.getAttribute('data-testid') || b.title || '?'); }
                  return out; })()""")
                assert not miss, f"{w}: unreachable {miss}"
                pg.evaluate("(() => { const t = document.getElementById('kframe').contentDocument.querySelector('[class*=App-module_top]'); t.scrollLeft = 0; })()")
                pg.evaluate(f"(() => {{ {K}.editor.tool('bond', {{type: 1, stereo: 0}}); return 1; }})()")
                fb = pg.evaluate("(() => { const r = document.getElementById('kframe').getBoundingClientRect(); return [r.left + r.width / 2, r.top + 500]; })()")
                def T(kind, pts): cdp.send("Input.dispatchTouchEvent", {"type": kind, "touchPoints": [{"x": x, "y": y, "id": 0} for x, y in pts]})
                T("touchStart", [(fb[0], fb[1])]); hold(pg, 60)
                for k in range(1, 9): T("touchMove", [(fb[0] + 12 * k, fb[1] - 5 * k)]); hold(pg, 30)
                T("touchEnd", []); hold(pg, 400)
                nb = lambda: pg.evaluate(f"{K}.editor.struct().bonds.size")
                assert nb() >= 1, f"{w}: no bond drawn"
                c = pg.evaluate("""(() => { const f = document.getElementById('kframe'), b = [...f.contentDocument.querySelectorAll('[class*=App-module_top] [data-testid=undo]')].find(e => e.getBoundingClientRect().width > 0); b.scrollIntoView({inline: 'center', block: 'nearest'});
                  const x = b.getBoundingClientRect(), fb = f.getBoundingClientRect(), z = parseFloat(getComputedStyle(f.contentDocument.documentElement).zoom) || 1; return [fb.left + x.left + x.width / 2, fb.top + x.top + x.height / 2]; })()""")
                T("touchStart", [tuple(c)]); hold(pg, 50); T("touchEnd", []); hold(pg, 400)
                assert nb() == 0, f"{w}: touch tap on undo did not remove the bond"
                ctx.close()
        step("4 split view top bar", split)
        def copy_tap():
            ctx = r.b.new_context(viewport={"width": 820, "height": 1180}, has_touch=True, is_mobile=True)
            pg = open_draw(ctx)
            g = pg.evaluate("""(() => { const d = document.getElementById('kframe').contentDocument, c = d.querySelector('[data-testid=copy-button]'), t = d.querySelector('[data-testid=copy-button-dropdown-triangle]');
              const a = c.getBoundingClientRect(), b = t.getBoundingClientRect(), hit = d.elementFromPoint(a.left + a.width / 2, a.top + a.height / 2);
              return {hit: !!hit && c.contains(hit), tri: [b.width, b.height], overlap: Math.min(a.right, b.right) - Math.max(a.left, b.left), inView: b.left >= 0 && b.top >= 0 && b.right <= d.defaultView.innerWidth}; })()""")
            assert g["hit"], f"the middle of Copy belongs to another control {g}"
            assert g["overlap"] <= 1, f"the triangle lies over Copy by {g['overlap']} px"
            assert min(g["tri"]) >= 24 and g["inView"], f"triangle box {g}"
            ctx.close()
        step("6 a tap on Copy reaches Copy, the triangle beside it", copy_tap)
        def pill():
            ctx = r.b.new_context(viewport={"width": 1200, "height": 768}, has_touch=True, is_mobile=True)
            pg = open_draw(ctx)
            pg.click("#sb-toggle"); wait_for_js(pg, "document.getElementById('v-draw').classList.contains('noside')")       # at 1200 px the panels are open (below 1100 px they hide by themselves): the header button hides them; no pill on the canvas
            for w, h in ((1024, 768), (820, 1180), (768, 1024), (700, 1024), (640, 1024), (600, 1024), (507, 1024), (768, 1024), (1180, 820)):
                pg.set_viewport_size({"width": w, "height": h}); wait_for_js(pg, f"document.getElementById('kframe').contentWindow.innerWidth === {w}")
                frames(pg, 3)
                assert not pg.is_visible("#side-corner"), f"{w} px: a pill is drawn over the canvas"
                assert pg.evaluate("parseFloat(document.getElementById('kframe').contentDocument.documentElement.style.getPropertyValue('--tpill') || '0')") == 0, f"{w} px: the top bar keeps room for a pill"
                name = pg.evaluate("(b => b.getAttribute('aria-label') || b.innerText.trim())(document.getElementById('sb-toggle'))"); assert name, f"{w} px: header button without a name"
            ctx.close()
        step("7 no pill over the canvas: the header button shows the panels and the top bar keeps no room for it", pill)
        def narrow_again():
            """375 px: Undo, Redo and the zoom are whole and inside the frame, also when the window became narrow while another page was shown."""
            ctx = r.b.new_context(viewport={"width": 375, "height": 812}); pg = open_draw(ctx)
            out = """(() => { const f = document.getElementById('kframe'), d = f.contentDocument, w = d.defaultView, bar = d.querySelector('[class*=App-module_top]').getBoundingClientRect();
                const b = [...d.querySelectorAll('[data-testid=undo],[data-testid=redo],[data-testid=zoom-selector]')].map(e => [e.dataset.testid, e.getBoundingClientRect()]).filter(x => x[1].width > 0);
                return {n: b.length, bad: b.filter(([, r]) => r.right > w.innerWidth || r.top < bar.top || r.bottom > bar.bottom + 1).map(x => x[0])}; })()"""
            first = pg.evaluate(out); assert first["n"] == 3 and not first["bad"], first
            pg.click("#nav [data-v=data]"); pg.set_viewport_size({"width": 1280, "height": 800}); hold(pg, 400); pg.set_viewport_size({"width": 375, "height": 812})
            pg.click("#nav [data-v=draw]"); hold(pg, 1000); again = pg.evaluate(out); assert again == first, again
            # Growing past the compact toolbar breakpoint adds buttons after the resize.
            for width in (590, 720):
                pg.set_viewport_size({"width": width, "height": 450})
                hold(pg, 800)
                assert pg.evaluate(out) == first, (width, pg.evaluate(out))
            ctx.close()
        step("8 375 px: the top bar wraps, also after a resize on another page", narrow_again)
finally:
    r.close()
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(n, s)
print("FAIL" if bad else "OK")
sys.exit(1 if bad else 0)
