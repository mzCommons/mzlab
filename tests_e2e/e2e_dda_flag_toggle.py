"""DDA-FLAGS-TOGGLE: the switch that shows or hides the MS2 flags is in the header of the Full Scan spectrum (always in view, not only in the shared bar),
works as a toggle, and goes into the «⋯» menu when the panel is narrow."""
# covers: mzlab/web/azioni-barra.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
step = steps = Steps()
D = synth("ddatoggle")
r = Run(port=8985, wd="/tmp/wdddatoggle")
S1 = "E.panels.find(p=>p.type==='spec'&&p.duo!=null)"
BTN = f"{S1}.el.querySelector('.hd [data-a=ms2mk]')"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 6000, 2)
        wait_for_js(pg, f"(()=>{{const s={S1};return s&&s._a&&DDA.ready(s.k)&&s._a.markN!=null}})()", 60000); ready(pg)
        def in_header():
            wait_for_js(pg, f"(()=>{{const b={BTN};return !!b&&!b.hidden&&b.getAttribute('aria-pressed')==='true'}})()")
            v = pg.evaluate(f"(()=>{{const b={BTN},s={S1};const r=b.getBoundingClientRect(),h=s.el.querySelector('.hd').getBoundingClientRect();return {{w:r.width,h:r.height,inside:r.right<=h.right+1&&r.left>=h.left,bar:!!document.querySelector('#pbar [data-a=ms2mk]')}}}})()")
            assert v["w"] >= 24 and v["h"] >= 24 and v["inside"] and not v["bar"], v
        step("the flags switch is in the spectrum header, on by default, 24 px, not repeated in the shared bar", in_header)
        def toggles():
            pg.evaluate(f"{S1}.el.scrollIntoView({{block:'center'}})"); pg.evaluate(f"{BTN}.click()")
            wait_for_js(pg, f"(()=>{{const s={S1};return markLvl(s)===2&&{BTN}.getAttribute('aria-pressed')==='true'&&{BTN}.title.includes('±0.5')}})()")
            pg.evaluate(f"{BTN}.click()")
            wait_for_js(pg, f"(()=>{{const s={S1};return markLvl(s)===0&&{BTN}.getAttribute('aria-pressed')==='false'}})()")
            pg.evaluate(f"{BTN}.click()")
            wait_for_js(pg, f"(()=>{{const s={S1};return markLvl(s)===1&&{BTN}.getAttribute('aria-pressed')==='true'}})()")
        step("clicks go 1 (this scan) -> 2 (+ nearby scans) -> 0 (off) -> 1", toggles)
        def near_only_at_two():
            # A selected MS2 from a nearby scan keeps its open marker even at level 1.
            # Follow that MS2 to its own Full Scan before checking the ordinary flags.
            wait_for_js(pg, f"""() => {{
                const s={S1}, ms2=E.panels.find(p=>p.id===s.duo), d=DDA.ready(s.k);
                const own=d.parent[d.idx.get(ms2.sid)]===s._a.data[0].d.sid;
                return s._a.nearN===(own ? 0 : 1);
            }}""")
            parent = pg.evaluate(f"""async () => {{
                const s={S1}, ms2=E.panels.find(p=>p.id===s.duo), d=DDA.ready(s.k);
                const parent=d.parent[d.idx.get(ms2.sid)];
                if (!await DDA.selectMs2(ms2, ms2.sid, {{zoom:false}})) return null;
                return parent;
            }}""")
            assert parent is not None
            wait_for_js(pg, f"{S1}._a.data[0].d.sid==={parent}")
            wait_for_js(pg, f"{S1}._a.nearN===0")
            pg.evaluate(f"(()=>{{const s={S1};s.mk=2;draw(s)}})()")
            wait_for_js(pg, f"(()=>{{const s={S1},a=s._a;return a.nearN===a.lbls.filter(b=>b.nb&&b.tip.includes('±0.5')).length}})()")
            pg.evaluate(f"(()=>{{const s={S1};s.mk=1;draw(s)}})()")
            wait_for_js(pg, f"{S1}._a.nearN===0")
        step("state 1 draws no open triangle; state 2 draws those of scans within ±0.5 min", near_only_at_two)
        def narrow():
            for w in (600, 420):
                pg.set_viewport_size({"width": w, "height": 1400})
                wait_for_js(pg, f"(()=>{{const b={BTN},hd={S1}.el.querySelector('.hd');return !!b&&hd.scrollWidth<=hd.clientWidth+1&&(!!b.closest('.hmore')||b.getBoundingClientRect().width>0)}})()")   # the header refits after a resize: wait until it has settled
                v = pg.evaluate(f"(()=>{{const b={BTN},s={S1},hd=s.el.querySelector('.hd');return {{more:!!b.closest('.hmore'),over:hd.scrollWidth>hd.clientWidth+1,w:b.getBoundingClientRect().width,right:b.getBoundingClientRect().right,panel:s.el.getBoundingClientRect().right}}}})()")
                assert not v["over"], (w, v)
                if v["more"]:          # in the «⋯» menu: it is there, and visible once the menu is open
                    pg.evaluate(f"{S1}.el.querySelector('.hd [data-a=more]').click()")
                    wait_for_js(pg, f"(()=>{{const b={BTN};return b.getBoundingClientRect().width>=24&&!b.closest('.hmore').hidden}})()")
                    pg.evaluate(f"{S1}.el.querySelector('.hd [data-a=more]').click()")
                else: assert v["w"] >= 24 and v["right"] <= v["panel"] + 1, (w, v)
        step("at 600 and 420 px the header does not overflow: the switch stays visible or is visible in the open «⋯» menu", narrow)
        def space():
            pg.set_viewport_size({"width": 1500, "height": 2200})
            wait_for_js(pg, f"(()=>{{const b={BTN};return !!b&&b.getBoundingClientRect().width>=24&&!b.closest('.hmore')}})()")
            lvl = pg.evaluate(f"markLvl({S1})")
            pg.evaluate(f"{BTN}.focus()")
            assert pg.evaluate(f"document.activeElement==={BTN}"), "the switch did not take focus"
            pg.keyboard.press("Space")
            wait_for_js(pg, f"markLvl({S1})==={[1, 2, 0][lvl]}")
        step("Space on the focused switch toggles it (it does not start the scan playback)", space)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
