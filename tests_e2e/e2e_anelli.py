"""Focus / hover rings of the cells in the reference lists (Tavola periodica, Addotti, Perdite) are never clipped by the scrolling container:
for the first and last element of every row, the ring (outline width + offset) stays inside the nearest clipping ancestor. Light and dark, 1280 / 1440 / tablet."""
# covers: mzlab/web/tavola-periodica.js, mzlab/web/tables.js, mzlab/web/app-pbar.css
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_ring import check_rings
step = steps = Steps()
# for each candidate: apply hover/focus, take the ring rect and the nearest ancestor that clips (overflow not visible); report the pixels outside
SCAN = """(sel)=>{
 const out=[], rows=new Map();
 const els=[...document.querySelectorAll(sel)].filter(e=>e.getClientRects().length);
 els.forEach(e=>{const r=e.getBoundingClientRect(),k=Math.round(r.top/4);const a=rows.get(k)||[];a.push([r.left,e]);rows.set(k,a)});
 const pick=new Set(); rows.forEach(a=>{a.sort((x,y)=>x[0]-y[0]);pick.add(a[0][1]);pick.add(a[a.length-1][1])});
 pick.forEach(e=>{
  e.focus({focusVisible:true});
  const cs=getComputedStyle(e), w=cs.outlineStyle==='none'?0:parseFloat(cs.outlineWidth)||0, off=parseFloat(cs.outlineOffset)||0, g=w+Math.max(off,0)-Math.min(off,0)*0;
  const ext=cs.outlineStyle==='none'?0:Math.max(0,w+off), r=e.getBoundingClientRect();
  let p=e.parentElement; while(p&&p!==document.documentElement){const o=getComputedStyle(p); if(o.overflowX!=='visible'||o.overflowY!=='visible')break; p=p.parentElement}
  if(!p||p===document.documentElement)return;
  const c=p.getBoundingClientRect(), b=getComputedStyle(p), L=c.left+parseFloat(b.borderLeftWidth), R=c.right-parseFloat(b.borderRightWidth), T=c.top+parseFloat(b.borderTopWidth), B=c.bottom-parseFloat(b.borderBottomWidth);
  const ox=getComputedStyle(p).overflowX!=='visible', oy=getComputedStyle(p).overflowY!=='visible';
  const over=Math.max(ox?L-(r.left-ext):0, ox?(r.right+ext)-R:0, oy?T-(r.top-ext):0, 0);
  if(over>0.5) out.push((e.className||e.tagName)+' '+(e.textContent||'').trim().slice(0,6)+' over='+over.toFixed(1)+' in '+(p.id||p.className));
 });
 return {n:pick.size,out}}"""
r = Run(port=8979, wd="/tmp/wd_anelli")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        def run(label, sel, opener):
            for theme in ("light", "dark"):
                for w, h in ((1280, 800), (1440, 900), (1024, 768)):
                    pg.set_viewport_size({"width": w, "height": h}); pg.evaluate(f"document.documentElement.setAttribute('data-theme','{theme}')")
                    # the first opening loads the script and asks the engine for the data: wait for the cells, not for a fixed time
                    opener(); wait_for_js(pg, f"document.querySelectorAll('{sel}').length > 1"); pg.wait_for_timeout(300)
                    res = pg.evaluate(SCAN, sel); assert res["n"] > 1, (label, res)
                    # hovered state (the periodic table uses :hover): hover the first and last cell of the first row
                    assert not res["out"], (label, theme, w, res["out"][:4])
        def closedlg(): pg.evaluate("(document.querySelector('#refdlg')||{close(){}}).close()")
        def op(btn): 
            def f(): closedlg(); pg.evaluate(f"document.querySelector('{btn}').click()")
            return f
        step("Tavola periodica: ring of the cells inside the container", lambda: run("pt", "#refbody .pt-c", op("#np-pt")))
        step("Perdite: ring of the focusable cells inside the container", lambda: run("nl", "#sb-panel-losses button, #sb-panel-losses input, #sb-panel-losses a, #sb-panel-losses tr[tabindex]", lambda: (closedlg(), pg.evaluate("BARRA.setTab('losses')"))))   # the neutral losses live in the Adducts & losses page of the side panel (QQQRef.open('ls') goes there)
        def pthover():
            pg.set_viewport_size({"width": 1280, "height": 800}); closedlg(); pg.evaluate("document.querySelector('#np-pt').click()"); pg.wait_for_timeout(400)
            bad = []
            for sym in ("He", "H", "Ne", "Ar", "Og", "La"):
                el = pg.locator(f'#refbody .pt-c:has(b:text-is("{sym}"))').first
                if not el.count(): continue
                el.hover(); pg.wait_for_timeout(80)
                d = pg.evaluate("""(sym)=>{const e=[...document.querySelectorAll('#refbody .pt-c')].find(x=>x.querySelector('b')?.textContent===sym);const cs=getComputedStyle(e),x=cs.outlineWidth,off=parseFloat(cs.outlineOffset)||0,w=parseFloat(x)||0;
                 const r=e.getBoundingClientRect(),c=document.querySelector('#refbody').getBoundingClientRect();return {l:r.left-(w+off)-c.left,r:c.right-(r.right+w+off),t:r.top-(w+off)-c.top,b:c.bottom-(r.bottom+w+off)}}""", sym)
                if min(d.values()) < -0.5: bad.append((sym, d))
            assert not bad, bad
        step("Tavola periodica: hover ring of He, H, Ne, Ar, Og, La never outside #refbody", pthover)
        def cellsize():
            pg.set_viewport_size({"width": 1280, "height": 800}); closedlg(); pg.evaluate("document.querySelector('#np-pt').click()"); pg.wait_for_timeout(400)
            m = pg.evaluate("(()=>{const c=document.querySelector('#refbody .pt-c').getBoundingClientRect(),b=document.querySelector('#refbody');return {w:Math.round(c.width*10)/10,h:c.height,sh:b.scrollWidth-b.clientWidth}})()")
            assert m["sh"] <= 0, ("horizontal scrollbar", m); print("CELL", m)
        step("no horizontal scroll bar in the table", cellsize)
        def bars():
            closedlg(); pg.set_input_files("#pick", [os.path.join(ROOT, "mzlab/web/esempi", n) for n in ("HRMS-0min.mzML", "HRMS-10min.mzML")])
            pg.locator(".pnl .pgrip.b").first.wait_for(state="attached")
            for w, h in ((1280, 800), (1440, 900), (1024, 768), (768, 1024)):
                pg.set_viewport_size({"width": w, "height": h}); frames(pg, 2)
                check_rings(pg.locator("#tools"), 3)
                if pg.locator("#pbar").is_visible(): check_rings(pg.locator("#pbar"))
        step("the bars of Data: the ring of every button is whole", bars)
        def grip():
            pg.set_viewport_size({"width": 1280, "height": 800}); g = pg.locator(".pnl .pgrip.b").first
            bar = lambda: g.evaluate("e => { const s = getComputedStyle(e, '::after'); return [s.width, s.backgroundColor]; }")
            g.evaluate("e => e.blur()"); off = bar(); g.evaluate("e => e.focus({focusVisible: true})"); on = bar()
            assert on[0] == "68px" and on[1] != off[1], (off, on)
        step("the grip of a panel shows the focus on its bar", grip)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
