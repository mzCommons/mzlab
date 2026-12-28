"""Block 1 (prompt 3): integrations never overlap, select/delete one peak, Ctrl+Z, border drag stops at the neighbour, table x button."""
# covers: mzlab/web/area-copia.js, mzlab/web/integra-zero.js, mzlab/web/barre-maniglie.js, mzlab/web/grafici.js, mzlab/web/picchi.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
XP = "E.panels.find(p=>p.type==='xic')"
r = Run(port=8883, wd="/tmp/wd83")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15")]); pg.wait_for_selector("text=Load data")
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]})"); wait_for_js(pg, f"!!({XP}&&{XP}._a&&{XP}._a.sr&&{XP}._a.sr.length)")
        pg.evaluate(f"(()=>{{const p={XP};setActive(p);p.imode=null;p.intf=p._a.sr[0].key;p.el.scrollIntoView({{block:'center'}})}})()"); frames(pg, 2)
        def n(): return pg.evaluate(f"{XP}.ints.length")
        def add(a, b): return pg.evaluate(f"(()=>{{const p={XP};return addInt(p,p._a.sr.find(s=>s.key==='{KEY}')||p._a.sr[0],{a},{b})}})()")
        KEY = pg.evaluate(f"{XP}._a.sr[0].key")
        def xy(x, below=25):
            return pg.evaluate(f"(()=>{{const p={XP},a=p._a,s=a.sr[0],q=p.cv.getBoundingClientRect(),i=nearIdx(s.x,{x});return {{x:q.left+a.X({x}),y:Math.min(q.top+a.H-M.b-4,q.top+a.Y(a.U(s,s.ys[i]))+{below}),yb:q.top+a.H-M.b-4}}}})()")
        def free():
            assert add(13.9, 14.6) is True and n() == 1
        step("first integration accepted", free)
        def refused():
            assert add(14.3, 15.0) is False and n() == 1, "overlap must be refused"
            t = pg.evaluate("document.querySelector('#qnote')&&!document.querySelector('#qnote').hidden?document.querySelector('#qnote').textContent:''")
            assert "already an integrated peak" in t, t
        step("overlapping integration refused with a notice", refused)
        def auto_in():
            pg.evaluate(f"(()=>{{const p={XP};autoInt(p,p._a.sr[0],14.3)}})()"); assert n() == 1
        step("automatic integration inside an integrated peak refused", auto_in)
        def touch():
            assert add(14.6, 15.2) is True and n() == 2
            assert pg.evaluate(f"(()=>{{const i={XP}.ints;return Math.abs(i[0].b-i[1].a)<1e-9}})()"), "shared border"
        step("adjacent peak accepted, shared border", touch)
        def drag():
            assert add(15.6, 16.2) is True
            # The first results card scrolls on the next frame. Measure after it opens.
            pg.locator("#manint-h").wait_for(state="visible")
            frames(pg, 3)
            c = xy(15.6); y = c["yb"] - 30
            pg.mouse.move(c["x"], y); pg.mouse.down()
            t = xy(14.0); pg.mouse.move(t["x"], y, steps=8); pg.mouse.up(); frames(pg, 3)
            a = pg.evaluate(f"{XP}.ints[2].a"); print("C.a after drag", a)
            nb = pg.evaluate(f"{XP}.ints.filter((_, k) => k !== 2).map(i => i.b)")
            assert abs(a - 15.2) < 0.02 and any(abs(a - x) < 1e-9 for x in nb), (a, nb)      # the edge of the neighbour, which sits on a sample (addInt snaps to the samples the engine integrates from)
        step("dragging a border stops at the neighbouring peak", drag)
        def sel_del():
            c = xy(14.3, 30); pg.mouse.click(c["x"], c["yb"] - 6); wait_for_js(pg, f"{XP}.isel!=null")
            sid = pg.evaluate(f"{XP}.isel"); bid = pg.evaluate(f"{XP}.ints[0].id"); assert sid == bid, (sid, bid)
            pg.keyboard.press("Delete"); wait_for_js(pg, f"{XP}.ints.length===2")
            assert n() == 2 and pg.evaluate(f"{XP}.ints.every(i=>i.id!=={bid})")
            pg.keyboard.press("Control+z"); wait_for_js(pg, f"{XP}.ints.length===3"); assert n() == 3
        step("click selects a peak, Delete removes it, Ctrl+Z brings it back", sel_del)
        def on_cursor():
            pg.evaluate(f"(()=>{{const p={XP};p.isel=null;p.cur=14.3;draw(p)}})()"); frames(pg, 2)
            c = xy(14.3); pg.mouse.click(c["x"], c["yb"] - 6); frames(pg, 2)
            assert pg.evaluate(f"{XP}.isel===({XP}.ints.find(i=>i.a<14.3&&14.3<i.b)||{{}}).id"), "a click on the vertical line chooses the peak under it"
            f = xy(13.0); c = xy(14.3); pg.evaluate(f"{XP}.isel=null"); pg.mouse.move(c["x"], c["yb"] - 6); pg.mouse.down(); pg.mouse.move(f["x"], c["yb"] - 6, steps=5); pg.mouse.up(); frames(pg, 2)
            assert pg.evaluate(f"{XP}.isel==null&&Math.abs({XP}.cur-13)<0.05"), "a drag of the line only moves it"
        step("a click on the vertical line chooses the peak under it, a drag moves the line", on_cursor)
        def order():
            pg.evaluate(f"(()=>{{const p={XP};pushZh(p);p.zoom=[13,17];draw(p);p.isel=p.ints[0].id}})()"); pg.keyboard.press("Backspace"); wait_for_js(pg, f"{XP}.ints.length===2")
            assert n() == 2 and pg.evaluate(f"{XP}.zoom") == [13, 17], "Backspace with a selected peak removes it, not the zoom"
            pg.keyboard.press("Control+z"); wait_for_js(pg, f"{XP}.ints.length===3"); assert n() == 3 and pg.evaluate(f"{XP}.zoom") == [13, 17]
            pg.keyboard.press("Control+z"); wait_for_js(pg, f"{XP}.zoom==null"); assert pg.evaluate(f"{XP}.zoom") is None
        step("Ctrl+Z undoes the last action, integration or zoom", order)
        def gesture():
            n0 = n()
            pg.evaluate(f"(()=>{{const p={XP};HISTORY.group(()=>{{pushIh(p);p.ints.pop();pushIh(p);p.ints.pop()}});draw(p)}})()")
            assert n() == n0 - 2, n()
            pg.keyboard.press("Control+z"); wait_for_js(pg, f"{XP}.ints.length==={n0}"); assert n() == n0, "one Ctrl+Z undoes the whole grouped gesture"
            pg.keyboard.press("Control+Shift+z"); wait_for_js(pg, f"{XP}.ints.length==={n0 - 2}")
            pg.keyboard.press("Control+z"); wait_for_js(pg, f"{XP}.ints.length==={n0}")
        step("a grouped gesture is one undo step", gesture)
        def menu():
            labs = pg.evaluate(f"(()=>{{const p={XP};return intMenuItems(p,14.9,null,0).map(i=>i.label||i)}})()")
            assert labs[0] == "Delete integration" and "Delete all integrations in panel" in labs, labs
        step("context menu: delete this one first, then all", menu)
        def opencard():
            wait_for_js(pg, "!!document.querySelector('#manint-h')", timeout=60000)
            pg.evaluate("(h => { if (h.getAttribute('aria-expanded') !== 'true') h.click(); })(document.querySelector('#manint-h'))")
        def table():
            opencard(); wait_for_js(pg, "document.querySelectorAll('#manint-x button[data-xdel]').length===3", timeout=60000)
            pg.locator("#manint-x button[data-xdel]").first.click(); wait_for_js(pg, "document.querySelectorAll('#manint-x button[data-xdel]').length===2", timeout=60000)
            assert pg.locator("#manint-x button[data-xdel]").count() == 2 and n() == 2
        step("card: × deletes the row and the peak from the graph", table)
        def legacy():      # a record of an earlier session that overlaps another one still loads and is listed (new ones are refused by intClash)
            pg.evaluate(f"(()=>{{const p={XP},i=p.ints[0];p.ints.push({{...i,id:E.seq++,a:i.a+0.1,b:i.b+0.1}});draw(p)}})()"); wait_for_js(pg, "document.querySelectorAll('#manint-x tbody tr').length===3", timeout=60000)
        step("old overlapping integrations load and are listed", legacy)
        pg.screenshot(path="tests_e2e/shots/integrazioni.png")
        def outside():
            pg.evaluate(f"{XP}.el.scrollIntoView({{block:'center'}})")
            frames(pg, 4)
            end = f"Math.max(...{XP}.ints.map(i => i.b))"
            before = pg.evaluate(end)
            start = xy(before)
            target = xy(before + 0.5)
            canvas = pg.locator(".pnl.xic canvas").first
            y = start["yb"] - 30
            scroll = pg.evaluate("scrollY")
            pg.mouse.move(start["x"], start["yb"] - 30)
            pg.mouse.down()
            canvas.evaluate("cv => scrollBy(0, -cv.getBoundingClientRect().height)")
            frames(pg, 3)
            assert canvas.bounding_box()["y"] > y
            pg.mouse.move(target["x"], y)
            pg.mouse.up()
            frames(pg, 3)
            after = pg.evaluate(end)
            assert after > before + 0.4
            pg.evaluate("top => scrollTo(0, top)", scroll)
            frames(pg, 3)
            canvas.evaluate("""cv => cv.addEventListener('pointerdown', e => {
                window.borderPointer = e.pointerId;
            }, {once:true})""")
            start = xy(after)
            y = start["yb"] - 30
            pg.mouse.move(start["x"], y)
            pg.mouse.down()
            assert canvas.evaluate("cv => cv.hasPointerCapture(window.borderPointer)")
            canvas.evaluate("""cv => cv.dispatchEvent(new PointerEvent('pointercancel',
                {pointerType:'mouse', pointerId:window.borderPointer}))""")
            pg.mouse.move(target["x"] + 25, y)
            pg.mouse.up()
            assert pg.evaluate(end) == after
            assert not canvas.evaluate("cv => cv.hasPointerCapture(window.borderPointer)")
            pg.mouse.move(start["x"], y)
            pg.mouse.down()
            pg.mouse.move(xy(before)["x"], y)
            pg.mouse.up()
            assert abs(pg.evaluate(end) - before) < 0.02
        step("dragging a border continues outside the canvas", outside)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for nme, st in steps: print(("OK   " if st == "ok" else "FAIL ") + nme + ("" if st == "ok" else "  " + st))
r.report()
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
