"""3D viewer of the RT x m/z map (mappa3d.js, WebGL2): opened from the «Apri in 3D» button of the 2D panel on a low resolution file and on a high
resolution one: it draws, turns, changes representation, points and reads RT / m/z / intensity coherent with the 2D map, fixes a point that shows up in
the table of the 2D map, Esc closes and the focus goes back to the button."""
# covers: mzlab/web/mappa.js, mzlab/web/mappa3d.js, mzlab/web/mappa3d-data.js, mzlab/web/mappa3d-png.js, mzlab/web/grafici.js
import base64, sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_mappa3d.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
M = "E.panels.find(q=>q.type==='map')"
BTN = ".pnl.map [data-o=view][data-v='3d']"
D = synth("m3d")
r = Run(port=8838, wd="/tmp/wd_mappa3d")
INK = "(()=>{const c=document.querySelector('.m3d-gl');window.__m3d.frame();const o=document.createElement('canvas');o.width=c.width;o.height=c.height;const g=o.getContext('2d');g.drawImage(c,0,0);const d=g.getImageData(0,0,o.width,o.height).data;const s=new Set();for(let i=0;i<d.length;i+=4*97)s.add((d[i]>>4)+','+(d[i+1]>>4)+','+(d[i+2]>>4));return s.size})()"


def data_step(pg, tag):
    def data():
        ref = pg.evaluate("(()=>{const V=window.__m3d.V,c=[];for(let k=0;k<V.raw.length;k++)if(V.raw[k]>0)c.push(V.raw[k]);return c.sort((a,b)=>b-a).slice(0,100).map(v=>+v.toFixed(1))})()")
        pg.evaluate("document.querySelector('.m3d-gl').focus()"); pg.keyboard.press("t"); pg.wait_for_selector("#tdati[open]")
        got = pg.evaluate("[...document.querySelectorAll('#tdati tbody tr')].map(r=>+r.children[2].textContent)")
        assert got == ref and len(got) == min(100, len(ref)), (got[:5], ref[:5])
        pg.keyboard.press("Escape"); wait_for_js(pg, "!document.getElementById('tdati')")
        pg.evaluate("document.querySelector('.m3d-gl').focus()")
    step(f"{tag}: T on the 3D view: the 100 most intense cells kept while walking the grid, as a full sort gives them", data)


def honest(pg):
    # heights reach the true maximum (no percentile clipping) and the vertical axis has at least 3 labels
    r_ = pg.evaluate("""(()=>{const V=window.__m3d.V;let m=0;for(let i=0;i<V.raw.length;i++){const x=Math.abs(V.raw[i]);if(x>m)m=x}return {m,ref:V.refv,ticks:V.ticks.length,top:V.ticks[V.ticks.length-1].v,hs:window.__m3d.P.hs}})()""")
    assert abs(r_["ref"] - r_["m"]) <= 1e-6 * r_["m"], r_
    assert abs(r_["top"] - r_["m"]) <= 1e-6 * r_["m"] and r_["ticks"] >= 3, r_
    assert r_["hs"] == "sqrt", "square root is the default height scale"
    assert pg.evaluate("document.querySelector('.m3d-read').title").startswith("Height reference"), "the reference is logged"


def layout(pg):
    # calmer window: six groups of controls in view, the rest under a closed «More» that stays as it was left; the XIC and spectrum live in the side panel
    # (none over the scene, so no axis label hides under them); one hint line; the cursor starts on the highest cell
    vis = pg.evaluate("""(()=>{const m=document.querySelector('dialog.m3d [data-m=more]');
      return {open:m.open,
        help:document.querySelector('.m3d-help').textContent,helpH:document.querySelector('.m3d-help').getBoundingClientRect().height,
        side:document.querySelectorAll('.m3d-side .m3d-xic,.m3d-side .m3d-spc').length,scene:document.querySelectorAll('.m3d-main .m3d-xic,.m3d-main .m3d-spc').length}})()""")
    shown = [pg.locator(f"dialog.m3d [data-m={k}]").is_visible() for k in ["file", "ref", "mode", "hs", "thr", "bg", "v1"]]
    hidden = [pg.locator(f"dialog.m3d [data-m={k}]").is_visible() for k in ["rt0", "mz0", "apply", "ex", "asp", "pal", "lt", "fl", "pl", "sig", "hist"]]
    assert all(shown) and not any(hidden) and vis["open"] is False, (shown, hidden, vis)
    assert vis["help"] == "drag: rotate · ?: all gestures" and vis["helpH"] < 20, vis
    assert vis["side"] == 2 and vis["scene"] == 0, vis
    pg.click("dialog.m3d [data-m=more] > summary"); pg.locator("dialog.m3d [data-m=pal]").wait_for(state="visible")


