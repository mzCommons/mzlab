"""The click of the automatic tool on four overlaid SIM ions (synthetic SIM .wiff of tools/wiff_sim.py, `sim3`, sample Sample_A: one peak per ion at its own time): one click
integrates ONE trace (the one under the pointer) and the peak nearest the click, never one window per channel; labels never overlap; a junk click (a time where the ion has no
peak) is refused with the evidence and a way to keep it (Alt+click, logged in the record); "all channels at RT" leaves the channels without a peak out; the page engine
(QUALITA.click, the .wasm) gives the bytes of `mzlab-cli peak edges --set click=1`, and the CLI exits 0 / 1 for a kept / refused window. A manual drag on the same panel integrates the one trace under the pointer (highlighted); the menu action
"same window on all channels" copies it to every channel in one undo step; on a free panel set to "all traces" the drag is unchanged.
Needs the site and the .wasm (python3 tools/prepara_sito.py) and the CLI (cargo). Run from the repo root: python3 tests_e2e/e2e_integra_clic.py"""
# covers: tools/wiff_sim.py, mzlab/web/eventi.js, mzlab/web/integra-clic.js, mzlab/web/area-etichette.js, mzlab/web/picchi.js, mzlab/web/qualita.js, crates/mzlab-core/src/peakq_click.rs
import sys, os, json, math, subprocess, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pathlib import Path
from lib import *
sys.path.insert(0, str(ROOT / "tests"))
from cargo_util import cli_argv
step = steps = Steps()
D = Path(tempfile.mkdtemp(prefix="integra_clic_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_sim.py"), str(D)], check=True, capture_output=True)
(D / "sim3.wiff.log").write_text("msconvert log (synthetic)\n")
TRUE = json.loads((D / "sim3.json").read_text())
P = "E.panels.find(p=>p.type==='mrm')"
APEX = [pk[0] for pk in TRUE["picchi"][TRUE["campioni"].index("Sample_A")][:4]]            # the apex (min) of ions A to D of Sample_A (the isomer pair of ion C is not used)
ION_A, ION_B, ION_C, ION_D = range(4)
JUNK = (APEX[ION_B] + APEX[ION_C]) / 2          # a time 1.1 min from every peak of the four ions: all four traces are flat there, and no window label (they sit at the peaks) can cover the point

