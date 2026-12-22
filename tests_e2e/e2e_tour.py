"""Guided tour of the Data view (low-resolution only): invitation, 15 steps, try-it steps, keyboard, no invitation in HR, example file."""
# covers: mzlab/web/barre-maniglie.js, mzlab/web/tour.js, mzlab/web/barra.js, mzlab/web/arrange.js, mzlab/web/suggerimenti.js, mzlab/web/pannelli.js
# covers: mzlab/web/grafici.js, mzlab/web/picchi.js, mzlab/web/tooltip.js, mzlab/web/eventi.js, mzlab/web/qaqc.js, mzlab/web/qaqc-corpo.js, mzlab/web/riferimento.js
# covers: mzlab/web/stat.js
import json, sys, os, shutil
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

r = Run(port=8894, wd="/tmp/wd94")
steps = []

def wait_hd(pg, txt):
    """Wait until the tour header shows `txt`; on timeout fail with what it shows."""
    try:
        pg.wait_for_function("document.querySelector('#tour-dialog .tour-hd')?.innerText.includes(%s)" % json.dumps(txt), timeout=10000)
    except Exception:
        found = pg.evaluate("document.querySelector('#tour-dialog .tour-hd')?.innerText")
        raise AssertionError(f"tour header {txt!r} not shown, found {found!r}")


# Prepare example files in /tmp with requested names
TMP_LR = "/tmp/Example-FullScan-15min.mzML"
TMP_HR = "/tmp/Esempio_HRMS_DDA.mzML"
shutil.copy(str(ROOT / "mzlab" / "web" / "esempi" / "FullScan-15min.mzML"), TMP_LR)
shutil.copy(str(ROOT / "mzlab" / "web" / "esempi" / "HRMS-0min.mzML"), TMP_HR)

