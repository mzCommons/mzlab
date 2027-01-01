"""VIEW-LAYOUT-UI: the panels of a view are saved as a layout/1 file and applied to the current file or to every open file; a panel a file cannot show is skipped and listed."""
# covers: mzlab/web/view-layout.js, mzlab/web/barra.js
import sys, os, json, shutil; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load, ds, np
step = steps = Steps()
D = synth("viewlayout")
shutil.copy(D / "B_FullMass-t0.mzML", D / "B_FullMass-t5.mzML")
r = Run(port=8986, wd="/tmp/wdviewlayout")
KINDS = "E.panels.filter(p=>p.tab===E.tab).map(p=>p.type).sort().join()"
def go(pg, scope, text):
    pg.evaluate("window.VIEWLAYOUT.open()"); pg.wait_for_selector("#vl-apply[open]")
    pg.evaluate(f"document.querySelector('input[name=vl-scope][value={scope}]').click()")
    return pg.evaluate("async t => { const r = await VIEWLAYOUT.apply(t, document.querySelector('input[name=vl-scope]:checked').value); return r; }", text)
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "B_FullMass-t0.mzML", D / "B_FullMass-t5.mzML"], 6000, 2)
        wait_for_js(pg, "E.panels.length>0&&E.files.length>=2"); ready(pg)
        pg.evaluate("loadScript('m:view-layout.js')"); wait_for_js(pg, "!!window.VIEWLAYOUT")   # the commands do this on the first press
        saved = {}
        def save_it():
            pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:100.5,w:null,label:'m/z 100.5'}],tol:0.4})")
            with pg.expect_download() as dl:
                pg.evaluate("VIEWLAYOUT.save()"); pg.wait_for_selector("#vl-save[open]")
                pg.fill("#vl-name", "two xic"); pg.click("#vl-do")
            d = dl.value; assert d.suggested_filename == "two xic.layout.json", d.suggested_filename
            saved["text"] = open(d.path()).read(); j = json.loads(saved["text"])
            assert j["schema"] == "layout/1" and j["name"] == "two xic"
            x = [q for q in j["panels"] if q["type"] == "xic"][0]
            assert x["mz"] == "100.5" and x["tol"] == "0.4", x
            assert not any("rt" in k and isinstance(v, (int, float)) for q in j["panels"] for k, v in q.items()), "ranges are text"
            assert pg.evaluate("JSON.parse(localStorage.getItem(NOMI.KEY('layout.recent')))[0].name") == "two xic"
        step("Save layout writes a layout/1 file with the panels as text and remembers it", save_it)
        def uv_map():
            got = pg.evaluate("""() => { const k = E.files.findIndex(f => f.vis), a = addPanel('map', { k }), b = addPanel('map', { k, zoomY: [210, 400] }); b.mapKind = 'pda'; b.zoomY = [210, 400];
              const maps = VIEWLAYOUT.capture('x').panels.filter(p => p.type === 'map'); closePanel(a); closePanel(b); return maps; }""")
            assert len(got) == 1 and "mz_range" not in got[0], got
        step("a UV map is left out (its nanometers are not an m/z range), an MS map stays", uv_map)
        def apply_all():
            pg.evaluate("E.panels.filter(p=>p.tab===E.tab).forEach(p=>closePanel(p))")
            res = go(pg, "all", saved["text"])
            assert res["made"] >= 2 and not res["skipped"], res
            k = pg.evaluate(KINDS); assert "xic" in k and k.count("spec") + k.count("chrom") >= 1, k
            tr = pg.evaluate("E.panels.find(p=>p.type==='xic').traces.map(t=>t.mz)"); assert tr == [100.5], tr
            assert pg.evaluate("E.panels.find(p=>p.type==='xic').tol") == 0.4
        step("Apply on every open file brings back the same kinds of panel with the same m/z and tolerance", apply_all)
        def apply_current_skips():
            lay = json.dumps({"schema": "layout/1", "panels": [{"type": "chrom", "trace": "tic"}, {"type": "mrm"}]})
            res = go(pg, "current", lay)
            assert res["made"] == 1 and len(res["skipped"]) == 1 and res["skipped"][0]["reason"] == "no_mrm", res
            assert pg.evaluate(KINDS) == "chrom"
        step("a panel the file cannot show is skipped with its reason, the rest is applied", apply_current_skips)
        def bad_layout():
            before = pg.evaluate(KINDS)
            res = go(pg, "all", json.dumps({"schema": "layout/1", "panels": [{"type": "pie"}]}))
            assert res["problems"] == 1 and res["made"] == 0, res
            assert pg.evaluate(KINDS) == before, "an invalid layout must not touch the panels"
        step("an invalid layout is refused and the panels stay", bad_layout)
        def keyboard():
            pg.evaluate("VIEWLAYOUT.open()"); pg.wait_for_selector("#vl-apply[open]")
            assert pg.evaluate("document.activeElement.id") == "vl-pick"
            sz = pg.evaluate("(()=>{const b=document.querySelector('#vl-pick').getBoundingClientRect();return [b.width,b.height]})()")
            assert sz[0] >= 24 and sz[1] >= 24, sz
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#vl-apply')")
        step("the window takes focus on its first button, 24 px targets, Esc closes it", keyboard)
        def from_palette():
            for q, dlg in (("save panel layout", "#vl-save[open]"), ("apply panel layout", "#vl-apply[open]")):
                pg.click("#tb-search"); wait_for_js(pg, "document.activeElement&&document.activeElement.tagName==='INPUT'")
                pg.keyboard.type(q); wait_for_js(pg, f"document.body.innerText.toLowerCase().includes('{q}')"); pg.keyboard.press("Enter")
                wait_for_js(pg, f"!!document.querySelector('{dlg}')")
                pg.keyboard.press("Escape"); wait_for_js(pg, f"!document.querySelector('{dlg}')")
        step("the search palette finds Save panel layout and Apply panel layout and opens their windows", from_palette)
        def signed_windows():
            neg = D / "negative.mzML"
            ds.full_scan(neg, 5, np.random.default_rng(2026), neg=True)
            r.b.close()
            page = r.page(p)
            load(page, [D / "B_FullMass-t0.mzML", neg], 6000, 2)
            ready(page)
            page.evaluate("loadScript('m:view-layout.js')")
            page.evaluate("""() => {
              for (const f of E.files) if (!f.vis) document.querySelector('#flst input[data-k="' + f.k + '"]').click();
              addPanel('xic', {traces: ['negative', undefined, 'positive'].map(polarity =>
                ({id: E.seq++, mz: 100.5, polarity, label: 'window'})), tol: 0.4});
            }""")
            ready(page)
            series = """async () => {
              const x = E.panels.find(p => p.type === 'xic'), lines = await seriesOf(x);
              return x.traces.map(t => lines.filter(s => s.tid === t.id).map(s => E.files[s.k].polarity).sort());
            }"""
            before = page.evaluate(series)
            assert before == [["negative"], ["negative", "positive"], ["positive"]], before
            with page.expect_download() as dl:
                page.evaluate("VIEWLAYOUT.save()")
                page.fill("#vl-name", "mixed")
                page.click("#vl-do")
            res = go(page, "all", dl.value.path().read_text())
            assert res["made"] and not res["skipped"], res
            ready(page)
            after = page.evaluate(series)
            assert after == before, after
        step("signed and unsigned XIC windows keep their source files after a layout round trip", signed_windows)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
