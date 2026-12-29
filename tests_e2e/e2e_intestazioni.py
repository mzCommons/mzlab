"""Panel headers (HR): one low row, never wrapped or cut at 1280/1440/1680 px, at 700/900/1200 px, with the drawer open or pinned and on iPad
(1024×1366 and 1366×1024, also rotating); below the usable width the header controls go into the «⋯» menu (and come back with the space); the tool buttons live only in the shared bar; the chart stays at least 100 px tall."""
# covers: mzlab/web/panel-header.js, mzlab/web/banco.js, mzlab/web/pannelli.js
import sys, os, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load

step = steps = Steps()

D = synth("intestazioni")
r = Run(port=8958, wd="/tmp/wd_intestazioni")

# every panel header is ONE row, the MS² spectrum header (ms2c) included (owner decision: its title, range text and controls share the row, #3435 had them on two lines); every control inside it, no scrolling content, a chart at least 100 px high (fitHd lets the content overflow by 1 px as scrollWidth rounds it, so the edges are compared with 1.5 px)
CHECK = """(() => E.panels.filter(p => p.el && p.el.offsetParent).map(p => {
  const hd = p.el.querySelector('.hd'), hr = hd.getBoundingClientRect();
  const items = [...hd.querySelectorAll(':scope > *, .ctl > *, .tbs > *')].filter(e => e.offsetParent && !e.closest('.hmore') && !e.classList.contains('rd') && !e.classList.contains('hmore') && e.getBoundingClientRect().width);
  const nar = p.type === 'spec' && p.el.classList.contains('ms2c') && p.el.offsetWidth < 700, two = false, mids = e => e.map(x => { const q = x.getBoundingClientRect(); return q.top + q.height / 2; });
  const spread = m => m.length ? Math.max(...m) - Math.min(...m) : 0, inCtl = e => !!e.closest('.ctl');
  const top = two ? items.filter(e => !inCtl(e)) : items, low = two ? items.filter(inCtl) : [];
  const out = items.filter(e => { const q = e.getBoundingClientRect(); return q.right > hr.right + 1.5 || q.left < hr.left - 1.5; }).map(e => e.className || e.tagName);
  const stacked = !two || (low.length > 0 && Math.min(...low.map(e => e.getBoundingClientRect().top)) >= Math.max(...top.map(e => e.getBoundingClientRect().bottom)) - 1);
  return {id: p.id, type: p.type, lines: nar ? 0.9 : 1, stacked, rows: Math.round(Math.max(two ? 0 : spread(mids(top)), spread(mids(low)))), hh: Math.round(hr.height), over: hd.scrollWidth - hd.clientWidth, out,
          ch: Math.round(p.cv.getBoundingClientRect().height), more: !!(p.el.querySelector('[data-a=more]') && !p.el.querySelector('[data-a=more]').hidden), pw: p.el.offsetWidth};
}))()"""

def check(q, tag):
    res = q.evaluate(CHECK); assert res, (tag, "no panels")
    for x in res:
        assert x["rows"] <= x["hh"] / x["lines"] * 0.5 and x["stacked"] and x["over"] <= 1 and not x["out"], (tag, x)
        assert x["ch"] >= 100, (tag, "the chart is too low", x)
    return res

def settle(q):
    """Wait until the layout of the panel headers is the same on two reads three frames apart (the resize has been handled)."""
    prev = None
    for _ in range(40):
        frames(q, 3); cur = json.dumps(q.evaluate(CHECK))
        if cur == prev: return
        prev = cur
    raise AssertionError("the headers keep changing")

def setup(q):
    ready(q)
    if q.is_visible("#dfiles"): close_side(q); wait_for_js(q, "(()=>{const d=document.querySelector('#dfiles');return !d||!d.offsetParent})()")      # the File panel is open at first start: the test measures the panel headers at the width of the window
    q.wait_for_function("typeof E !== 'undefined' && E.files.length>=1", timeout=60000)
    q.evaluate("(()=>{addPanel('xic',{tab:E.tab,traces:[HR.ionTrace(305.0702,{tab:E.tab})],x:0,y:700,w:hostWidth(),h:300,full:true});relayout();fitHost()})()"); wait_for_js(q, "E.panels.some(p=>p.type==='xic')")
    q.evaluate("(()=>{const f=E.files.find(x=>x.kind==='full'); if(f){addPanel('map',{tab:'full',k:f.k,x:0,y:1020,w:hostWidth(),h:380,full:true});relayout();fitHost()}})()"); wait_for_js(q, "E.panels.some(p=>p.type==='map')||!E.files.find(x=>x.kind==='full')"); settle(q)

