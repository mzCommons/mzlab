"""Instrument files (.lcd, .wiff2, .d: the ones the engine cannot convert; .raw and .wiff are converted by it, lettura nativa) dropped in the start page: ONE notice for the whole loading (count + collapsible names, max 5 + «and N more»),
the openable mzML still loads, no repeated notice for the same group, and the «How to convert» button opens the help box (5 MSConvert steps) from the mouse and from the keyboard."""
# covers: mzlab/web/shell.js, mzlab/web/zip-open.js
import io, sys, os, zipfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import synth
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_converti.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
def blob(name, data=b"X"): return {"name": name, "mimeType": "application/octet-stream", "buffer": data}
def lum(rgb):
    c = [(v / 255) ** 2.2 if v / 255 > 0.04 else v / 255 / 12.92 for v in rgb]
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
r = Run(port=8991, wd="/tmp/wd_converti")
try:
    shutil.rmtree("/tmp/s_converti", ignore_errors=True)
    mz = synth.make_series("/tmp/s_converti", [0], blank=False, std=False)[0]
    mzbuf = open(mz, "rb").read()
    with sync_playwright() as p:
        pg = r.page(p)
        raws = [blob(f"campione{i}.lcdx") for i in range(1, 6)]
        def drop():
            pg.set_input_files("#pick", raws + [blob("s_t0.mzML", mzbuf)])
            pg.wait_for_function("document.querySelector('#unopen') && !document.querySelector('#unopen').hidden", timeout=15000)
            t = pg.inner_text("#unopen")
            assert "5" in t and ".lcd" in t, t
            assert pg.locator("#unopen").count() == 1 and pg.locator("#up .fail, #up .recipe").count() == 0
            assert pg.locator("[aria-live=polite]:visible").count() <= 1 or pg.locator("#unopen[aria-live=polite]").count() == 1
            pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length==1", timeout=15000)
        step("5 .lcd + 1 mzML: one notice with 5, the mzML is loaded, nothing else", drop)
        def names():
            assert pg.locator("#unopen details.unopen-names").count() == 1
            assert pg.locator("#unopen details.unopen-names li:visible").count() == 0       # collapsed
            pg.locator("#unopen details.unopen-names summary").click()
            lis = pg.locator("#unopen details.unopen-names li").all_inner_texts()
            assert len(lis) == 5 and all(".lcd" in x for x in lis), lis      # exactly 5 names, none hidden by «and N more» when n == 5
        step("the names are in a collapsible list (max 5)", names)
        def guide():
            assert pg.locator("#convhelp").count() == 0, "the start page has no «Don't have mzML files?» section"
            assert pg.locator("#helppop").is_hidden(), "the guide does not open by itself"
        step("no guide section on the page and nothing opens by itself", guide)
        def button_kbd():
            # Focus can scroll the notice into view. A pending scroll would dismiss the help on opening.
            trigger = "#unopen [data-help=convert]"
            pg.focus(trigger)
            wait_still(pg, trigger)
            # help.js closes the box on any scroll: a late scroll of the page (focus, layout) right after opening shuts it again. Open it again when that happens.
            for _ in range(4):
                pg.focus(trigger); wait_still(pg, trigger); pg.keyboard.press("Enter")
                try: pg.wait_for_selector("#helppop", state="visible", timeout=1500); wait_still(pg, "#helppop")
                except Exception: continue
                if pg.locator("#helppop").is_visible(): break
            assert pg.locator("#helppop").is_visible()
            assert pg.locator("#helppop ol li").count() == 5
            a = pg.locator("#helppop a")
            assert a.get_attribute("rel") == "noopener noreferrer" and a.get_attribute("target") == "_blank" and a.get_attribute("href").startswith("https://proteowizard")
            pg.keyboard.press("Escape"); assert pg.locator("#helppop").is_hidden()
            assert pg.locator("#unopen").is_visible(), "Esc should close only the help box"
        step("«How to convert» opens the help box with 5 steps and a safe external link; Esc closes it", button_kbd)
        def again():
            pg.locator("#unopen [data-a=close]").click(); assert pg.locator("#unopen").is_hidden()
            pg.set_input_files("#pick", raws)
            pg.wait_for_timeout(800); assert pg.locator("#unopen").is_hidden(), "same group dropped again: no second notice"
        step("close button; the same group dropped again gives no new notice", again)
        def wiff_mixed():
            pg.set_input_files("#pick", [blob("b.wiff2"), blob("e.wiff2"), blob("c.d"), blob("x.lcdx"), blob("y.lcdx"), blob("z.xyz"), blob("q.txt")])      # a .wiff with its .scan is converted by the engine
            pg.wait_for_function("!document.querySelector('#unopen').hidden", timeout=10000)
            t = pg.inner_text("#unopen")
            assert "2 SCIEX .wiff2 files" in t and "2 Shimadzu .lcdx files" in t and ".wiff" in t and "ignored" in t and "z.xyz" in t and "q.txt" not in t, repr(t)
            pg.locator("#unopen details.unopen-names summary").click()
            assert pg.locator("#unopen details.unopen-names li").count() == 5, "5 names, no «and N more»"
            pg.focus("#unopen [data-a=close]")
            pg.keyboard.press("Escape"); assert pg.locator("#unopen").is_hidden(), "Esc closes"
        step("mixed .wiff/.d/.lcd and unknown formats: one notice, one line per kind; Esc closes", wiff_mixed)
        def known_vs_unknown():
            pg.set_input_files("#pick", [blob("k1.wiff2"), blob("k2.lcdx"), blob("k3.baf"), blob("u1.xyz"), blob("u2.docx"), blob("s_t0.mzML", mzbuf)])
            pg.wait_for_function("!document.querySelector('#unopen').hidden", timeout=10000)
            ps = pg.locator("#unopen p").all_inner_texts()
            known = [x for x in ps if "recognized" in x]
            assert len(known) == 3 and any("SCIEX .wiff2" in x for x in known) and any("Shimadzu .lcdx" in x for x in known) and any("Bruker .baf" in x for x in known), ps
            unk = [x for x in ps if "ignored" in x]
            assert len(unk) == 1 and "2 files" in unk[0] and "u1.xyz" in unk[0] and "k1.wiff2" not in unk[0] and "recognized" not in unk[0], ps
            assert pg.locator("#unopen[aria-live=polite]").count() == 1 and pg.locator("#unopen [data-help=convert]").count() == 1
        step("mixed drop: wiff2 + lcdx + baf named by vendor and format, unknown files in their own line, one notice", known_vs_unknown)
        def more():
            pg.set_input_files("#pick", [blob(f"m{i}.lcdx") for i in range(8)])
            pg.wait_for_function("!document.querySelector('#unopen').hidden", timeout=10000)
            pg.locator("#unopen details.unopen-names summary").click()
            assert pg.locator("#unopen details.unopen-names li").count() == 6 and "3" in pg.locator("#unopen details.unopen-names li").last.inner_text()
        step("more than 5 names: «and 3 more»", more)
        def en():
            pg.goto(f"http://127.0.0.1:{r.port}/"); pg.wait_for_timeout(800)
            pg.set_input_files("#pick", [blob(f"e{i}.lcdx") for i in range(5)])
            pg.wait_for_function("!document.querySelector('#unopen').hidden", timeout=10000)
            t = pg.inner_text("#unopen"); assert "5 Shimadzu .lcdx files: recognized, not supported yet" in t, t
            pg.set_input_files("#pick", [blob("w.wiff2"), blob("w.xyz")]); pg.wait_for_function("document.querySelector('#unopen').innerText.includes('SCIEX .wiff2')", timeout=10000)
            t = pg.inner_text("#unopen"); assert "SCIEX .wiff2 file: recognized, not supported yet" in t and "ignored, not a mass-spectrometry file we know: w.xyz" in t, t
        step("English text", en)
        def zips():
            # a .zip is opened (zip-open.js): one that cannot be read, or holds nothing we read, says so in its own words and is not «not a mass-spectrometry file»
            pg.set_input_files("#pick", [blob("a.zip"), blob("b.ZIP"), blob("c.xyz")]); pg.wait_for_function("document.querySelector('#unopen').innerText.includes('.zip cannot be read')", timeout=20000)
            t = pg.inner_text("#unopen"); assert "2 files could not be read (a.zip, b.ZIP): This .zip cannot be read (not a zip): it is cut short or damaged. Copy or download it again." in t and "ignored, not a mass-spectrometry file we know: c.xyz" in t, t
            pg.set_input_files("#pick", [blob("solo.zip")]); pg.wait_for_function("document.querySelector('#unopen').innerText.includes('solo.zip: This .zip cannot be read')", timeout=20000)
            assert "not a mass-spectrometry file" not in pg.inner_text("#unopen")
            buf = io.BytesIO()
            with zipfile.ZipFile(buf, "w", zipfile.ZIP_STORED) as z: z.writestr("notes.txt", "text")
            pg.set_input_files("#pick", [blob("text.zip", buf.getvalue())]); pg.wait_for_function("document.querySelector('#unopen').innerText.includes('holds no mass-spectrometry file we know')", timeout=20000)
            t = pg.inner_text("#unopen"); assert "This .zip holds no mass-spectrometry file we know: notes.txt." in t, t
        step("a .zip gets its own notice", zips)
        def contrast():
            for th in ("light", "dark"):
                pg.evaluate(f"document.documentElement.dataset.theme='{th}'")
                pg.set_input_files("#pick", [blob(f"{th}{i}.lcdx") for i in range(3)])
                pg.wait_for_function("!document.querySelector('#unopen').hidden", timeout=10000)
                c = pg.evaluate("""()=>{const u=document.querySelector('#unopen'),cs=getComputedStyle(u);const p=s=>s.match(/\\d+(\\.\\d+)?/g).slice(0,3).map(Number);return [p(cs.color),p(cs.backgroundColor)]}""")
                a, b = lum(c[0]), lum(c[1]); ratio = (max(a, b) + .05) / (min(a, b) + .05)
                assert ratio >= 4.5, (th, c, ratio)
            pg.evaluate("delete document.documentElement.dataset.theme")
        step("contrast >= 4.5:1 in light and dark", contrast)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
