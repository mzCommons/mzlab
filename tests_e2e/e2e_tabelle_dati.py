"""Data tables of the charts (tdati.js): the «Dati» button and the T key on a focused chart open a real <table> (headers with scope) whose values are those
of the API; D reads the description through the polite live region; every chart canvas has a role, a label and a description."""
# covers: mzlab/web/tabella-picchi.js, mzlab/web/mappa-tabella.js, mzlab/web/integra-estremi.js, mzlab/web/tdati.js, mzlab/web/tdati-pannelli.js, mzlab/web/mappa.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_tabelle_dati.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
# a clipboard as strict as Safari's: write()/writeText() only while the click is being dispatched (the provenance line comes from the engine later)
SAFARI_CLIP = """(() => { window.__clip = null; window.__clipNo = false; let live = false;
addEventListener('click', () => { live = true; }, true); addEventListener('click', () => { live = false; });
const no = () => { window.__clipNo = true; return Promise.reject(new DOMException('not allowed', 'NotAllowedError')); };
navigator.clipboard.writeText = t => live ? (window.__clip = t, Promise.resolve()) : no();
navigator.clipboard.write = items => live ? items[0].getType('text/plain').then(b => b.text()).then(t => { window.__clip = t; }) : no(); })()"""
r = Run(port=8866, wd="/tmp/wd_tabelle")
CH = "E.panels.find(p=>p.type==='chrom'&&p.tab==='full'&&p.kind==='tic')"
SP = "E.panels.find(p=>p.type==='spec'&&p.tab==='full')"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15")]); pg.wait_for_timeout(1000)
        pg.click("text=Load data"); ready(pg); pg.wait_for_timeout(1500)
        def tbl():
            return pg.evaluate("(()=>{const t=document.querySelector('#tdati table');return t?{cols:[...t.querySelectorAll('thead th')].map(h=>[h.textContent,h.getAttribute('scope')]),rows:[...t.querySelectorAll('tbody tr')].map(r=>[...r.children].map(c=>c.textContent)),cap:t.querySelector('caption')?.textContent}:null})()")
        def close(): pg.keyboard.press("Escape"); pg.wait_for_timeout(200); assert pg.locator("#tdati").count() == 0
        def attrs():
            for sel in (CH, SP):
                v = pg.evaluate(f"(()=>{{const c={sel}.cv;return [c.getAttribute('role'),c.getAttribute('aria-label'),c.tabIndex,!!document.getElementById(c.getAttribute('aria-describedby')||'x')?.textContent]}})()")
                assert v[0] == "img" and v[1] and v[2] == 0 and v[3] is True, v
        step("each chart canvas has role, label, focus and a description", attrs)
        def chrom_table():
            pg.evaluate(f"{CH}.cv.focus()"); pg.keyboard.press("t"); pg.wait_for_selector("#tdati[open]")
            t = tbl(); assert t["cols"][0][1] == "col" and len(t["rows"]) > 20 and t["cap"], t["cols"]
            api = pg.evaluate("(async()=>await (await fetch('api/chrom?k=0&kind=tic&level=1')).json())()")
            first = next(r for r in t["rows"] if "TIC" in r[0] or True)
            for row in t["rows"][:40:7]:
                rt, y = float(row[1]), float(row[2])
                i = min(range(len(api["rt"])), key=lambda j: abs(api["rt"][j] - rt))
                assert abs(api["rt"][i] - rt) < 1e-3 and abs(api["y"][i] - y) <= max(1.0, abs(api["y"][i]) * 0.2), (row, api["rt"][i], api["y"][i])
            close()
        step("T on the chromatogram: a table whose RT and intensities are those of the API", chrom_table)
        def spec_table():
            pg.evaluate(f"{SP}.cv.focus()"); pg.keyboard.press("t"); pg.wait_for_selector("#tdati[open]")
            t = tbl(); assert [c[0] for c in t["cols"]][1:3] == ["m/z", "Intensity"] and len(t["rows"]) >= 1, t["cols"]
            p0 = pg.evaluate(f"({{r0:{SP}.r0,r1:{SP}.r1,k:{SP}.k}})")
            api = pg.evaluate("(async(p)=>await (await fetch(`api/spectrum?k=${p.k}&rt0=${p.r0}&rt1=${p.r1}&level=1&precursor=&merge=1`)).json())(%s)" % __import__("json").dumps(p0))
            top = max(range(len(api["y"])), key=lambda j: api["y"][j])
            best = max(t["rows"], key=lambda r: float(r[2]))
            assert abs(float(best[1]) - api["mz"][top]) < 0.51, (best, api["mz"][top])
            close()
        step("T on the spectrum: the most intense row is the highest peak of the API", spec_table)
        def button():
            assert pg.locator(".pnl [data-a=tab]").count() == 0, "no visible table button in the panel toolbars"
            pg.evaluate("document.querySelector('.pnl.chrom canvas').focus()"); pg.keyboard.press("t"); pg.wait_for_selector("#tdati[open]"); assert tbl()["rows"]; close()
        step("no table button in the toolbar; T on the focused chart still opens the table", button)
        def live():
            pg.evaluate(f"{CH}.cv.focus()"); pg.keyboard.press("d"); pg.wait_for_timeout(300)
            t = pg.evaluate("document.getElementById('tdati-live').textContent"); assert "Chromatogram" in t and "traces" in t, t
            assert pg.evaluate("document.getElementById('tdati-live').getAttribute('aria-live')") == "polite"
        step("D reads the description through the polite live region", live)
        def copy():
            pg.evaluate(f"{CH}.cv.focus()"); pg.keyboard.press("t"); pg.wait_for_selector("#tdati[open]")
            pg.evaluate(SAFARI_CLIP); pg.click("#tdati [data-td=c]"); wait_for_js(pg, "window.__clip !== null || window.__clipNo", 10000)
            assert not pg.evaluate("window.__clipNo"), "the copy reached the clipboard after the click was over (Safari refuses it)"
            c = pg.evaluate("window.__clip"); ln = [l for l in c.split("\n") if not l.startswith("#")]      # the first line is the provenance comment
            assert ln[0].split("\t")[1] == "RT (min)" and "\t" in ln[1], c[:200]
            close()
        step("Copy puts the table in the clipboard as tab separated text, handed over inside the click (Safari)", copy)
        def map_table():
            pg.evaluate("addPanel('map',{tab:'full'})"); pg.wait_for_timeout(2500); ready(pg)
            M_ = "E.panels.find(p=>p.type==='map'&&p.tab==='full')"
            pg.evaluate(f"{M_}.cv.focus()"); pg.keyboard.press("t"); pg.wait_for_selector("#tdati[open]")
            t = tbl(); assert t["cols"][1][0] == "m/z" and 1 <= len(t["rows"]) <= 100, t["cols"]
            vals = [float(r[2]) for r in t["rows"]]; assert vals == sorted(vals, reverse=True)
            # the whole grid, not a coarse sampling of it: the strongest cell is in the first row, with its own RT and m/z
            top = pg.evaluate(f"(()=>{{const g={M_}._a.grid;let k=0;g.v.forEach((v,q)=>{{if(v>g.v[k])k=q}});return [g.v[k],g.rt0+(Math.floor(k/g.nmz)+.5)*(g.rt1-g.rt0)/g.nrt,g.mz0+(k%g.nmz+.5)*g.dmz]}})()")
            row = [float(v) for v in t["rows"][0]]
            assert abs(row[2] - top[0]) <= max(1.0, top[0] * 0.001) and abs(row[0] - top[1]) < 2e-3 and abs(row[1] - top[2]) < 0.06, (row, top)
            close()
            z = pg.evaluate(f"(async([rt,mz])=>{{const p={M_};p.zoom=[rt-.5,rt+.5];p.zoomY=[mz-1.5,mz+1.5];await draw(p);return p.zoomY}})({top[1:]})")
            wait_for_js(pg, f"!!MAPPA.st({M_}).reg", 20000)
            rows = [[float(v) for v in r] for r in pg.evaluate(f"TDATI_P.data({M_}).rows")]
            assert rows and all(z[0] <= r[1] <= z[1] for r in rows), (z, rows[:3])
            assert abs(rows[0][2] - pg.evaluate(f"(()=>{{const p={M_},R=MAPPA.st(p).reg;let m=0;for(let i=0;i<R.nrt;i++)for(let j=0;j<R.nmz;j++){{const rt=R.rt0+(i+.5)*(R.rt1-R.rt0)/R.nrt,mz=R.mz0+(j+.5)*R.dmz;if(rt>=p._a.x0&&rt<=p._a.x1&&mz>=p._a.y0&&mz<=p._a.y1)m=Math.max(m,R.v[i*R.nmz+j])}}return m}})()")) <= 1, rows[0]
        step("T on the map: the most intense cells of the visible region, in decreasing order", map_table)
        def small_values():
            ys = pg.evaluate("TDATI_P.data({type:'chrom',title:'t',etpk:false,ints:[],_a:{x0:0,x1:9,sr:[{name:'a',key:'a',x:[1,2],y:[0.0123,1234.56]}]}}).rows.map(r=>r[2])")
            assert ys == ["0.0123", "1234.6"], ys
        step("a small signal is not written as 0 in the table", small_values)
        def refused():
            pg.evaluate("() => { window.__copy = window.clipboardCopy; window.clipboardCopy = () => Promise.reject(new DOMException('denied', 'NotAllowedError')); }")
            pg.evaluate(f"{CH}.cv.focus()"); pg.keyboard.press("t"); pg.wait_for_selector("#tdati[open]"); pg.click("#tdati [data-td=c]")
            wait_for_js(pg, "document.getElementById('tdati-n').textContent === I18N.t('mapnav.copyFail')", 5000); close()
            pg.evaluate(f"TABPICCHI.open({SP})"); pg.click(".tp-pop [data-f=copy]")
            wait_for_js(pg, "document.querySelector('.tp-ok').textContent === I18N.t('pal.copyfail')", 5000); pg.keyboard.press("Escape")
            pg.evaluate("() => { window.clipboardCopy = window.__copy; }")
        step("a copy the browser refuses is said, never reported as done", refused)
        def small_chart():
            pg.evaluate("document.body.insertAdjacentHTML('beforeend','<canvas id=zz width=100 height=50></canvas>')")
            pg.evaluate("TDATI.series(document.getElementById('zz'), {title:'Prova', xl:'x', yl:'y', series:[{x:[1,2,3],y:[4,5,6],name:'a'}]})")
            pg.evaluate("document.getElementById('zz').focus()"); pg.keyboard.press("t"); pg.wait_for_selector("#tdati[open]")
            t = tbl(); assert t["rows"] == [["a", "1", "4"], ["a", "2", "5"], ["a", "3", "6"]], t["rows"]
            close()
        step("the component for small charts (series) gives the exact values", small_chart)
        def capped():
            pg.evaluate("TDATI.maxRows(50); TDATI.table({title:'Tanti', head:['i','v'], rows:Array.from({length:120},(_, i)=>[String(i), String(i*2)])})")
            pg.wait_for_selector("#tdati[open]")
            note = pg.evaluate("document.getElementById('tdati-cut')?.textContent || ''"); assert "120" in note and "50" in note and "desktop" in note, note
            assert pg.evaluate("document.getElementById('tdati-n').textContent") == "50 of 120 rows"
            assert pg.locator("#tdati table").count() == 1 and len(tbl()["rows"]) == 50          # the table stays, with the rows it keeps
            pg.evaluate(SAFARI_CLIP); pg.click("#tdati [data-td=c]"); wait_for_js(pg, "window.__clip !== null || window.__clipNo", 10000)
            ln = [l for l in pg.evaluate("window.__clip").split("\n") if l and not l.startswith("#")]
            assert ln[0] == "i\tv" and len(ln) == 51 and ln[-1] == "49\t98", ln[-2:]
            close()
            pg.evaluate("TDATI.maxRows(250); TDATI.table({title:'Tanti', head:['i'], rows:Array.from({length:1500},(_, i)=>[String(i)])})")    # FIRST 200 at once, then the rest of the cap
            pg.wait_for_selector("#tdati[open]"); assert len(tbl()["rows"]) == 201                                 # 200 rows and the «…» row
            pg.evaluate("document.querySelector('#tdati .td-sc').scrollTop = 1e9"); wait_for_js(pg, "!document.querySelector('#tdati tr.td-more')", 10000)
            assert len(tbl()["rows"]) == 250 and tbl()["rows"][-1] == ["249"], len(tbl()["rows"])
            close(); pg.evaluate("TDATI.maxRows(0)")
        step("past the row cap (fake: 50) the table keeps the first rows, says so with the next step, and copies only those", capped)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
