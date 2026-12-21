"""Drawing precision follows the selected analyzer. Manual zero rounds exact mass, and legacy zero stays nominal."""
# covers: mzlab/web/draw.js, mzlab/web/disegno-precisione.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
KQ = "document.getElementById('kframe').contentWindow.ketcher"
LABELS = "[...document.getElementById('kframe').contentDocument.querySelectorAll('#mzlab-labels text')].map(t=>t.textContent)"
r = Run(port=8880, wd="/tmp/wd80")
try:
    with sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1440, "height": 900})
        def drawing():
            if not pg.is_visible("#v-draw"): pg.click("#nav button[data-v=draw]")
            pg.wait_for_function("window.TPDraw && TPDraw.ready()", timeout=90000)
        def expect(text):
            wait_for_js(pg, f"{LABELS}.includes({text!r})")
        drawing()
        def five():
            assert pg.evaluate("[...document.querySelectorAll('#lb-dec option')].map(o=>o.value).join()") == "auto,0,1,2,3,4,5,nominal"
            assert pg.input_value("#lb-dec") == "auto"
            pg.evaluate(KQ + ".setMolecule('CC(=O)Nc1ccc(O)cc1')")
            expect("exact mass 151.0633")
            open_labels(pg); pg.select_option("#lb-dec", "5"); expect("exact mass 151.06333")
            open_labels(pg); pg.select_option("#lb-dec", "0"); expect("rounded exact mass 151")
        step("No file uses four decimals and manual precision overrides it", five)
        def ion():
            open_labels(pg); pg.select_option("#lb-dec", "5"); pg.evaluate(KQ + ".setMolecule('CC(=O)[NH2+]c1ccc(O)cc1')")
            expect("m/z 152.07060")
        step("Ion m/z with five decimals", ion)
        def profiles():
            pg.evaluate(KQ + ".setMolecule('C'.repeat(35))")
            open_labels(pg); pg.select_option("#lb-dec", "nominal"); expect("nominal mass 492")
            open_labels(pg); pg.focus("#lb-dec"); pg.keyboard.press("Home"); expect("exact mass 492.5634")
            assert pg.input_value("#lb-dec") == "auto"
            # Inject the reader's two level profiles without introducing any measured samples.
            pg.evaluate("""() => {
              E.files = [{k:0,lv:1,prof1:{an:'FTMS',hr:true},prof2:{an:'ITMS',hr:false}},
                         {k:1,lv:1,prof1:{an:'TQMS',hr:false}}];
              STATO.file(1,'file');
            }""")
            try:
                expect("rounded exact mass 493")
                assert pg.inner_text("#lb-source") == "QQQ · MS1"
                pg.evaluate("""() => {const panel={type:'spec',k:0,level:2};
                  STATO.pannelli([panel],'open'); STATO.attiva(panel,'activate')}""")
                expect("exact mass 492.56")
                assert pg.inner_text("#lb-source") == "Ion trap · MS2"
                open_labels(pg); pg.select_option("#lb-dec", "0"); expect("rounded exact mass 493")
            finally:
                pg.evaluate("STATO.attiva(null,'activate'); STATO.pannelli([],'clear'); STATO.file(0,'file'); E.files=[]")
            expect("rounded exact mass 493")
            with pg.expect_download() as download: export_click(pg, "svg")
            svg = download.value.path().read_text(encoding="utf-8")
            assert "rounded exact mass" in svg and "493" in svg
        step("Auto follows a mixed session and the active MS level, manual zero reaches SVG", profiles)
        def persist():
            wait_for_js(pg, "async()=> (await (await fetch('api/notebook')).json()).labDec==='rounded'")
            pg.reload(timeout=60000); drawing()
            assert pg.input_value("#lb-dec") == "0"
            pg.evaluate(KQ + ".setMolecule('C'.repeat(35))")
            expect("rounded exact mass 493")
            pg.evaluate("NB.labDec=0; document.dispatchEvent(new Event('nbloaded'))")
            assert pg.input_value("#lb-dec") == "nominal"
            expect("nominal mass 492")
        step("Manual zero survives reload and old notebook zero restores nominal mass", persist)
finally:
    r.close()
for s in steps: print(" ", s)
r.report()
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
