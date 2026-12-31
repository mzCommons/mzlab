"""English mode, part B (loading): header, start screen, example choice, tables, upload errors and recipes, loading screen, gear and the
Italian words left on screen. Synthetic data, no real lab files."""
# covers: mzlab/web/avvio.js, mzlab/web/diagnosi.js
import sys, os, re, shutil; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools"))
from lib import *
import synth
import controlla_i18n as ci
step = steps = Steps()
# words that are Italian AND English-looking are not in the list; the few that the English texts really use are removed here
WORDS = ci.ITALIAN_WORDS - {"come", "dati", "file-non", "ora", "sia", "tra", "fra", "anche", "solo", "poi"}
def italian_on_screen(pg):
    t = pg.evaluate("""() => { const out = []; const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_ELEMENT);
        for (let e = walk.currentNode; e; e = walk.nextNode()) { if (e.closest('script,style')) continue; if (!e.checkVisibility()) continue;
          for (const n of e.childNodes) if (n.nodeType === 3) out.push(n.nodeValue);
          for (const a of ['title', 'placeholder', 'aria-label', 'alt']) if (e.getAttribute(a)) out.push(e.getAttribute(a)); }
        return out.join(' | '); }""")
    return sorted({w for w in re.findall(r"[A-Za-zÀ-ÿ]+", t) if w.lower() in WORDS})
r = Run(port=8830 + 110, wd="/tmp/wd_ingl_b")
try:
    with sync_playwright() as p:
        url = f"http://127.0.0.1:{r.port}/"
        b = p.chromium.launch()
        c = b.new_context(locale="en-US", viewport={"width": 1500, "height": 1400}); pg = c.new_page()
        pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg.goto(url); pg.wait_for_selector("#start:not([hidden])", timeout=60000)
        def header():
            h = pg.inner_text("header")
            for w in ("Adducts & losses", "Periodic table", "Search"): assert w in h, (w, h)
            assert pg.locator("#np-ad").count() == 0 and pg.get_attribute("#np-pt", "aria-label") == "Periodic table"
            assert "PubChem" not in open_search(pg), "PubChem is not in Search"
            pg.keyboard.press("Escape")
            assert pg.get_attribute("header .hq", "title") == "About mzLab", pg.get_attribute("header .hq", "title")
        step("header in English", header)
        def start():
            assert "Drop files here" in pg.inner_text("#drop")
            assert "Try example files" in pg.inner_text("#demobtn")
            assert not pg.get_attribute("#drop", "title")
            assert not pg.get_attribute("#drop", "aria-describedby")
            assert not pg.locator("#reader-formats").count()
            assert not italian_on_screen(pg), italian_on_screen(pg)
        step("start screen in English, no Italian words", start)
        def demo():
            if not pg.is_visible("#demochoice"): pg.click("#demobtn")
            t = pg.inner_text("#demochoice"); assert "5 files · 28 MB" in t and "2 files · 10 MB" in t, t
            assert "5 full scan files" in pg.text_content("#demo-tip-full") and pg.get_attribute("[data-demo=full]", "aria-describedby") == "demo-tip-full"
            groups = pg.evaluate("[...document.querySelectorAll('#demochoice [role=group]')].map(g => [document.getElementById(g.getAttribute('aria-labelledby')).innerText.trim(), [...g.querySelectorAll('[data-demo]')].map(b => b.dataset.demo)])")
            assert groups == [["LC · low resolution", ["full", "ms2", "mrm"]], ["LC · high resolution", ["hrms"]], ["GC", ["gc"]]], groups
            assert "1 file · 3 MB" in t, t
            pg.click("#demobtn")
        step("example choice", demo)
        def upload():
            shutil.rmtree("/tmp/s_ingl_b", ignore_errors=True)
            files = synth.make_series("/tmp/s_ingl_b", [0, 15, 60]); stage(pg, files)
            t = pg.inner_text("#flist")
            for w in ("Experiment", "Role", "Time", "Size", "Sample", "Blank"): assert w in t, (w, t)
            assert pg.locator("#flist input[data-k=use]").count() == len(files), t      # a clean loading shows no summary line, only a row per file
            assert not italian_on_screen(pg), italian_on_screen(pg)
        step("file table in English", upload)
        def errors():
            open("/tmp/x_ingl_b.xyz", "w").write("x")
            pg.set_input_files("#pick", "/tmp/x_ingl_b.xyz"); pg.wait_for_timeout(800)
            t = pg.inner_text("#unopen"); assert "not a mass-spectrometry file we know" in t and "x_ingl_b.xyz" in t, t
            open("/tmp/y_ingl_b.raw", "w").write("x")
            pg.set_input_files("#pick", "/tmp/y_ingl_b.raw")
            ok_raw = "(t => t.includes('File type not accepted: y_ingl_b.raw') || t.includes('The reader of this format did not download (thermo)') || t.includes('The start of y_ingl_b.raw (1 bytes) is not that of a .raw file'))(document.body.innerText)"
            pg.wait_for_function(f"() => {ok_raw}", timeout=60000)       # a .raw is read in the browser by the thermo module: one the reader does not recognise says so, in English (the site of the tests has no readers module: then the note says the reader did not download, err.file.moduleLoad, also in English)
            t = pg.inner_text("body"); assert "File type not accepted: y_ingl_b.raw" in t or "The reader of this format did not download (thermo)" in t or "is not that of a .raw file" in t, [l for l in t.split("\n") if "raw" in l]
            open("/tmp/z_ingl_b.mzML", "w").write("not xml")
            pg.set_input_files("#pick", "/tmp/z_ingl_b.mzML"); pg.wait_for_timeout(800)
            assert not italian_on_screen(pg), italian_on_screen(pg)
        step("upload errors and recipes in English", errors)
        def load():
            pg.click("#opbtn"); ready(pg)
            assert pg.evaluate("E.files.length") >= 3
        step("open the files", load)
        def gear():
            pg.click("#np-set"); pg.wait_for_selector("#uip-list")
            pg.evaluate("document.querySelectorAll('#uipset details.imp-g').forEach(g => g.open = true)")       # the folding groups (assistant, diagnostics) open
            t = pg.inner_text("#uipset")
            for w in ("Settings", "Theme", "System", "Chart colors", "High contrast"): assert w.lower() in t.lower(), (w, t)
            assert "By file" in pg.evaluate("[...document.querySelectorAll('#uip-pal option')].map(o => o.textContent)"), "palette names"
        step("gear in English", gear)
        def phrase():
            pg.evaluate("loading(true)"); pg.wait_for_timeout(300)
            assert pg.inner_text("#ldmsg").strip(". \n") != ""
            assert pg.evaluate("[...Array(16)].every((_, i) => !/[à-ù]/.test(I18N.t('load.phrase.' + (i + 1))))")
            pg.evaluate("loading(false)")
        step("loading phrases in English", phrase)
        b.close()
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
