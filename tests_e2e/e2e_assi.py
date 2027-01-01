"""Block A (charts): fixed m/z axis of the spectrum, lock = y only, zoom box / lines on the axes, no 'y x10', Excel on the TIC, XIC under its spectrum."""
# covers: mzlab/web/spettro.js, mzlab/web/grafici.js, mzlab/web/picchi.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
SPEC = "E.panels.find(p=>p.type==='spec'&&p.link!=null)"
CH = "E.panels.find(p=>p.type==='chrom'&&p.tab==='full')"
r = Run(port=8872, wd="/tmp/wd72")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15")]); wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length >= 2")
        pg.click("text=Load data"); ready(pg)
        def short_axes():
            pg.evaluate("""() => {
              const g = document.createElement("canvas").getContext("2d"), saved = window.QTZ;
              try {
                for (const scale of [1, 1.5]) {
                  window.QTZ = scale;
                  for (const [max, opts] of [[7, {}], [1e7, {log: true, lo: 1}], [120, {tickMax: 100}], [6, {ymin: -1}]]) {
                    const {yt, Y} = axes(g, 460, M.t + 68 + M.b, 0, 10, max, String, opts);
                    if (yt.length < 2 || yt.some((t, i) => i && Y(yt[i - 1]) - Y(t) < 16 * scale - 1e-6))
                      throw Error("Y tick spacing " + scale + " " + yt);
                    if (opts.tickMax && yt.some(t => t > opts.tickMax)) throw Error("Above 100%");
                    if (opts.ymin && !yt.includes(0)) throw Error("Missing zero");
                    if (Math.abs(Y(max) - M.t) > 1e-6) throw Error("Scale changed");
                  }
                }
                window.QTZ = 1;
                const {yt} = axes(g, 460, M.t + 224 + M.b, 0, 10, 7, String, {});
                if (yt.join() !== "0,1,2,3,4,5,6,7") throw Error("Tall plot lost ticks " + yt);
              } finally { window.QTZ = saved; }
            }""")
        step("short panels keep linear and log labels apart at both text sizes", short_axes)
        def y_title():
            pg.evaluate("""() => {
              const g = document.createElement("canvas").getContext("2d"), saved = window.QTZ, draw = g.fillText, want = "Relative intensity (%)";
              let seen;
              g.fillText = function (t, x, y) { if (String(t).endsWith("(%)")) seen = [t, this.getTransform().f, this.measureText(t).width]; return draw.call(this, t, x, y); };
              try {
                for (const scale of [1, 1.5]) for (const H of [60, 90, 130, 160, 200, 400]) {
                  window.QTZ = scale; seen = null;
                  frame(g, 460, H, [], [], "", want);
                  g.resetTransform();
                  const [t, mid, w] = seen, at = [scale, H, t, mid, w];
                  if (mid - w / 2 < 0 || mid + w / 2 > H) throw Error("Title outside the canvas " + at);
                  g.font = fpx(12);
                  if (g.measureText(want).width <= H - 4 && t !== want) throw Error("Title cut with room to spare " + at);
                  if (t !== want && !t.includes("… (%)") && t !== "(%)") throw Error("Cut title lost its unit " + at);
                }
              } finally { window.QTZ = saved; }
            }""")
        step("the y axis title stays inside the canvas of a short panel", y_title)
        def rect(expr):   # canvas rectangle + margins of a panel
            return pg.evaluate(f"(()=>{{const p={expr},r=p.cv.getBoundingClientRect();p.el.scrollIntoView({{block:'center'}});const q=p.cv.getBoundingClientRect();return {{l:q.left,t:q.top,w:q.width,h:q.height,M:M}}}})()")
        def pt(expr, xs, ys):  # pixel of axis values
            return pg.evaluate(f"(()=>{{const p={expr},q=p.cv.getBoundingClientRect();return {{x:q.left+p._a.X({xs}),y:q.top+p._a.Y({ys})}}}})()")
        pg.evaluate(f"(()=>{{const p={CH};p.el.scrollIntoView({{block:'center'}})}})()"); frames(pg, 3)
        c = pt(CH, "14.3", "0"); pg.mouse.click(c["x"], c["y"] - 40); wait_for_js(pg, SPEC + "._a"); ready(pg)
        def x_fixed():
            a = pg.evaluate(f"(()=>{{const s={SPEC};return {{x0:s._a.x0,x1:s._a.x1,f:s._a.full}}}})()")
            assert a["x0"] == a["f"][0] and a["x1"] == a["f"][1], a
            for rt in (13.0, 15.5, 18.0):
                c = pt(CH, str(rt), "0"); pg.mouse.click(c["x"], c["y"] - 40); ready(pg)
                b = pg.evaluate(f"(()=>{{const s={SPEC};return {{x0:s._a.x0,x1:s._a.x1}}}})()")
                assert abs(b["x0"] - a["x0"]) < 1 and abs(b["x1"] - a["x1"]) < 1, (a, b)      # the axis is the range of the FILE: another file of the series (synthetic ones differ by a few mDa) may differ slightly
        step("spectrum: x axis is the same for every scan (whole range of the file)", x_fixed)
        def lock_y_only():
            pg.keyboard.press("ArrowRight"); wait_for_js(pg, SPEC + ".si != null")
            assert pg.evaluate(f"!{SPEC}.lock"), "open by default, the arrows do not close it"
            bar(pg, ".pnl.spec", "lock"); wait_for_js(pg, SPEC + ".lock")
            assert pg.evaluate(f"!!{SPEC}.lock")
            lk = pg.evaluate(f"(()=>{{const s={SPEC};return Object.keys(s.lock)}})()"); assert "x0" not in lk and "ymax" in lk, lk
            bar_loc(pg, ".pnl.spec", "lock")
            b = pg.evaluate(f"(()=>{{const s={SPEC},e=document.querySelector('#pbar [data-a=lock]'),c=s.cv.getBoundingClientRect(),r=e.getBoundingClientRect();return {{bar:!!e.closest('#pbar')&&!s.el.querySelector('[data-a=lock]'),pressed:e.getAttribute('aria-pressed'),on:e.classList.contains('on'),label:!!e.getAttribute('aria-label'),above:r.bottom<=c.top+1}}}})()")
            assert b["bar"] and b["pressed"] == "true" and b["on"] and b["label"] and b["above"], b          # in the panel bar only, never over the plot or the y axis numbers
        step("lock: y only, button in the panel bar", lock_y_only)
        def no_yz():
            assert pg.evaluate("document.querySelectorAll('[data-a=yz]').length") == 0
        step("no 'y x10' button", no_yz)
        def box_xy():
            a0 = pg.evaluate(f"(()=>{{const p={CH};return {{x0:p._a.x0,x1:p._a.x1,ym:p._a.ymax}}}})()")
            bar(pg, ".pnl.chrom", "izoom"); frames(pg, 3)
            u = pt(CH, "14.0", "p._a.ymax*0.9"); v = pt(CH, "14.6", "p._a.ymax*0.2")
            pg.mouse.move(u["x"], u["y"]); pg.mouse.down(); pg.mouse.move(v["x"], v["y"], steps=5); pg.mouse.up(); wait_for_js(pg, CH + ".zoom && " + CH + ".zoomY"); ready(pg)
            a = pg.evaluate(f"(()=>{{const p={CH};return {{z:p.zoom,zy:p.zoomY,ym:p._a.ymax}}}})()")
            assert a["z"] and abs(a["z"][0] - 14.0) < 0.1 and abs(a["z"][1] - 14.6) < 0.1, a
            assert a["zy"] and abs(a["ym"] - 0.9 * a0["ym"]) / a0["ym"] < 0.05 and a["zy"][0] > 0.1 * a0["ym"], (a, a0)
            bar(pg, ".pnl.chrom", "izoom")                                    # lens off
        step("lens + box zooms x and y together", box_xy)
        def line_y():
            bar(pg, ".pnl.chrom", "fit"); wait_for_js(pg, CH + ".zoom == null && " + CH + ".zoomY == null"); frames(pg, 3)
            ym = pg.evaluate(f"{CH}._a.ymax")
            u = pt(CH, "p._a.x0", "p._a.ymax*0.8"); v = pt(CH, "p._a.x0", "p._a.ymax*0.1")
            pg.mouse.move(u["x"] - 30, u["y"]); pg.mouse.down(); pg.mouse.move(v["x"] - 30, v["y"], steps=5)
            assert pg.evaluate(f"(()=>{{const z={CH}.el.querySelector('.zl');return !z.hidden&&z.classList.contains('v')}})()"), "a vertical line while dragging"
            pg.mouse.up(); wait_for_js(pg, CH + ".zoomY"); ready(pg)
            a = pg.evaluate(f"(()=>{{const p={CH};return {{z:p.zoom,zy:p.zoomY,x0:p._a.x0}}}})()")
            assert a["z"] is None and a["zy"] and abs(a["zy"][1] - 0.8 * ym) / ym < 0.06, a
        step("drag on the numbers left of the y axis: line, only y", line_y)
        def line_x():
            bar(pg, ".pnl.chrom", "fit"); wait_for_js(pg, CH + ".zoom == null && " + CH + ".zoomY == null"); frames(pg, 3)
            b = rect(CH); u = pt(CH, "14.0", "0"); v = pt(CH, "14.8", "0"); yy = b["t"] + b["h"] - 14
            pg.mouse.move(u["x"], yy); pg.mouse.down(); pg.mouse.move(v["x"], yy, steps=5)
            assert pg.evaluate(f"(()=>{{const z={CH}.el.querySelector('.zl');return !z.hidden&&z.classList.contains('h')}})()"), "a horizontal line while dragging"
            pg.mouse.up(); wait_for_js(pg, CH + ".zoom"); ready(pg)
            a = pg.evaluate(f"(()=>{{const p={CH};return {{z:p.zoom,zy:p.zoomY}}}})()")
            assert a["z"] and abs(a["z"][0] - 14.0) < 0.1 and abs(a["z"][1] - 14.8) < 0.1 and a["zy"] is None, a
            bar(pg, ".pnl.chrom", "fit")
        step("drag on the numbers under the x axis: line, only x", line_x)
        def spec_zoom():
            s0 = pg.evaluate(f"(()=>{{const s={SPEC};return {{ym:s._a.ymax,x0:s._a.x0,x1:s._a.x1}}}})()")
            YM = "Math.min(p._a.ymax,p._a.yfull[1])"      # the intensity lock can keep a top higher than the automatic one: the box must be inside the automatic range to zoom y, and taller than the 4 px of a click (a short canvas with a locked top makes a small box)
            u = pt(SPEC, "p._a.x0+(p._a.x1-p._a.x0)*0.3", YM + "*0.98"); v = pt(SPEC, "p._a.x0+(p._a.x1-p._a.x0)*0.5", YM + "*0.01")
            pg.mouse.move(u["x"], u["y"]); pg.mouse.down(); pg.mouse.move(v["x"], v["y"], steps=5); pg.mouse.up()
            wait_for_js(pg, SPEC + ".zoom && " + SPEC + ".zoomY"); ready(pg)
            a = pg.evaluate(f"(()=>{{const s={SPEC};return {{z:s.zoom,zy:s.zoomY,x0:s._a.x0,x1:s._a.x1}}}})()")
            assert a["z"] and a["zy"] and a["x0"] > s0["x0"] and a["x1"] < s0["x1"], a
            bar(pg, ".pnl.spec", "fit"); wait_for_js(pg, SPEC + ".zoom == null && " + SPEC + ".zoomY == null")
            assert pg.evaluate(f"{SPEC}.zoomY") is None and pg.evaluate(f"{SPEC}.zoom") is None
        step("spectrum: box zoom x+y, reset", spec_zoom)
        def old_notebook():
            n = pg.evaluate(f"(()=>{{const p=addPanel('xic',{{yz:10,traces:[]}});return p.zoomY}})()"); assert n is None, n
        step("an old 'yz' in a notebook is ignored", old_notebook)
        def excel_tic():
            pg.evaluate("E.files.forEach(f=>f.vis=true); syncBrowse(); redrawAll()")
            with pg.expect_download() as d: dlmenu(pg, ".pnl.chrom", "xlsx")
            f = d.value; assert f.suggested_filename.endswith(".xlsx"), f.suggested_filename
            rows = xlsx_rows(f.path()); head = [c[1] for c in rows[0] if c]
            assert all(h.startswith("RT (min)") or h.startswith("Intensity (cps)") for h in head) and sum(h.startswith("Intensity") for h in head) == 2, head   # one intensity column per file
            assert all(c[0] == "n" for c in rows[1][:3] if c)
        step("Excel on the total chromatogram (RT + one column per file)", excel_tic)
        def xic_below():
            sp = pg.evaluate(f"(()=>{{const s={SPEC};return {{y:s.y,h:s.h,id:s.id}}}})()")
            pg.evaluate(f"openXic(null, {{mz:364.4, obs:true, after:{SPEC}}})"); pg.wait_for_selector("#xic-go", state="visible")
            pg.click("#xic-go"); ready(pg)
            xp = pg.evaluate("(()=>{const x=E.panels.find(p=>p.type==='xic'&&p.traces.length===1);return {y:x.y,full:x.full}})()")
            assert abs(xp["y"] - (sp["y"] + sp["h"] + pg.evaluate("pnlGap()"))) < 3, (xp, sp)
        step("XIC from the spectrum menu sits right under that spectrum", xic_below)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