try:
    with sync_playwright() as p:
        pg = r.page(p, tour=True)
        # Clear any existing tour state
        pg.evaluate("try { localStorage.removeItem('mzlab.tour.lr'); } catch (_) {}")

        # 1. First load of LR data shows invitation
        stage(pg, [TMP_LR])
        pg.click("text=Load data")
        ready(pg)

        pg.wait_for_selector("#tour-invito", timeout=30000)      # shown once the data are up: on a loaded machine that takes longer than 5 s
        inv_text = pg.inner_text("#tour-invito")
        assert "First time?" in inv_text and "minut" not in inv_text, inv_text

        # bottom-left corner of the window, compact, non-modal dialog
        bb = pg.locator("#tour-invito").bounding_box()
        vp = pg.viewport_size
        assert bb["y"] + bb["height"] > vp["height"] - 40, (bb, vp)
        side = pg.locator("#dfiles").bounding_box()
        assert abs((bb["x"] - side["x"]) - (side["x"] + side["width"] - bb["x"] - bb["width"])) <= 2, ("centred under the side panel", bb, side)
        assert pg.get_attribute("#tour-invito", "role") == "dialog"
        assert pg.get_attribute("#tour-invito", "aria-modal") == "false"
        assert "Start tour" in inv_text, inv_text

        # Click "Not now" -> closes; the invitation is recorded as already shown
        pg.click("#tour-inv-no")
        wait_for_js(pg, "!document.querySelector('#tour-invito') || document.querySelector('#tour-invito').hidden || !document.querySelector('#tour-invito').offsetParent", 5000)
        assert not pg.is_visible("#tour-invito"), "invitation closed by Not now"
        pg.wait_for_selector("#tour-later.on")
        assert pg.inner_text("#tour-later") == "Open Info to replay this tour." and pg.get_attribute("#tour-later", "aria-live") == "polite"
        lb, gb = pg.locator("#tour-later").bounding_box(), pg.locator("button.hq[data-help=header]").bounding_box()
        assert lb["y"] >= gb["y"] + gb["height"] and lb["x"] <= gb["x"] + gb["width"] and lb["x"] + lb["width"] >= gb["x"], ("bubble under Info", lb, gb)
        tip = pg.locator("#tour-later").evaluate("b => parseFloat(getComputedStyle(b).getPropertyValue('--tip'))")
        assert abs(lb["x"] + lb["width"] - tip - 5 - gb["x"] - gb["width"] / 2) <= 2, "arrow points at the Info icon"
        assert pg.locator("button.hq[data-help=header]:focus").count() == 1
        pg.keyboard.press("Enter")
        pg.wait_for_selector("#helppop #uip-tour")
        wait_for_js(pg, "!document.querySelector('#tour-later')", 3000)
        pg.keyboard.press("Escape")
        st = pg.evaluate("JSON.parse(localStorage.getItem('mzlab.tour.lr'))")
        assert st["state"] == "invited", st

        # Reload: invitation does not come back (the session is saved first: the reload resumes from the notebook)
        saved(pg)
        pg.reload()
        wait_for_js(pg, "typeof E !== 'undefined' && E.files && E.files.length > 0")  # the invitation shows once the data are up: wait for that state, then check it stays away
        ready(pg)
        frames(pg, 30)
        assert not pg.is_visible("#tour-invito"), "invitation does not return on reload"
        steps.append(("invitation shown on first LR load, closed by Not now, not repeated on reload", "ok"))

        # 2. Replay tour from Info: all 15 steps tested
        wait_for_js(pg, "typeof E !== 'undefined' && E.files && E.files.length > 0")  # the label reads «Rifai» only once the reloaded file is back
        pg.click("button.hq[data-help=header]")
        pg.wait_for_selector("#helppop", timeout=3000)
        assert pg.is_visible("#uip-tour") and "Replay tour" in pg.inner_text("#uip-tour")
        pg.click("#uip-tour")

        # Chapter 1, Step 1: file list
        pg.wait_for_selector("#tour-dialog", timeout=3000)
        hd = pg.inner_text("#tour-dialog .tour-hd")
        ttl = pg.inner_text("#tour-dialog h3")
        assert "Step 1 of 7 · Your data" in hd, hd
        assert ttl == "Your loaded files are here", ttl
        assert pg.get_attribute("#tour-btn-back", "disabled") is not None, "back disabled on step 1"

        # Advance to Step 2: gruppi
        pg.click("#tour-btn-next")
        wait_hd(pg, "Step 2 of 7 · Your data")
        hd = pg.inner_text("#tour-dialog .tour-hd")
        ttl = pg.inner_text("#tour-dialog h3")
        assert "Step 2 of 7 · Your data" in hd, hd
        assert ttl == "One group per experiment", ttl

        # Test Back button returns to Step 1
        pg.click("#tour-btn-back")
        wait_hd(pg, "Step 1 of 7 · Your data")
        hd = pg.inner_text("#tour-dialog .tour-hd")
        assert "Step 1 of 7 · Your data" in hd, hd

        # Advance again to Step 2, then Step 3: TIC
        pg.click("#tour-btn-next")
        wait_hd(pg, "Step 2 of 7")
        pg.click("#tour-btn-next")
        wait_hd(pg, "Step 3 of 7 · Your data")
        hd = pg.inner_text("#tour-dialog .tour-hd")
        ttl = pg.inner_text("#tour-dialog h3")
        assert "Step 3 of 7 · Your data" in hd, hd
        assert ttl == "The TIC: all the signal over time", ttl
        # Screenshot step 3 (light theme)
        pg.screenshot(path=str(HERE / "shots" / "tour_passo3.png"))

        # Advance to Step 4: istante (Try it step)
        pg.click("#tour-btn-next")
        wait_hd(pg, "Step 4 of 7 · Your data")
        hd = pg.inner_text("#tour-dialog .tour-hd")
        ttl = pg.inner_text("#tour-dialog h3")
        assert "Step 4 of 7 · Your data" in hd, hd
        assert ttl == "Pick a moment", ttl
        assert pg.is_visible("#tour-dialog .tour-try"), "try-it row visible"

        # Try it: click anywhere on TIC canvas -> should auto-advance to Step 5
        pg.click(".pnl.chrom canvas", position={"x": 150, "y": 80})
        pg.wait_for_function("document.querySelector('#tour-dialog .tour-hd')?.textContent.includes('Step 5')", timeout=5000)
        hd = pg.inner_text("#tour-dialog .tour-hd")
        ttl = pg.inner_text("#tour-dialog h3")
        assert "Step 5 of 7 · Your data" in hd, hd
        assert ttl == "The mass spectrum", ttl

        # Advance to Step 6: xic (Try it step)
        pg.click("#tour-btn-next")
        wait_hd(pg, "Step 6 of 7 · Your data")
        hd = pg.inner_text("#tour-dialog .tour-hd")
        ttl = pg.inner_text("#tour-dialog h3")
        assert "Step 6 of 7 · Your data" in hd, hd
        assert ttl == "Extract one ion (XIC)", ttl
        # Screenshot step 6 (light theme)
        pg.screenshot(path=str(HERE / "shots" / "tour_passo6.png"))

        # Try it: right-click a peak in the spectrum -> extract XIC
        # Find a label box in the spectrum
        wait_for_js(pg, "(() => { const p = E.panels.find(q => q.type === 'spec'); return !!(p && p._a && p._a.lbls && p._a.lbls.some(x => x.m != null)); })()")   # the labels are laid out once the spectrum is drawn: without them the click would land on an empty spot
        frames(pg)
        lb = pg.evaluate("(() => { const p = E.panels.find(q => q.type === 'spec'); const q = p.cv.getBoundingClientRect(); const l = p._a && p._a.lbls && p._a.lbls.filter(x => x.m != null)[0]; return l ? { x: q.left + l.x + l.w / 2, y: q.top + l.y + l.h / 2 } : { x: q.left + q.width / 2, y: q.top + q.height / 2 }; })()")
        pg.mouse.click(lb["x"], lb["y"], button="right")
        pg.wait_for_selector("#ctx", timeout=3000)
        pg.locator("#ctx div", has_text="Extract XIC").first.click()

        # Step 6 auto-advances to Step 7 when XIC panel is created
        pg.wait_for_function("document.querySelector('#tour-dialog .tour-hd')?.textContent.includes('Step 7')", timeout=5000)
        hd = pg.inner_text("#tour-dialog .tour-hd")
        ttl = pg.inner_text("#tour-dialog h3")
        assert "Step 7 of 7 · Your data" in hd, hd
        assert ttl == "The XIC you extracted", ttl
        assert pg.is_visible(".pnl.xic"), "new xic panel exists"
        assert pg.is_visible("#tour-btn-cont") and pg.is_visible("#tour-btn-fine-cap1"), "end of chapter 1 choices visible"
        steps.append(("chapter 1 steps 1-7: auto-advance on TIC click and XIC extraction, targets correct", "ok"))

        # Click Continue to go to Chapter 2
        pg.click("#tour-btn-cont")
        wait_hd(pg, "Step 1 of 8 · Tools and moving around")
        hd = pg.inner_text("#tour-dialog .tour-hd")
        ttl = pg.inner_text("#tour-dialog h3")
        assert "Step 1 of 8 · Tools and moving around" in hd, hd
        assert ttl == "Zoom in and back out", ttl

        # 3. Keyboard test in Chapter 2
        # Check focus is on Next
        focused_id = pg.evaluate("document.activeElement.id")
        assert focused_id == "tour-btn-next", f"expected focus on tour-btn-next, got {focused_id}"

        # Enter advances to Step 2: tasti
        pg.keyboard.press("Enter")
        wait_hd(pg, "Step 2 of 8 · Tools and moving around")
        hd = pg.inner_text("#tour-dialog .tour-hd")
        ttl = pg.inner_text("#tour-dialog h3")
        assert "Step 2 of 8 · Tools and moving around" in hd, hd
        assert ttl == "The chromatogram cursor", ttl

        # ArrowLeft goes back to Step 1
        pg.keyboard.press("ArrowLeft")
        wait_hd(pg, "Step 1 of 8 · Tools and moving around")
        hd = pg.inner_text("#tour-dialog .tour-hd")
        assert "Step 1 of 8 · Tools and moving around" in hd, hd

        # ArrowRight advances to Step 2
        pg.keyboard.press("ArrowRight")
        wait_hd(pg, "Step 2 of 8 · Tools and moving around")
        hd = pg.inner_text("#tour-dialog .tour-hd")
        assert "Step 2 of 8 · Tools and moving around" in hd, hd

        # Escape exits and saves skipped
        pg.keyboard.press("Escape")
        pg.wait_for_selector("#tour-dialog", state="hidden", timeout=10000)
        assert not pg.is_visible("#tour-dialog"), "dialog closed by Escape"
        st = pg.evaluate("JSON.parse(localStorage.getItem('mzlab.tour.lr'))")
        assert st["state"] == "skipped", st
        # Focus returned to Info
        assert pg.locator("button.hq[data-help=header]:focus").count() == 1, "focus returns to Info"
        steps.append(("keyboard controls: Enter advances, ArrowLeft back, ArrowRight advances, Esc exits", "ok"))

        # 4. Finish all steps of Chapter 2
        pg.evaluate("TOUR.vai(2, 2)") # go to step 3
        wait_hd(pg, "Step 3 of 8")

        # Step 3: add («Switching files» is skipped: with one file the picker is not shown)
        hd = pg.inner_text("#tour-dialog .tour-hd")
        assert "Step 3 of 8 · Tools and moving around" in hd, hd
        assert pg.inner_text("#tour-dialog h3") != "Switching files"

        # Step 4: arrange (the handle of the panels)
        pg.click("#tour-btn-next")
        wait_for_js(pg, "document.querySelector('#tour-dialog .tour-hd').innerText.includes('Step 4 of 8')")
        hd = pg.inner_text("#tour-dialog .tour-hd")
        assert "Step 4 of 8 · Tools and moving around" in hd, hd
        assert pg.inner_text("#tour-dialog h3") == "Place charts side by side"

        # Step 5: panel
        pg.click("#tour-btn-next")
        wait_for_js(pg, "document.querySelector('#tour-dialog .tour-hd').innerText.includes('Step 5 of 8')")
        hd = pg.inner_text("#tour-dialog .tour-hd")
        assert "Step 5 of 8 · Tools and moving around" in hd, hd

        # Step 6: bar
        pg.click("#tour-btn-next")
        wait_for_js(pg, "document.querySelector('#tour-dialog .tour-hd').innerText.includes('Step 6 of 8')")
        hd = pg.inner_text("#tour-dialog .tour-hd")
        assert "Step 6 of 8 · Tools and moving around" in hd, hd

        # Step 7: method
        pg.click("#tour-btn-next")
        wait_for_js(pg, "document.querySelector('#tour-dialog .tour-hd').innerText.includes('Step 7 of 8')")
        hd = pg.inner_text("#tour-dialog .tour-hd")
        assert "Step 7 of 8 · Tools and moving around" in hd, hd

        # Step 8: Info
        pg.click("#tour-btn-next")
        wait_for_js(pg, "document.querySelector('#tour-dialog .tour-hd').innerText.includes('Step 8 of 8')")
        hd = pg.inner_text("#tour-dialog .tour-hd")
        ttl = pg.inner_text("#tour-dialog h3")
        assert "Step 8 of 8 · Tools and moving around" in hd, hd
        assert ttl == "Tour and help", ttl
        pg.wait_for_function("""() => {
            const spot = document.querySelector('#tour-spotlight').getBoundingClientRect();
            const info = document.querySelector('button.hq[data-help=header]').getBoundingClientRect();
            return Math.abs(spot.left + spot.width/2 - info.left - info.width/2) < 2
                && Math.abs(spot.top + spot.height/2 - info.top - info.height/2) < 7;
        }""", timeout=3000)
        assert pg.is_visible("#tour-btn-fine") and "Finish" in pg.inner_text("#tour-btn-fine")

        # Click Fine -> finishes and saves fatto
        pg.click("#tour-btn-fine")
        pg.wait_for_selector("#tour-dialog", state="hidden", timeout=10000)
        assert not pg.is_visible("#tour-dialog")
        st = pg.evaluate("JSON.parse(localStorage.getItem('mzlab.tour.lr'))")
        assert st["state"] == "done", st
        steps.append(("chapter 2 steps completed with Fine, saves state done", "ok"))

        # every step finds its target visible (the toolbar, the file drawer opened for its step and closed after it)
        pg.goto(f"http://127.0.0.1:{r.port}/"); ready(pg)
        pg.evaluate("localStorage.setItem('mzlab.tour.lr', JSON.stringify({state:'skipped'}))")
        pg.evaluate("window.BARRA && BARRA.isOpen() && BARRA.close(false)"); pg.wait_for_timeout(300)      # a drawer left open (the state is saved) would stay open after the «file» step: that is not what is measured here
        SPOT = "(()=>{const s=document.querySelector('#tour-spotlight');if(!s)return null;const r=s.getBoundingClientRect();return [Math.round(r.left),Math.round(r.top),Math.round(r.width),Math.round(r.height)]})()"
        for cap, n in ((1, 7), (2, 8)):      # one file loaded: «Switching files» is not in the list
            for i in range(n):
                pg.evaluate(f"TOUR.vai({cap}, {i})")
                wait_hd(pg, f"Step {i + 1} of {n}")
                hd = pg.inner_text("#tour-dialog .tour-hd")
                assert f"Step {i + 1} of {n}" in hd, (cap, i, hd)           # a step with no target is skipped: the number would jump
                sp = pg.evaluate(SPOT); assert sp and sp[2] > 10 and sp[3] > 10, (cap, i, sp)
                assert pg.evaluate("document.querySelector('#dfiles') && getComputedStyle(document.querySelector('#dfiles')).display !== 'none'") == (cap == 1 and i in (0, 1)), (cap, i)
                if cap == 2 and i == 5:
                    bar = pg.evaluate("(()=>{const b=document.querySelector('#stbar').getBoundingClientRect();return [Math.round(b.left),Math.round(b.top)]})()")
                    assert abs(sp[0] - bar[0]) < 20 and abs(sp[1] - bar[1]) < 20, (sp, bar)      # the «barra» step points at the toolbar
        pg.click("#tour-btn-skip")
        # the invitation (bottom left) is not covered by the toolbar or by the drawer
        pg.evaluate("localStorage.removeItem('mzlab.tour.lr')"); saved(pg); pg.reload(); ready(pg); pg.wait_for_selector("#tour-invito", timeout=30000)
        for vp in ((1280, 800), (1024, 1366), (1500, 1000)):
            pg.set_viewport_size({"width": vp[0], "height": vp[1]}); pg.wait_for_timeout(300)
            pg.evaluate("BARRA.setTab('file',{noFocus:true,instant:true})"); pg.wait_for_timeout(300)
            top = pg.evaluate("(()=>{const b=document.querySelector('#tour-inv-si').getBoundingClientRect();const e=document.elementFromPoint(b.x+b.width/2,b.y+b.height/2);return !!(e&&e.closest('#tour-invito'))})()")
            assert top, vp
            bb = pg.locator("#tour-invito").bounding_box(); assert bb["x"] < 40 and bb["y"] + bb["height"] > vp[1] - 40, (vp, bb)
            pg.evaluate("BARRA.close(false)")
        pg.set_viewport_size({"width": 1500, "height": 2200})
        steps.append(("every tour step finds its target visible; the «file» step opens and closes the drawer; the invitation is not covered", "ok"))

        # 5. Text of step 1 and buttons
        pg.goto(f"http://127.0.0.1:{r.port}/")
        ready(pg)
        pg.evaluate("TOUR.inizia(1, 0)")
        wait_hd(pg, "Step 1 of 7 · Your data")
        hd = pg.inner_text("#tour-dialog .tour-hd")
        ttl = pg.inner_text("#tour-dialog h3")
        btn_txt = pg.inner_text("#tour-btn-next")
        skip_txt = pg.inner_text("#tour-btn-skip")
        assert "Step 1 of 7 · Your data" in hd, hd
        assert ttl == "Your loaded files are here", ttl
        assert btn_txt == "Next", btn_txt
        assert skip_txt == "Skip tour", skip_txt
        pg.click("#tour-btn-skip")
        steps.append(("headers, titles and buttons of the tour are in English", "ok"))

        # 6. HR mode: no invitation, tour available from Info
        pg.evaluate("fetch('api/new', {method:'POST', body:JSON.stringify({fresh:true})})")
        pg.reload()
        pg.wait_for_selector("#drop", timeout=60000)
        pg.evaluate("localStorage.removeItem('mzlab.tour.lr')")

        pg.set_input_files("#pick", [TMP_HR])
        pg.wait_for_selector("text=Load data", timeout=30000)
        pg.click("text=Load data")
        ready(pg)

        assert pg.evaluate("window.BANCO && BANCO.on()"), "in HR mode"
        assert not pg.is_visible("#tour-invito"), "no invitation in HR mode"

        pg.click("button.hq[data-help=header]")
        pg.wait_for_selector("#helppop", timeout=3000)
        assert pg.is_visible("#uip-tour"), "Take tour is in Info in HR mode too (its own tour: e2e_tour_hr)"
        pg.keyboard.press("Escape")
        steps.append(("HR mode: no invitation, tour button in Info", "ok"))

        # The sample table always starts the example tour. The first file adds a step only when its row is visible.
        for files_open, count in ((False, 8), (True, 9)):
            pg.evaluate("fetch('api/new', {method:'POST', body:JSON.stringify({fresh:true})})")
            pg.evaluate("open => localStorage.setItem('mzlab.bar.lr', JSON.stringify({tab:'file', open}))", files_open)
            pg.evaluate("localStorage.removeItem('mzlab.tour.lr')")
            pg.reload()
            pg.wait_for_selector("#drop", timeout=60000)
            assert pg.evaluate("typeof E === 'undefined' || !E.files || !E.files.length"), "no files loaded"
            pg.wait_for_function("window.BARRA && !!document.querySelector('#sb-toggle').onclick")
            assert pg.get_attribute("#sb-toggle", "aria-pressed") == str(files_open).lower()
            pg.click("button.hq[data-help=header]")
            pg.wait_for_selector("#helppop", timeout=3000)
            assert pg.is_visible("#uip-tour") and pg.inner_text("#uip-tour").strip() == "Take tour"
            pg.click("#uip-tour")

            pg.wait_for_selector("#tour-dialog", timeout=35000)
            hd = pg.inner_text("#tour-dialog .tour-hd")
            ttl = pg.inner_text("#tour-dialog h3")
            assert f"Step 1 of {count} · Your data" in hd, hd
            assert ttl == "Pick the samples here", ttl
            assert pg.evaluate("E.files.length") == 1, f"expected 1 file, got {pg.evaluate('E.files.length')}"
            assert pg.is_visible("#flst .fl[data-k]") == files_open
            pg.click("#tour-btn-skip")
            assert pg.evaluate("JSON.parse(localStorage.getItem('mzlab.bar.lr')).open") == files_open
            steps.append((f"example tour starts on the sample table and keeps the saved Files choice ({count} steps)", "ok"))

        late = [e for e in r.errs if "i18n: key asked before the rest" in str(e)]      # every page of the tour: no text asked before the whole catalog
        assert not late and pg.evaluate("I18N.late.size") == 0, late
        steps.append(("no browser console errors", "ok"))

    r.close()
except Exception as e:
    import traceback
    steps.append(("run", f"FAIL line {traceback.extract_tb(e.__traceback__)[-1].lineno}: {type(e).__name__} {e}"))      # the line says which step broke: an empty message is not enough in the CI log
    r.close()

for s in steps:
    print(" ", s)
r.report()