def typed_step(pg, tag, hr):
    def typed():
        # typed like a person: click, select all, type, Tab; then Apply; the grid must follow both ranges
        r = pg.evaluate("window.__m3d.V.rt"); z = pg.evaluate("window.__m3d.V.mz")
        want = [r[0] + (r[1] - r[0]) * 0.25, r[0] + (r[1] - r[0]) * 0.75, z[0] + (z[1] - z[0]) * 0.25, z[0] + (z[1] - z[0]) * 0.75]
        for k, v in zip(["rt0", "rt1", "mz0", "mz1"], want):
            f = pg.locator(f"dialog.m3d [data-m={k}]"); f.click(); pg.keyboard.press("Control+A"); pg.keyboard.type(f"{v:.3f}"); pg.keyboard.press("Tab")
        pg.locator("dialog.m3d [data-m=apply]").click()
        wait_for_js(pg, f"Math.abs(window.__m3d.V.g.mz0-{want[2]})<1e-3*{want[2]}+0.6 && !document.querySelector('.m3d-msg')?.textContent")
        got = pg.evaluate("[window.__m3d.V.rt, window.__m3d.V.mz, window.__m3d.V.g.mz0, window.__m3d.V.g.mz1]")
        assert abs(got[1][0] - want[2]) < 1e-3 and abs(got[1][1] - want[3]) < 1e-3, (want, got)
        assert pg.evaluate("[+document.querySelector('dialog.m3d [data-m=mz0]').value, +document.querySelector('dialog.m3d [data-m=mz1]').value]") == [round(want[2], 3 if not hr else 4), round(want[3], 3 if not hr else 4)]
        pg.locator("dialog.m3d [data-m=sync]").click(); wait_for_js(pg, f"Math.abs(window.__m3d.V.mz[0]-{z[0]})<1e-6")
    step(f"{tag}: typed RT and m/z ranges followed by Apply are both applied", typed)


def defaults(pg, hr):
    layout(pg)
    # new-user defaults: slate palette, no floor map, background removed (low and high resolution); a stored choice survives a reopen
    d = pg.evaluate("({pal: document.querySelector('dialog.m3d [data-m=pal]').value, fl: document.querySelector('dialog.m3d [data-m=fl]').checked, bg: document.querySelector('dialog.m3d [data-m=bg]').checked, tip: document.querySelector('.m3d-read').title})")
    assert d["pal"] == "slate" and d["fl"] is False and d["bg"] is True, d
    assert ("Automatic defaults" in d["tip"]) and ("slate palette" in d["tip"]) and ("constant background removed" in d["tip"]), d
    if hr: scan_rows(pg, d["tip"])
    pg.select_option("dialog.m3d [data-m=pal]", "cividis"); pg.check("dialog.m3d [data-m=fl]"); pg.uncheck("dialog.m3d [data-m=bg]"); wait_for_js(pg, "window.__m3d.V.g.bg === false")
    pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('dialog.m3d')")
    pg.evaluate(M + ".el.scrollIntoView({block:'center'})"); pg.locator(BTN).click(); pg.wait_for_function("window.__m3d && window.__m3d.V.g && window.__m3d.V.Z", timeout=60000); wait_for_js(pg, INK + " > 4")   # a frame is drawn: the next steps project points
    d = pg.evaluate("({pal: document.querySelector('dialog.m3d [data-m=pal]').value, fl: document.querySelector('dialog.m3d [data-m=fl]').checked, bg: document.querySelector('dialog.m3d [data-m=bg]').checked})")
    assert d == {"pal": "cividis", "fl": True, "bg": False}, d
    assert pg.evaluate("document.querySelector('dialog.m3d [data-m=more]').open") is True, "the «More» group stays open once opened"