try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML", D / "HR_DDA-Fusion-t30.mzML"], 4000, 4)
        setup(pg)
        assert pg.evaluate("E.panels.some(p=>p.type==='chrom') && E.panels.some(p=>p.type==='spec') && E.panels.some(p=>p.type==='xic')")

        def wide_layouts():
            for w in (1280, 1440, 1680):
                pg.set_viewport_size({"width": w, "height": 900}); settle(pg)
                res = check(pg, w); print(w, [(x["type"], x["rows"], x["more"]) for x in res])
        step("header on one row at 1280, 1440, 1680 px", wide_layouts)

        def strette():
            seen = False
            for w in (1200, 900, 700):
                pg.set_viewport_size({"width": w, "height": 900}); settle(pg)
                res = check(pg, w); print(w, [(x["type"], x["rows"], x["more"]) for x in res]); seen = seen or any(x["more"] for x in res)
            assert seen, "at 700 px something goes into the «⋯» menu"
            # the «⋯» menu opens, holds the moved controls and closes with Esc; a moved control still works
            cid = pg.evaluate("E.panels.find(p=>p.type==='chrom').id")
            sel = f"E.panels.find(p=>p.id=={cid}).el"
            assert pg.evaluate(f"!{sel}.querySelector('[data-a=more]').hidden"), "chromatogram header has the «⋯» button at 700 px"
            pg.evaluate(f"{sel}.querySelector('[data-a=more]').click()"); wait_for_js(pg, f"!{sel}.querySelector('.hmore').hidden")
            assert pg.evaluate(f"!{sel}.querySelector('.hmore').hidden && {sel}.querySelector('.hmore').children.length>0 && {sel}.querySelector('[data-a=more]').getAttribute('aria-expanded')==='true'")
            pg.keyboard.press("Escape"); wait_for_js(pg, f"{sel}.querySelector('.hmore').hidden")
            assert pg.evaluate(f"{sel}.querySelector('.hmore').hidden")
            trigger = f"{sel}.querySelector('[data-a=more]')"
            popup = f"{sel}.querySelector('.hmore')"
            assert pg.evaluate(f"document.activeElement === {trigger}")
            pg.keyboard.press("Enter")
            pg.evaluate(f"""() => {{
                const controls = [...{popup}.querySelectorAll('button,input,select,[tabindex]')];
                controls.filter(n => n.tabIndex >= 0 && n.offsetWidth && !n.disabled).at(-1).focus();
            }}""")
            assert pg.evaluate(f"{popup}.contains(document.activeElement)")
            pg.keyboard.press("Tab")
            assert pg.evaluate(f"{popup}.hidden && {trigger}.getAttribute('aria-expanded') === 'false'")
            assert pg.evaluate("document.activeElement.matches('[data-a=dl]')")
            pg.keyboard.press("Escape")
            assert pg.evaluate("document.activeElement.matches('[data-a=dl]')")
            pg.keyboard.press("Shift+Tab")
            assert pg.evaluate(f"document.activeElement === {trigger}")
            pg.keyboard.press("Enter")
            pg.evaluate(f"fitHd(E.panels.find(p=>p.id=={cid}))")      # a late part of the header fits it again: the focus and the open menu stay
            assert pg.evaluate(f"!{popup}.hidden && document.activeElement === {trigger}")
            pg.keyboard.press("Shift+Tab")
            assert pg.evaluate(f"{popup}.hidden && document.activeElement !== {trigger}")
            for opened in (False, True):
                if opened:
                    pg.set_viewport_size({"width": 700, "height": 900}); settle(pg)
                pg.evaluate(f"{trigger}.focus()")
                if opened:
                    pg.keyboard.press("Enter")
                assert pg.evaluate(f"document.activeElement === {trigger} && {popup}.hidden === {str(not opened).lower()}")
                pg.set_viewport_size({"width": 1680, "height": 900}); settle(pg)
                assert pg.evaluate(f"{trigger}.hidden && {popup}.children.length===0"), "with room again everything is back in the header"
                assert pg.evaluate(f"document.activeElement === {sel}.querySelector('[data-a=dl]')"), "focus stays in the same header when More disappears"
        step("narrow: header controls go into «⋯» (opens, closes with Esc, comes back with room); 1200, 900, 700 px", strette)

        def smoothing():
            cid = pg.evaluate("E.panels.find(p=>p.type==='chrom').id")
            P = f"E.panels.find(p=>p.id=={cid})"; b = f"AZIONI.btn({P}, 'smooth')"
            assert pg.evaluate(f"!{P}.el.querySelector('[data-a=smooth]')"), "no tool button in the panel header"
            pg.evaluate(f"setActive({P})"); wait_for_js(pg, f"!!{b}")      # the button is in the shared bar, which shows the selected panel
            assert pg.evaluate(f"{b}.getAttribute('aria-pressed')") == "false" and pg.evaluate(f"{b}.tagName") == "BUTTON"
            pg.evaluate(f"E.active=E.panels.find(p=>p.id=={cid}); BARRA.commands.find(c=>c.id==='smooth').run()"); wait_for_js(pg, f"E.panels.find(p=>p.id=={cid}).smooth===true")
            assert pg.evaluate(f"E.panels.find(p=>p.id=={cid}).smooth") is True and pg.evaluate(f"{b}.getAttribute('aria-pressed')") == "true"
            pg.evaluate(f"{b}.click()"); wait_for_js(pg, f"E.panels.find(p=>p.id=={cid}).smooth===false")
            assert pg.evaluate(f"E.panels.find(p=>p.id=={cid}).smooth") is False and pg.evaluate(f"{b}.getAttribute('aria-pressed')") == "false"
        step("Smoothing: a button of the bar, also reachable from the palette command", smoothing)

        def drawer_states():
            for w in (1280, 1440, 1680):
                pg.set_viewport_size({"width": w, "height": 900}); settle(pg)
                pg.evaluate("BARRA.setTab('file',{noFocus:true})"); settle(pg)
                check(pg, ("drawer", w))
                pg.evaluate("BARRA.show('file',{noFocus:true})"); settle(pg)
                check(pg, ("pinned", w))
                pg.evaluate("BARRA.close && BARRA.close()"); settle(pg)
        step("drawer open or pinned: headers stay on one row, nothing cut (1280, 1440, 1680)", drawer_states)

        def ipad():
            for w, h in ((1024, 1366), (1366, 1024), (768, 1024), (834, 1194), (1100, 900), (600, 900)):
                ctx = r.b.new_context(viewport={"width": w, "height": h}, has_touch=True, is_mobile=True, reduced_motion="reduce")
                q = ctx.new_page(); q.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
                q.goto(f"http://127.0.0.1:{r.port}/"); q.wait_for_selector("#pick", state="attached")
                try:
                    load(q, [D / "HR_DDA-Exploris-t30.mzML", D / "HR_DDA-Fusion-t30.mzML"], 4000, 4); setup(q)        # the session lives in the browser: a new context opens the files itself
                    check(q, ("ipad", w))
                    q.evaluate("BARRA.setTab('file',{noFocus:true})"); settle(q)
                    if w >= 1000 or q.evaluate(CHECK): check(q, ("ipad drawer", w))      # a narrow window with the drawer open may cover every panel: nothing to measure
                    q.set_viewport_size({"width": h, "height": w}); settle(q); check(q, ("ipad rotated", h))
                finally:
                    ctx.close()
        step("iPad 1024×1366, 1366×1024, 768, 834, 1100, 600 px wide (touch), drawer open, rotated: one row, nothing cut", ipad)

    print("\n".join(f"{n}: {s}" for n, s in steps))
    bad = [s for s in steps if s[1] != "ok"]
    for n, s in steps: print(("OK " if s == "ok" else "FAIL ") + n + (" " + s if s != "ok" else ""))
finally:
    r.close()
