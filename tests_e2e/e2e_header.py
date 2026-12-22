"""Block 4 (prompt 3): header without Isotopes, (i) About, no yellow-cells sentence, example button inside box 1."""
# covers: mzlab/web/pannelli.js, mzlab/web/fondo.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_header.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
r = Run(port=8980, wd="/tmp/wd80")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        def start():
            assert pg.locator("#np-iso").count() == 0 and "Isotopes" not in pg.inner_text("header")
            assert pg.locator("#guessnote").count() == 0
        step("no Isotopes in the header, no yellow-cells sentence", start)
        def info():
            b = pg.locator("button.hq[data-help=header]"); assert b.count() == 1 and b.get_attribute("title") == "About mzLab" and b.locator("svg").count() == 1 and b.inner_text().strip() == ""
            b.click(); pg.wait_for_timeout(300)
            assert pg.is_visible("#helppop") and pg.locator("#helppop .hp-t b").inner_text().strip() == "", "no title"
            assert pg.inner_text("#helppop .identity strong") == pg.evaluate("APP_NAME")
            assert pg.inner_text("#helppop .hp-motto") == "Open tools for open science"
            assert "processed locally" in pg.inner_text("#helppop .intro")
            build = pg.locator("#helppop .identity small")
            assert build.inner_text().startswith("Version ") and build.inner_text().count("·") == 1
            assert build.get_attribute("title").startswith("Build ") and "{" not in pg.inner_text("#helppop")
            assert pg.inner_text("#helppop .ifoot").startswith("For research and teaching") and pg.locator("#helppop .ifoot > *").count() == 3
            repo = "https://github.com/mzCommons/mzlab"
            assert pg.get_attribute("#helppop .ifoot a", "href") == repo + "/blob/main/LEGAL.md"
            assert pg.get_attribute("#helppop [data-docs]", "href") == "https://mzcommons.github.io/mzlab/docs/"
            assert pg.locator("#helppop a[href*='/releases/']").evaluate_all("aa => aa.map(a => a.href)") == [repo + "/releases/latest"]
            assert pg.is_visible("#uip-tour") and pg.is_hidden("#uip-bugbtn")
            pg.click(".hp-contact > summary")
            assert pg.is_visible("#uip-bugbtn") and pg.is_visible("#uip-sugbtn")
            assert pg.locator(".hp-contact a[href^=mailto]").count() == 0 and "@" not in pg.inner_text("#helppop")
            assert pg.get_attribute(".hp-contact a[href$=discussions]", "href") == repo + "/discussions"
            offer = pg.locator(".hp-contact a[href*='offer-files']")
            assert offer.get_attribute("href") == repo + "/discussions/new?category=offer-files"
            assert offer.inner_text().strip() == "Offer a file" and "no attachments" in offer.get_attribute("title")
            assert pg.locator(".hp-contact small").count() == 0
            pg.click(".hp-cite > summary")
            ref = pg.locator(".hp-reference")
            doi = "10.5281/zenodo.24946752"
            url = "https://doi.org/" + doi
            assert ref.is_visible() and ref.inner_text().startswith("Cristaudo F. mzLab: an open-source platform")
            assert "Zenodo; 2026." in ref.inner_text() and ref.locator("a").get_attribute("href") == url
            assert pg.inner_text("#helppop [data-cite=text]") == "Copy citation"
            assert pg.inner_text("#helppop [data-cite=bibtex]") == "BibTeX"
            pg.evaluate("() => { window.previousCopy = window.clipboardCopy; window.clipboardCopy = async parts => { window.citation = parts['text/plain']; }; }")
            for kind, start in (("text", "Cristaudo F. mzLab: an open-source platform"), ("bibtex", "@software{")):
                pg.click(f"#helppop [data-cite={kind}]")
                got = pg.evaluate("window.citation")
                assert got.startswith(start) and url in got and pg.evaluate("MZLAB_VERSION") in got and "{version}" not in got and "{lb}" not in got and "{rb}" not in got, got
            pg.evaluate("window.clipboardCopy = window.previousCopy; delete window.previousCopy; delete window.citation")
            q = r.b.new_page(); q.add_init_script("window.MZLAB_DESKTOP = true"); q.goto(f"http://127.0.0.1:{r.port}/"); wait_for_js(q, "window.qqReady")   # the box is built at load: the flag must be there first
            q.click("button.hq[data-help=header]"); wait_for_js(q, "!document.querySelector('#helppop').hidden")
            assert q.locator("#helppop a[href*='/releases/']").count() == 0 and q.is_visible("#uip-tour")
            q.close()
            assert "Minimum computer" not in pg.inner_text("#helppop"), "no minimum line: a notice shows only when the browser or computer is below it"
            assert pg.locator("#helppop").evaluate("p => p.scrollWidth <= p.clientWidth")
            pg.keyboard.press("Escape")
        step("the header info button opens the box with no email address", info)
        def centred():
            from PIL import Image; import io
            for scale in (1, 1.5, 2):
                pg.evaluate(f"document.body.style.zoom={scale}"); frames(pg)
                g = pg.evaluate("""(() => { const b = document.querySelector('button.hq[data-help=header]'), s = b.querySelector('svg'), R = e => { const r = e.getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; }; return [R(b), R(s)]; })()""")
                assert abs(g[0][0] - g[1][0]) <= 0.5 and abs(g[0][1] - g[1][1]) <= 0.5, ("the icon box is not in the middle of the button", scale, g)
            pg.evaluate("document.body.style.zoom=1"); frames(pg)
            box = pg.locator("button.hq[data-help=header]").bounding_box()
            im = Image.open(io.BytesIO(pg.screenshot(clip=box))).convert("RGB"); w, h = im.size
            bg = im.getpixel((int(w * .25), int(h * .25)))
            ink = [(x, y) for x in range(int(w * .2), int(w * .8) + 1) for y in range(int(h * .2), int(h * .8) + 1)
                   if sum(abs(a - b) for a, b in zip(im.getpixel((x, y)), bg)) > 150]
            assert ink, "no glyph drawn"
            cx = (min(x for x, _ in ink) + max(x for x, _ in ink) + 1) / 2; cy = (min(y for _, y in ink) + max(y for _, y in ink) + 1) / 2
            assert abs(cx - w / 2) <= 0.75 and abs(cy - h / 2) <= 0.75, ("the drawn glyph is off centre", cx, cy, w, h)
        step("the info glyph is centred in its button (box and drawn glyph, three zoom levels)", centred)
        def correction():
            pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t60")]); pg.wait_for_timeout(1000)
            pg.click("text=Load data"); ready(pg)
            pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]})"); pg.wait_for_timeout(2000)
            pg.evaluate("document.querySelector('.pnl.xic [data-a=cpar]').click()"); pg.wait_for_timeout(200)
            b = pg.locator('.pnl.xic [data-o="corr"]'); assert b.locator("svg").count() == 1 and "Background correction" in b.get_attribute("aria-label")      # icon of the choice + the arrow; no words in the header
            assert pg.locator('.pnl.xic [data-o="bkg"]').count() == 0, "one «Background correction» button, not two"
            assert pg.locator(".pnl.xic select[data-o=corr]").count() == 0, "no longer a plain select"
            b.click(); pg.wait_for_timeout(150)
            assert pg.locator(".pnl.xic .corrm legend").all_inner_texts() == ["From a file", "From the background"], "one menu, two labelled groups"
            items = pg.locator('.pnl.xic .corrg[data-g="1"] .corri'); assert items.count() == 6 and all(items.nth(i).locator("svg").count() == 1 for i in range(items.count()))
            t = pg.inner_text('.pnl.xic .corrg[data-g="1"]'); assert "None" in t and "Background of a stretch" in t and "Background: flat window" in t and "Automatic background" in t and "Background: polynomial" in t and "Background: arPLS" in t, t
            pg.click('.pnl.xic .corri[data-c="snip"]'); pg.wait_for_timeout(800)
            assert pg.evaluate("E.panels.find(p=>p.type==='xic').fondo.mode") == "auto" and "Automatic background" in pg.get_attribute('.pnl.xic [data-o="corr"]', "aria-label")
            pg.screenshot(path=SH + "correzione.png")
        step("Correction: a drop-down with an icon and a short label for every choice", correction)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for nme, st in steps: print(("OK   " if st == "ok" else "FAIL ") + nme + ("" if st == "ok" else "  " + st))
r.report()
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