def scan_rows(pg, tip):
    # high resolution: as many RT rows as scans (up to the grid cap); a row between two scans that holds none repeats the scan before it, so no peak
    # is cut by an empty row; the default threshold is the 90th percentile of the signals when they carpet the grid; all of it is logged in the tooltip
    r_ = pg.evaluate("""(async()=>{const V=window.__m3d.V,g=V.g,rt=(await J(`api/scanlist?k=${V.k}&level=${V.lv}`)).rt.filter(t=>t>=V.rt[0]&&t<=V.rt[1]);
      const has=new Uint8Array(g.nrt);for(const t of rt)has[Math.min(g.nrt-1,Math.floor((t-V.rt[0])/(V.rt[1]-V.rt[0])*g.nrt))]=1;
      const first=has.indexOf(1),last=has.lastIndexOf(1);let gaps=0,same=0,prev=first;
      for(let i=first+1;i<last;i++){if(has[i]){prev=i;continue}gaps++;let eq=1;for(let j=0;j<g.nmz;j++)if(V.raw[i*g.nmz+j]!==V.raw[prev*g.nmz+j]){eq=0;break}same+=eq}
      let nz=0;for(const x of V.raw)if(x>0)nz++;
      return {scans:rt.length,nrt:g.nrt,gaps,same,held:V.held,auto:V.auto,fill:nz/V.raw.length,thr:+document.querySelector('dialog.m3d [data-m=thr]').value}})()""")
    assert r_["nrt"] == max(2, min(1024, r_["scans"])), r_
    assert r_["held"] == r_["gaps"] == r_["same"], r_
    assert ("RT rows without a scan" in tip) == (r_["held"] > 0), (tip, r_)
    if r_["auto"] is not None:
        assert r_["fill"] > 0.04 and 0 < r_["auto"] <= 0.5 and abs(r_["thr"] - r_["auto"] * 100) <= 0.06 * r_["auto"] * 100 and "threshold at the 90th percentile" in tip, (tip, r_)
    else:
        assert "90th percentile" not in tip, tip


def helpers(pg):
    # mappa3d-data.js on its own: a row without a scan repeats the row before, the ends stay empty; a tick label sits past the outer end of its tick, whichever way the tick points
    r_ = pg.evaluate("""(async()=>{const m=await import('./static/mappa3d-data.js');
      const raw=new Float32Array([0,0, 1,2, 0,0, 0,0, 3,4, 0,0]),n=m.holdScans(raw,6,2,[0.25,0.95,5],0,1.2);
      const calls=[],c={beginPath(){},moveTo(){},lineTo(){},stroke(){},measureText:s=>({width:6*s.length}),fillText(s,x,y){calls.push([s,x,y,this.textAlign])},textAlign:'',textBaseline:'',fillStyle:''};
      m.floorAxis(c,[{txt:'200',q:[100,100],q2:[90,100]},{txt:'400',q:[100,160],q2:[90,160]}],'m/z',[100,130],[90,130],'#000');
      m.floorAxis(c,[{txt:'5',q:[100,100],q2:[100,110]},{txt:'10',q:[200,100],q2:[200,110]},{txt:'6',q:[110,100],q2:[110,110]}],'RT',[150,100],[150,110],'#000');
      return {n,raw:[...raw],scans:m.scansIn([0.25,0.95,5],0,1.2),calls,base:c.textBaseline}})()""")
    assert r_["n"] == 2 and r_["raw"] == [0, 0, 1, 2, 1, 2, 1, 2, 3, 4, 0, 0] and r_["scans"] == 2, r_
    c = {x[0]: x for x in r_["calls"]}
    assert c["200"][1] < 90 and c["200"][3] == "right" and c["400"][1] < 90 and c["m/z"][1] < c["200"][1] - 18, c       # ticks point left: labels left of the tick ends, the title past the labels
    assert c["5"][2] > 110 and c["5"][3] == "center" and c["10"][2] > 110 and "6" not in c and c["RT"][2] > c["5"][2] + 8, c  # ticks point down; a label too close to its neighbour is dropped
    assert r_["base"] == "alphabetic", r_
    # the smoothing adds the same products in the same order as its plain definition, on a grid with empty rows; the contour lines are closed around one peak
    ok = pg.evaluate("""(async()=>{const m=await import('./static/mappa3d-data.js'),nx=23,ny=31,Z=new Float32Array(nx*ny);for(let i=0;i<Z.length;i++)if(Math.floor(i/ny)%4)Z[i]=((i*7919)%97)/97*(i%5?1:-1);
      const plain=s=>{const r=Math.ceil(3*s),k=new Float32Array(2*r+1),t=new Float32Array(Z.length),o=new Float32Array(Z.length),c=(v,n)=>Math.min(n-1,Math.max(0,v));let sum=0;
        for(let i=-r;i<=r;i++){k[i+r]=Math.exp(-i*i/(2*s*s));sum+=k[i+r]}for(let i=0;i<k.length;i++)k[i]/=sum;
        for(let i=0;i<nx;i++)for(let j=0;j<ny;j++){let a=0;for(let d=-r;d<=r;d++)a+=k[d+r]*Z[i*ny+c(j+d,ny)];t[i*ny+j]=a}
        for(let i=0;i<nx;i++)for(let j=0;j<ny;j++){let a=0;for(let d=-r;d<=r;d++)a+=k[d+r]*t[c(i+d,nx)*ny+j];o[i*ny+j]=a}return o};
      const blur=[0.5,1,2.5,4].every(s=>{const a=plain(s),b=m.blur(Z,nx,ny,s);return a.every((v,i)=>Object.is(v,b[i]))});
      const P=new Float32Array(25);P[12]=1;const L=m.floorLines(P,5,5,null,1),ends={};for(let i=0;i<L.length;i+=6){const q=L[i].toFixed(5)+','+L[i+2].toFixed(5);ends[q]=(ends[q]||0)+1}
      return {blur,points:L.length/6,twice:Object.values(ends).every(n=>n===2)}})()""")
    assert ok == {"blur": True, "points": 6 * 8, "twice": True}, ok