r = Run(port=8988, wd="/tmp/wd_integra_clic")
try:
    with sync_playwright() as p:
        pg = r.page(p, device_scale_factor=2); pg.set_viewport_size({"width": 1280, "height": 800})
        stage(pg, [D / "sim3.wiff", D / "sim3.wiff.scan", D / "sim3.wiff.log"]); pg.click("text=Load data"); ready(pg); wait_for_js(pg, "E.files.length >= 4", timeout=120000)
        open_first(pg)
        pg.click("#np-mrm"); wait_for_js(pg, "E.panels.some(p => p.type === 'mrm' && p._a)", timeout=60000)
        # one sample (Sample_A), its first four ions, overlaid, the automatic tool: the panel of the report of the owner
        pg.evaluate(f"""(()=>{{E.browse=false;E.files.forEach(f=>{{f.vis=f.label==='Sample_A'}});const p={P};p.tr='';draw(p)}})()""")
        wait_for_js(pg, f"(()=>{{const p={P};return !!(p._a&&p._a.sr&&p._a.sr.length>=4)}})()", timeout=60000)
        pg.evaluate(f"(()=>{{const p={P};p.tr=p._a.sr.slice(0,4).map(s=>s.tk);setActive(p);p.ints=[];p.imode='auto';toOverlaid(p);draw(p);p.el.scrollIntoView({{block:'center'}})}})()"); frames(pg, 3)
        wait_for_js(pg, f"{P}._a.sr.length===4 && !{P}._a.stk")
        def xy(i, x):
            """Screen position of the trace i at time x (min): the point a user clicks."""
            return pg.evaluate(f"(()=>{{const p={P},a=p._a,s=a.sr[{i}],q=p.cv.getBoundingClientRect(),j=nearIdx(s.x,{x});return {{x:q.left+a.X({x}),y:q.top+a.Y(a.U(s,s.ys[j])),strip:q.top+a.H-M.b}}}})()")
        pg.evaluate("(()=>{const f=QUALITA.click;window.__ck=0;QUALITA.click=async(...a)=>{try{return await f.apply(QUALITA,a)}finally{window.__ck++}}})()")      # counts the answers of the engine
        def settle():
            """The table of the integrations follows the windows a moment later and, for the first one, moves the page up (integrazioni-manuali.js, bringUp): a click aimed before that lands on
            another panel, one aimed after it can be under the bar of the panel. So the table is waited for, then the panel goes back to the middle of the window."""
            wait_for_js(pg, "(()=>{const n=E.panels.reduce((k,p)=>k+(p.ints||[]).length,0),h=document.querySelector('#manint-h');return n===(h&&h.closest('[hidden]')===null?+(h.textContent.match(/\\d+/)||[0])[0]:0)})()")
            frames(pg, 2); pg.evaluate(f"{P}.el.scrollIntoView({{block:'center'}})"); frames(pg, 2)
        def click(i, x, alt=False):
            settle(); c = xy(i, x); k0 = pg.evaluate("window.__ck")
            # a real mouse gives whole CSS pixels and Chromium snaps a fractional position (down or to the nearest, by build); a flat trace sits a fraction of a pixel above the x-axis strip
            # (py > H - M.b, where a drag zooms the axis and never calls the engine), so the click is kept 4 px inside the plot: the trace nearest the pointer is still a flat one
            cx, cy = round(c["x"]), min(math.floor(c["y"]), math.floor(c["strip"]) - 4)
            # a window label (a button, drawn over the plot at the baseline of its peak) can sit on the click point and takes the click for itself (CI fonts size the labels differently):
            # the click moves along the time axis to the nearest point whose topmost element is the plot canvas, a time where the ion still has no peak
            for dx in [0] + [d * k for k in range(1, 9) for d in (12, -12)]:
                if pg.evaluate("([x,y])=>document.elementFromPoint(x,y)===%s.cv" % P, [cx + dx, cy]): cx += dx; break
            if alt: pg.keyboard.down("Alt")
            pg.mouse.click(cx, cy)
            if alt: pg.keyboard.up("Alt")
            try: wait_for_js(pg, f"window.__ck>{k0}", timeout=60000)
            except Exception as e:                                           # the evidence a red run needs: where the click fell and what was under it
                top = pg.evaluate("([x,y])=>{const e=document.elementFromPoint(x,y);return e?e.tagName+'#'+e.id+'.'+e.className:null}", [cx, cy])
                raise AssertionError(f"the click reached no engine answer: at ({cx}, {cy}), trace {c}, viewport {pg.viewport_size}, under the pointer {top}") from e
            frames(pg, 4)        # the engine (a first call starts its worker) answered, the page drew
        ints = lambda: pg.evaluate(f"{P}.ints.map(i=>({{key:i.key,a:i.a,b:i.b,id:i.id,click:i.click||null}}))")
        key = lambda i: pg.evaluate(f"{P}._a.sr[{i}].key")
        note = lambda: pg.evaluate("(()=>{const n=document.querySelector('#qnote');return n&&!n.hidden?n.textContent:''})()")
        refused_text = pg.evaluate("I18N.t('int.refused',{why:'@'})").split("@")[0]
        def one_click_one_trace():
            click(ION_B, APEX[ION_B] + 0.02)
            w = ints()
            assert len(w) == 1, ("a click made one window per channel", w)
            assert w[0]["key"] == key(ION_B) and w[0]["a"] < APEX[ION_B] < w[0]["b"], w
            c = w[0]["click"]
            assert c and abs(c["apex"] - APEX[ION_B]) < 0.1 and c["points"] >= 5 and c["sn"] >= 3 and c["params"]["min_points"] == 5 and not c["forced"], c      # the evidence and the guard are logged
            assert pg.evaluate(f"{P}.isel") == w[0]["id"], "the new window is the selected one"
            assert pg.evaluate(f"{P}._hl") == pg.evaluate(f"{P}._a.sr[{ION_B}].tk"), "the trace that was integrated is highlighted"
        step("one click on four overlaid ions makes exactly one integration, on the trace under the pointer", one_click_one_trace)
        def second_ion():
            n0 = len(ints()); click(ION_D, APEX[ION_D] + 0.03)
            w = ints(); assert len(w) == n0 + 1 and w[-1]["key"] == key(ION_D) and w[-1]["a"] < APEX[ION_D] < w[-1]["b"], w
        step("a click at the peak of another ion integrates that ion only", second_ion)
        def labels():
            # the report of the owner: a window on every channel at one time. The labels stack, never overlap, and the selected integration is always drawn
            pg.evaluate(f"(()=>{{const p={P};p.ints=[];p.isel=null;p._a.sr.forEach(s=>addInt(p,s,{APEX[ION_B] - 0.2},{APEX[ION_B] + 0.2},false));p.isel=p.ints[0].id;draw(p)}})()"); frames(pg, 3)
            ids = pg.evaluate(f"{P}.ints.map(i=>i.id)"); assert len(ids) >= 2, ids
            for one in ids:                                          # overlaid: only the selected integration is labelled, and it always is
                pg.evaluate(f"(async()=>{{const p={P};p.isel={one};await draw(p)}})()")
                lb = pg.evaluate(f"({P}._a.lbls||[]).filter(l=>l.int).map(l=>l.int.id)")
                assert lb and set(lb) == {one}, ("the selected integration is labelled alone", one, lb)
            pg.evaluate(f"(()=>{{const p={P};p.ints=[];p.isel=null;draw(p)}})()")
            click(ION_B, APEX[ION_B] + 0.02); click(ION_D, APEX[ION_D] + 0.03)                  # back to the two single-click windows for the screenshot
        step("four windows at one time: the selected one is labelled, whichever it is", labels)
        pg.screenshot(path=str(HERE / "shots" / "integra_clic_one.png"))
        def junk_refused():
            n0 = len(ints()); click(ION_C, JUNK)                    # no ion has a peak at that time
            assert len(ints()) == n0, ("a window was made where no ion has a peak", ints())
            assert refused_text in note(), note()
            assert pg.evaluate("I18N.t('int.why.noPeak',{reach:0.25})") in note(), note()
        step("a click where the trace has no peak is refused with the reason and the way to keep it", junk_refused)
        pg.screenshot(path=str(HERE / "shots" / "integra_clic_refused.png"))
        def force():
            n0 = len(ints()); click(ION_C, JUNK, alt=True)
            w = ints(); assert len(w) == n0 + 1 and w[-1]["key"] != key(ION_B), ([(i["key"], i["a"], i["b"]) for i in w], note())
            c = w[-1]["click"]; assert c["forced"] is True and c["refused"], c                 # the override and the reasons it overrode are in the record
            assert pg.evaluate("I18N.t('int.forced',{why:'@'})").split("@")[0] in note(), note()
        step("Alt+click keeps the refused window and logs the reasons that were overridden", force)
        def no_window():
            # an engine answer with no window at all (edges null, even "forced"): the page never reads edges[0], makes no row and says why
            n0 = len(ints())
            pg.evaluate("(()=>{window.__qc=QUALITA.click;QUALITA.click=async()=>JSON.stringify({ok:true,edges:null,apex:null,points:0,area:0,height:0,noise:0,sn:0,refused:['no_edges'],forced:true,params:{min_points:5,min_sn:3,reach:0.25,force:true}})})()")
            try:
                pg.evaluate(f"INTCLICK.go({P},{APEX[ION_B]},null,true,false).then(()=>1)"); frames(pg, 2)
                assert len(ints()) == n0, ("a window was made without edges", ints())
                assert pg.evaluate("I18N.t('int.noWin',{why:'@'})").split("@")[0] in note(), note()
            finally: pg.evaluate("(()=>{QUALITA.click=window.__qc})()")
        step("an answer without a window (edges null) makes no row and says why, forced or not", no_window)
        def all_channels():
            pg.evaluate(f"(()=>{{const p={P};p.ints=[];p.isel=null;draw(p)}})()"); frames(pg, 2)
            pg.evaluate(f"INTCLICK.atRt({P}, {APEX[ION_B]})"); wait_for_js(pg, f"{P}.ints.length>0")
            w = ints(); assert [i["key"] for i in w] == [key(ION_B)], ("the channels without a peak got a row", w)
            t = note(); assert t.startswith("1 of 4 channels integrated") and "no peak here" in t, t
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, f"{P}.ints.length===0")
        step("«all channels at this time» integrates only the channels that have a peak there, names the others, one undo", all_channels)
        def drag(i, xa, xb):
            """A manual drag from time xa to xb, starting on the line of trace i (a flank of its peak, far from the other traces)."""
            c = xy(i, xa); q = xy(i, xb)
            pg.mouse.move(round(c["x"]), round(c["y"])); pg.mouse.down(); pg.mouse.move(round((c["x"] + q["x"]) / 2), round(c["y"]), steps=4); pg.mouse.move(round(q["x"]), round(c["y"]), steps=4); pg.mouse.up()
            frames(pg, 4)
        def reset_man(fixed):
            pg.evaluate(f"(()=>{{const p={P};p.ints=[];p.isel=null;p.imode='man';p.intf='all';p.intfFixed={str(fixed).lower()};draw(p)}})()"); frames(pg, 2)
        def drag_one_trace():
            reset_man(True)
            xa, xb = APEX[ION_B] - 0.12, APEX[ION_B] + 0.25
            drag(ION_B, xa, xb); wait_for_js(pg, f"{P}.ints.length>0")
            w = ints(); assert len(w) == 1, ("a drag made one window per channel", w)
            assert w[0]["key"] == key(ION_B) and abs(w[0]["a"] - xa) < 0.05 and abs(w[0]["b"] - xb) < 0.05, w
            assert pg.evaluate(f"{P}._hl") == pg.evaluate(f"{P}._a.sr[{ION_B}].tk"), "the trace that was integrated is highlighted"
            drag(ION_D, APEX[ION_D] - 0.12, APEX[ION_D] + 0.25); wait_for_js(pg, f"{P}.ints.length>1")
            assert [i["key"] for i in ints()] == [key(ION_B), key(ION_D)], ints()
        step("a manual drag on four overlaid SIM ions integrates the trace under the pointer only, highlighted", drag_one_trace)
        def same_all():
            reset_man(True); xa, xb = APEX[ION_B] - 0.12, APEX[ION_B] + 0.25
            drag(ION_B, xa, xb); wait_for_js(pg, f"{P}.ints.length===1")
            pg.evaluate(f"(()=>{{const p={P},it=p.ints[0],m=intMenuItems(p,{APEX[ION_B]},null,null).find(i=>i.label===I18N.t('int.menu.sameAll'));if(!m)throw new Error('no menu item');m.fn()}})()")
            wait_for_js(pg, f"{P}.ints.length===4")
            w = ints(); assert sorted(i["key"] for i in w) == sorted(key(i) for i in range(4)), w
            assert all(abs(i["a"] - w[0]["a"]) < 1e-6 and abs(i["b"] - w[0]["b"]) < 1e-6 for i in w), ("not the same window", w)
            assert "other channels" in note(), note()
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, f"{P}.ints.length===1")
        step("the menu action «same window on all channels» copies the window to every channel, one undo step", same_all)
        def free_panel_all():
            reset_man(False)                                       # a free panel set to «all traces»: the drag keeps making a window on every trace
            drag(ION_B, APEX[ION_B] - 0.12, APEX[ION_B] + 0.25); wait_for_js(pg, f"{P}.ints.length>=4")
            assert sorted(i["key"] for i in ints()) == sorted(key(i) for i in range(4)), ints()
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, f"{P}.ints.length===0")
            pg.evaluate(f"(()=>{{const p={P};p.imode='auto';p.intfFixed=true;draw(p)}})()")
        step("a drag on a free panel with «all traces» still integrates every trace, one undo step", free_panel_all)
        def repeated_mark():
            states = pg.evaluate("""p => {
                const later = window.setTimeout, cancel = window.clearTimeout;
                const pending = new Map(), ids = [];
                window.setTimeout = (fn, ms, ...args) => {
                    if (ms !== 2500) return later(fn, ms, ...args);
                    const id = -(ids.length + 1);
                    ids.push(id);
                    pending.set(id, fn);
                    return id;
                };
                window.clearTimeout = id => { if (!pending.delete(id)) cancel(id); };
                try {
                    const trace = p._a.sr[0];
                    INTCLICK.refuse(p, trace, {refused: []});
                    const next = ids.length; // nearMsg also schedules a dismissal
                    INTCLICK.refuse(p, trace, {refused: []});
                    const first = p._hl === trace.tk;
                    pending.get(ids[0])?.();
                    const retained = p._hl === trace.tk;
                    pending.get(ids[next])?.();
                    for (const fn of pending.values()) fn();
                    return [first, retained, p._hl === null];
                } finally {
                    window.setTimeout = later;
                    window.clearTimeout = cancel;
                }
            }""", pg.evaluate_handle(P))
            assert states == [True, True, True], states
        step("a second mark of the same trace lasts until its own timeout", repeated_mark)

        def parity():
            for i, x, force_ in ((ION_B, APEX[ION_B] + 0.02, False), (ION_C, APEX[ION_B], False), (ION_C, APEX[ION_B], True), (ION_D, APEX[ION_D] - 0.03, False)):
                pg.evaluate(f"(async()=>{{const s={P}._a.sr[{i}];window.__csv='rt,y\\n'+s.x.map((t,k)=>t+','+s.y[k]).join('\\n');window.__mrm=(s.key&&s.key.startsWith('m|'))||s.tr!=null;window.__c=await QUALITA.click(s.x,s.y,{x},window.__mrm,PK,{str(force_).lower()})}})()")
                wait_for_js(pg, "typeof window.__c==='string'")
                site, csv, mrm = pg.evaluate("window.__c"), pg.evaluate("window.__csv"), pg.evaluate("window.__mrm")
                argv = cli_argv("peak", "edges", "-", "--at", str(x), "--set", "click=1", *(["--set", "force=1"] if force_ else []), *(["--mrm"] if mrm else []))
                out = subprocess.run(argv, input=csv, capture_output=True, text=True, cwd=ROOT)
                ok = json.loads(site)["ok"]
                # kept: the bytes of the page; refused: the contract's error/1 whose `report` carries those same bytes, and the reasons on stderr
                assert out.stdout == site + "\n" if ok else (json.loads(out.stdout)["code"] == 1 and site in out.stdout and "refused:" in out.stderr), (i, x, out.stdout[:300], site[:300])
                assert out.returncode == (0 if ok else 1), (out.returncode, out.stderr[:200])             # 0 kept, 1 refused
                pg.evaluate("window.__c=null")
        step("the page engine and mzlab-cli peak edges --set click=1 give the same bytes and the exit codes 0 / 1", parity)
        errs = [e for e in r.errs if "allow-same-origin" not in e[1]]
        steps.append(("no page errors", "ok" if not errs else "FAIL " + str(errs)[:240]))
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
