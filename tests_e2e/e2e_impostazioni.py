"""Settings and tour: the tour invitation dismisses itself after 30 s on a fake clock (counts as «Not now», never comes back; a pointer on it holds it), the Guided tour button of the settings
starts the tour in Dati also from Disegno, the storage section is gone (no reset: the header button is the only entry), the accessibility options sit in a submenu."""
# covers: mzlab/web/tour.js, mzlab/web/settings.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
r = Run(port=8873, wd="/tmp/wd_impost")
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL: " + str(e).split("\n")[0][:240]))
try:
    with sync_playwright() as p:
        pg = r.page(p, tour=True)
        def empty_hint():
            hint = pg.locator("#fl-hint")
            toggle = pg.locator("#uip-opening-animation")
            pg.wait_for_function("window.qqReady === true")
            hint.wait_for(state="visible")
            pg.click("#np-set")
            toggle.press("Space")
            hint.wait_for(state="hidden")
            pg.reload()
            pg.wait_for_function("window.qqReady === true")
            assert hint.is_hidden() and pg.locator("#drop").is_visible()
            assert not pg.evaluate("performance.getEntriesByType('resource').some(r => r.name.includes('leaf-wind.js'))")
            pg.click("#np-set")
            assert not toggle.is_checked()
            toggle.press("Space")
            hint.wait_for(state="visible")
            pg.evaluate("HISTORY.undo()")
            hint.wait_for(state="hidden")
            pg.evaluate("HISTORY.redo()")
            hint.wait_for(state="visible")
            pg.keyboard.press("Escape")
        step("turning off the decoration hides the entire hint immediately and after reload", empty_hint)
        pg.evaluate("try { localStorage.removeItem('mzlab.tour.lr'); localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1'); } catch (_) {}")
        pg.set_input_files("#pick", [{"name": "a.mzML", "mimeType": "application/octet-stream", "buffer": open(mz("B_FullMass-t15"), "rb").read()}]); pg.wait_for_timeout(800)
        pg.click("text=Load data"); ready(pg)
        def invite():
            pg.wait_for_selector("#tour-invito", timeout=8000); pg.mouse.move(700, 100)
            t = pg.inner_text("#tour-invito"); assert "First time?" in t and "minut" not in t, t
            assert pg.evaluate("JSON.parse(localStorage.getItem('mzlab.tour.lr')).state") == "invited"
            pg.reload(); ready(pg); pg.wait_for_timeout(1500); assert not pg.is_visible("#tour-invito"), "does not come back on reload"
            # fake timers (still running in real time) only now: installed earlier they stall the loading, and a reload on them breaks the page; the invitation opens again on them
            pg.evaluate("TOUR.chiudiInvito()"); pg.clock.install(); pg.evaluate("TOUR.mostraInvito()")
            pg.wait_for_selector("#tour-invito", timeout=8000)   # tour-dopo.js is fetched on this call: its 30 s start when the invitation is there
            pg.clock.run_for(28000); assert pg.is_visible("#tour-invito"), "still there before 30 s"
            pg.clock.run_for(3000); assert not pg.is_visible("#tour-invito"), "dismissed by itself after 30 s"
            assert pg.locator("#tour-later").count() == 1, "the dismissal is a «Not now»: the bubble on the gear says where the tour is"
            pg.clock.run_for(11000); assert pg.locator("#tour-later").count() == 0
        step("the invitation does not come back on reload and closes by itself after 30 s, like «Not now»", invite)
        def hover():
            pg.evaluate("TOUR.mostraInvito()"); pg.wait_for_selector("#tour-invito", timeout=8000)
            pg.hover("#tour-invito p"); pg.clock.run_for(60000); assert pg.is_visible("#tour-invito"), "a pointer on it keeps it"
            pg.mouse.move(700, 100); pg.clock.run_for(25000); assert pg.is_visible("#tour-invito"), "the countdown goes on from where it stopped, not from zero"
            pg.clock.run_for(8000); assert not pg.is_visible("#tour-invito"), "gone once the pointer has left for 30 s"
            pg.clock.run_for(11000)
            pg.evaluate("TOUR.mostraInvito()"); pg.wait_for_selector("#tour-invito", timeout=8000); pg.click("#tour-inv-si")
            pg.clock.run_for(31000); assert pg.locator("#tour-later").count() == 0, "no «Not now» bubble once the tour has started"
            assert pg.evaluate("TOUR.active"), "the countdown of the invitation does not touch the tour once it has started"
            pg.evaluate("TOUR.chiudi()"); wait_for_js(pg, "!TOUR.active")
        step("hovering holds the invitation; starting the tour drops its countdown", hover)
        def gear():
            pg.click("#np-set"); pg.wait_for_selector("#uipset")
            t = pg.inner_text("#uipset")
            for bad in ("Storage in the browser", "Remove files and indexes", "Free the derived files"): assert bad not in t, bad
            assert pg.locator("#uip-arch-all").count() == 0 and "Delete everything" not in t
            assert pg.locator("#uip-arch-rm").count() == 0 and pg.locator("#uip-arch-der").count() == 0
            assert pg.evaluate("document.querySelectorAll('#uipset details').length") == 0 and pg.is_visible("#uip-hc"), "readability controls are flat: no fold"
            assert pg.evaluate("[...document.querySelectorAll('#uip-list input[name=uip-font], #uip-list #uip-hc, #uip-list #uip-pal')].length") == 5
            assert pg.locator("#uip-lib").count() == 0, "spectral libraries only with HRMS files"
            assert pg.locator("#uip-xiclens").count() == 0, "the XIC lens switch moved to the spectrum toolbar (xicp)"
            assert pg.evaluate("getComputedStyle(document.getElementById('uip-pal')).appearance") == "none", "select without native arrow"
            x = pg.evaluate("(() => { const b = document.querySelector('#uip-x'); return [b.textContent, getComputedStyle(b).fontSize, getComputedStyle(b, '::before').content]; })()")
            assert x[0] == "" and x[1] == "0px", f"the close button must show the CSS icon only (one X), got {x}"
            pg.keyboard.press("Escape")
        step("settings: no storage section, one full reset, flat groups, no folds", gear)
        def opening():
            pg.click("#np-set")
            toggle = pg.get_by_role("switch", name="Opening animation")
            try:
                assert toggle.is_checked()
                toggle.press("Space")
                saved = "JSON.parse(localStorage.getItem(NOMI.KEY('prefs'))).openingAnimation !== false"
                assert not toggle.is_checked() and not pg.evaluate(saved)
                pg.click("#uip-reset")
                assert toggle.is_checked() and pg.evaluate(saved)
                pg.evaluate("HISTORY.undo()")
                assert not toggle.is_checked() and not pg.evaluate(saved)
                pg.evaluate("HISTORY.redo()")
                assert toggle.is_checked() and pg.evaluate(saved)
            finally:
                pg.keyboard.press("Escape")
        step("Opening animation defaults on, persists and follows reset, undo and redo", opening)
        def tour_from_draw():
            pg.click("#nav button[data-v=draw]"); pg.wait_for_timeout(800)
            assert pg.evaluate("S.view") == "draw"
            pg.click("button.hq[data-help=header]"); pg.wait_for_selector("#helppop"); assert pg.is_enabled("#uip-tour")
            pg.click("#uip-tour")
            wait_for_js(pg, "!!(window.TOUR && TOUR.active)")
            assert pg.evaluate("S.view") == "draw", "the tour of Drawing starts in Drawing"
        step("Guided tour from Drawing starts the tour of Drawing", tour_from_draw)
finally:
    pass
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n, "" if s == "ok" else s)
r.close()
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