def viewer(pg, tag, hr):
    def opens():
        pg.evaluate(M + ".el.scrollIntoView({block:'center'})"); frames(pg, 3)
        assert pg.locator(BTN).count() == 1
        pg.locator(BTN).click()
        pg.wait_for_function("document.querySelector('dialog.m3d[open]') && window.__m3d && window.__m3d.V.g && window.__m3d.V.Z", timeout=60000); wait_for_js(pg, INK + " > 6")
        assert pg.evaluate("document.querySelector('dialog.m3d').matches(':modal')")
        assert pg.evaluate(INK) > 6, "the canvas draws something"
        # the read-out cursor starts on the highest cell of the region
        c = pg.evaluate("(()=>{const V=window.__m3d.V;let b=-1,x=0;for(let k=0;k<V.raw.length;k++){const a=Math.abs(V.raw[k]);if(a>x){x=a;b=k}}return [[V.cur.i,V.cur.j],[Math.floor(b/V.g.nmz),b%V.g.nmz]]})()")
        assert c[0] == c[1], c
        pg.screenshot(path=SH + f"m3d_{tag}_surf.png")
    step(f"{tag}: «Open in 3D» opens the modal viewer and the surface draws", opens)
    def close_controls():
        side = pg.locator("dialog.m3d [data-m=close]")
        corner = pg.locator("dialog.m3d > .cl-x")
        toggle = pg.locator("dialog.m3d [data-m=tog]")
        assert side.is_visible() and not corner.is_visible()
        toggle.click()
        assert corner.is_visible() and not side.is_visible()
        corner.click(trial=True)  # the panel toggle cannot cover the close button
        toggle.click()
        assert side.is_visible() and not corner.is_visible()
    step(f"{tag}: one reachable close control with and without the sidebar", close_controls)
    def region():
        a = pg.evaluate("[window.__m3d.V.rt, window.__m3d.V.mz]"); z = pg.evaluate(f"[{M}._a.x0,{M}._a.x1,{M}._a.y0,{M}._a.y1]")
        assert abs(a[0][0] - z[0]) < 1e-6 and abs(a[0][1] - z[1]) < 1e-6 and abs(a[1][0] - z[2]) < 1e-6 and abs(a[1][1] - z[3]) < 1e-6, (a, z)
        g = pg.evaluate("[window.__m3d.V.g.nrt, window.__m3d.V.g.nmz, window.__m3d.V.g.log]")
        assert g[0] <= 1024 and g[1] <= 1024 and g[0] > 2 and g[1] > 2 and bool(g[2]) == hr, g
    step(f"{tag}: region of the 2D map, grid up to 1024 and cells in ppm only in high resolution", region)
    def rotate():
        box = pg.locator(".m3d-gl").bounding_box(); cx, cy = box["x"] + box["width"] * 0.4, box["y"] + box["height"] * 0.5
        az0 = pg.evaluate("window.__m3d.V.cam.az"); pg.mouse.move(cx, cy); pg.mouse.down(); pg.mouse.move(cx + 120, cy + 20, steps=6); pg.mouse.up(); wait_for_js(pg, f"window.__m3d.V.cam.az !== {az0}")
        assert pg.evaluate("window.__m3d.V.cam.az") != az0
        d0 = pg.evaluate("window.__m3d.V.cam.d"); pg.mouse.move(cx, cy); pg.mouse.wheel(0, -300); wait_for_js(pg, f"window.__m3d.V.cam.d < {d0}")
        assert pg.evaluate("window.__m3d.V.cam.d") < d0
        pg.keyboard.press("1"); wait_for_js(pg, "window.__m3d.V.cam.el > 80"); assert pg.evaluate("window.__m3d.V.cam.el") > 80
        pg.keyboard.press("2"); wait_for_js(pg, "window.__m3d.V.cam.el === 0"); assert pg.evaluate("window.__m3d.V.cam.el") == 0
        pg.keyboard.press("r"); wait_for_js(pg, "window.__m3d.V.cam.az === 35 && window.__m3d.V.cam.el === 32")          # the reset view is set at once (nothing animates the camera); counting frames timed out where a frame of the big surface takes seconds
    step(f"{tag}: drag rotates, wheel zooms, keys 1-2 and R", rotate)
    def modes():
        modes = ["fall", "cont", "surf"] + (["sticks"] if hr else [])
        for m in modes:
            pg.select_option("dialog.m3d [data-m=mode]", m)
            if m == "sticks": wait_for_js(pg, "window.__m3d.V.pts && window.__m3d.V.pts.n > 0")
            wait_for_js(pg, INK + " > 4")
            assert pg.evaluate(INK) > 4, m
            pg.screenshot(path=SH + f"m3d_{tag}_{m}.png")
        dis = pg.evaluate("document.querySelector('dialog.m3d [data-m=mode] [value=sticks]').disabled")
        assert dis == (not hr), "sticks only for high resolution"
        if hr:
            n = pg.evaluate("window.__m3d.V.pts && window.__m3d.V.pts.n"); assert n and n > 0 and n <= 200000, n
    step(f"{tag}: waterfall, contours, surface" + (", sticks" if hr else "; sticks disabled"), modes)
    step(f"{tag}: height reference = true maximum, axis has 0, round values and the maximum", lambda: (honest(pg), defaults(pg, hr)))
    def point():
        # the highest cell of the grid (a true needle now, no flat top): aim at 90 % of its height, on its flank, move there, read it
        c = pg.evaluate("""(()=>{const m=window.__m3d,V=m.V,g=V.g;let b=-1,bi=0;for(let i=0;i<V.raw.length;i++)if(V.raw[i]>b){b=V.raw[i];bi=i}
          const i=Math.floor(bi/g.nmz),j=bi%g.nmz,q=m.project(m.px(i),m.heightAt(i,j)*0.9*m.box().y,m.pz(j)),r=document.querySelector('.m3d-gl').getBoundingClientRect();
          return {x:r.left+q[0],y:r.top+q[1],i,j,v:b,rt:m.rtAt(i),mz:m.mzAt(j)}})()""")
        pg.mouse.move(c["x"], c["y"])
        wait_for_js(pg, f"(()=>{{const c=window.__m3d.V.cur;return !!c&&Math.abs(c.i-{c['i']})<=2&&Math.abs(c.j-{c['j']})<=2}})()")
        cur = pg.evaluate("window.__m3d.V.cur")
        assert abs(cur["i"] - c["i"]) <= 2 and abs(cur["j"] - c["j"]) <= 2, (cur, c)
        txt = pg.inner_text(".m3d-read"); assert "RT" in txt and "m/z" in txt, txt
        # coherent with the 2D map: the highest cell of the region has the same value in the 2D map at the same RT and m/z
        v2 = pg.evaluate(f"MAPPA.valueAt({M}, {c['rt']}, {c['mz']})")
        assert v2 is not None and abs(v2 - c["v"]) / c["v"] < 0.02 or v2 >= c["v"] * 0.98, (v2, c)
        assert pg.locator(".m3d-xic").count() == 1 and pg.locator(".m3d-spc").count() == 1
        pg.screenshot(path=SH + f"m3d_{tag}_point.png")
    step(f"{tag}: pointing reads RT, m/z and intensity coherent with the 2D map", point)
    def fix():
        n0 = pg.evaluate(f"MAPPA.pts({M}).length")
        c = pg.evaluate("""(()=>{const m=window.__m3d,V=m.V,g=V.g;let b=-1,bi=0;for(let i=0;i<V.raw.length;i++)if(V.raw[i]>b){b=V.raw[i];bi=i}
          const i=Math.floor(bi/g.nmz),j=bi%g.nmz,q=m.project(m.px(i),m.heightAt(i,j)*0.9*m.box().y,m.pz(j)),r=document.querySelector('.m3d-gl').getBoundingClientRect();return [r.left+q[0],r.top+q[1]]})()""")
        pg.mouse.click(c[0], c[1]); wait_for_js(pg, "window.__m3d.V.cur != null"); pg.evaluate("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))"); assert pg.evaluate(f"MAPPA.pts({M}).length") == n0, "a click alone only fixes the point"
        pg.evaluate(f"MAPPA.st({M}).mark = true")                                                # «Mark» on: the click adds it
        pg.mouse.click(c[0], c[1]); pg.wait_for_function(f"MAPPA.pts({M}).length==={n0 + 1}", timeout=10000)
    step(f"{tag}: a click fixes a point (same list as the 2D map)", fix)
    def keys():
        i0 = pg.evaluate("window.__m3d.V.cur.i"); pg.keyboard.press("ArrowRight"); wait_for_js(pg, f"window.__m3d.V.cur.i === {i0 + 1}")
        assert pg.evaluate("window.__m3d.V.cur.i") == i0 + 1 and pg.evaluate("window.__m3d.V.plane") is True
        pg.fill("dialog.m3d [data-m=ti]", "5"); pg.dispatch_event("dialog.m3d [data-m=ti]", "input"); wait_for_js(pg, "window.__m3d.V.cur.i === 5")
        assert pg.evaluate("window.__m3d.V.cur.i") == 5
    step(f"{tag}: arrows and the time slider move the cursor and the plane", keys)
    data_step(pg, tag); typed_step(pg, tag, hr)
    def closes():
        pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('dialog.m3d')")
        assert pg.evaluate("!document.querySelector('dialog.m3d')")
        assert pg.evaluate("document.activeElement && document.activeElement.dataset && document.activeElement.dataset.o==='view'"), "the focus goes back to the button"
        assert pg.locator(".pnl.map .mztab tbody tr").count() >= 1, "the point is in the table of the 2D map"
    step(f"{tag}: Esc closes, the focus goes back to the button, the point is in the 2D table", closes)


try:
    with sync_playwright() as p:
        b = p.chromium.launch(); r.b = b
        pg = b.new_context(locale="it-IT", viewport={"width": 1440, "height": 950}).new_page()
        pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg.goto(f"http://127.0.0.1:{r.port}/"); ready(pg)
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML"), str(EX / "FullScan-30min.mzML")]); wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length>=2")
        pg.click("#opbtn"); ready(pg)
        pg.click("#np-map"); ready(pg)
        viewer(pg, "lr", False)
        def diff():
            pg.evaluate(M + ".el.scrollIntoView({block:'center'})"); pg.locator(BTN).click()
            pg.wait_for_function("window.__m3d && window.__m3d.V.g", timeout=60000)
            k = pg.evaluate("E.files.filter(f=>f.kind==='full')[1].k")
            pg.select_option("dialog.m3d [data-m=ref]", str(k)); pg.wait_for_function("window.__m3d.V.signed===true && window.__m3d.V.g.ref!==undefined", timeout=60000)
            wait_for_js(pg, INK + " > 4")
            assert pg.evaluate(INK) > 4
            pg.screenshot(path=SH + "m3d_lr_diff.png")
            pg.check("dialog.m3d [data-m=bg]"); pg.wait_for_function("window.__m3d.V.g.bg===true", timeout=60000)
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('dialog.m3d')")
            pg.evaluate("localStorage.removeItem('mzlab.map')")
        step("lr: comparison A - B (signed heights) and constant background removed", diff)
        # the PNG from a dark page: white, with a caption of the file chosen in the viewer; the viewer stays dark
        def png():
            pg.evaluate("document.documentElement.dataset.theme='dark'"); pg.evaluate(M + ".el.scrollIntoView({block:'center'})"); pg.locator(BTN).click()
            pg.wait_for_function("window.__m3d && window.__m3d.V.g", timeout=60000)
            f = pg.evaluate(f"(()=>{{const f=E.files.find(f=>f.kind==='full'&&f.k!==window.__m3d.V.k);return [f.k,f.label]}})()")
            pg.evaluate("window.__m3d.V.g=null"); pg.select_option("dialog.m3d [data-m=file]", str(f[0])); pg.wait_for_function("window.__m3d.V.g", timeout=60000)
            assert f[1] in pg.inner_text(".m3d-read"), "the read-out names the file chosen in the viewer"
            view = "(()=>{const c=document.querySelector('.m3d-gl');window.__m3d.frame();const o=document.createElement('canvas');o.width=o.height=1;const g=o.getContext('2d');g.drawImage(c,0,0);return [c.width,c.height,...g.getImageData(0,0,1,1).data]})()"
            before = pg.evaluate(view); assert max(before[2:5]) < 100, before
            if not pg.evaluate("document.querySelector('dialog.m3d [data-m=more]').open"): pg.click("dialog.m3d [data-m=more] > summary")
            with pg.expect_download() as d: pg.click("dialog.m3d [data-m=png]")
            assert d.value.suggested_filename == f"{f[1]}_3d.png", d.value.suggested_filename
            path = SH + "m3d_png_dark.png"; d.value.save_as(path)
            got = pg.evaluate("""async (b64)=>{const V=window.__m3d.V,i=await createImageBitmap(new Blob([Uint8Array.from(atob(b64),c=>c.charCodeAt(0))])),o=document.createElement('canvas');o.width=i.width;o.height=i.height;
              const g=o.getContext('2d');g.drawImage(i,0,0);const w=i.width,k=w/V.W,strip=g.getImageData(0,0,w,Math.round(20*k)).data;let ink=0;for(let n=0;n<strip.length;n+=4)if(strip[n]<120)ink++;
              return {corners:[[0,0],[w-1,0],[0,i.height-1],[w-1,i.height-1]].map(([x,y])=>[...g.getImageData(x,y,1,1).data]),ink,more:i.height/k-V.H}}""", base64.b64encode(open(path, "rb").read()).decode())
            assert all(c == [255, 255, 255, 255] for c in got["corners"]), got
            assert got["ink"] > 50 and got["more"] > 20, got
            assert pg.evaluate(view) == before, "the viewer keeps its size and theme"
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('dialog.m3d')"); pg.evaluate("delete document.documentElement.dataset.theme")
        step("lr: the PNG of a dark page is white, with its caption and the name of the chosen file", png)
        # old keys of the previous 3D view are ignored without errors
        def oldkeys():
            pg.evaluate("localStorage.setItem('mzlab.map', JSON.stringify({t3pal:'cividis',t3sig:2,t3thr:.1}))"); pg.reload(); ready(pg)
            assert not r.errs, r.errs
        step("old t3* keys of mzlab.map are ignored", oldkeys)
        b.close()
    r.close(); r2 = Run(port=8839, wd="/tmp/wd_mappa3d_hr")
    with sync_playwright() as p:
        pg = r2.page(p); pg.set_viewport_size({"width": 1440, "height": 950})
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        pg.evaluate("setTab('full',true)"); ready(pg)
        pg.evaluate("reveal(addPanel('map', { k: E.files.find(f => f.kind === 'full').k }))"); ready(pg); wait_for_js(pg, M + " && " + M + "._a")
        viewer(pg, "hr", True)
        step("3D helpers: scan rows held, tick labels past the tick ends", lambda: helpers(pg))
    r2.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for s in steps: print(" ", s)
r.report()
