"""Desktop update notice (mzlab/web/aggiorna.js) with a simulated Tauri: silent check, manual check, download with progress, restart, new app, errors, once a day; release and opt-in build notices."""
# covers: mzlab/web/aggiorna.js, mzlab/web/aggiorna-app.js, mzlab/web/aggiorna-auto.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
FAKE = """window.MZLAB_DESKTOP = true; window.__calls = []; window.__reply = {}; window.__handlers = {}; window.MZLAB_NO_AUTO_UPD = true;
window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push(c); (window.__args ||= {})[c] = a; const r = window.__reply[c]; if (r === 'throw') throw new Error('x');
    if (c === 'update_apply' && window.__handlers['update-progress']) window.__handlers['update-progress']({ payload: { done: 1, total: 2, bytes: 2.4e6, total_bytes: 5.7e6 } });
    if (c === 'selfupdate_prefetch' && window.__handlers['selfupdate-progress']) window.__handlers['selfupdate-progress']({ payload: { bytes: 2e6, total: 8e6 } });
    if (c === 'selfupdate_install' && window.__handlers['selfupdate-progress']) window.__handlers['selfupdate-progress']({ payload: { bytes: 4e6, total: 8e6 } });
    return JSON.stringify(r || {}); } },
  event: { listen: async (n, f) => { window.__handlers[n] = f; return () => { delete window.__handlers[n]; }; } } };"""
r = Run(port=8925, wd="/tmp/wd_aggiorna")
try:
    with sync_playwright() as p:
        r.b = p.chromium.launch()
        ctx = r.b.new_context(viewport={"width": 1400, "height": 900})
        pg = ctx.new_page(); pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        pg.add_init_script(FAKE)
        pg.add_init_script("try{localStorage.setItem('mzlab.bg.off','1')}catch(_){}")      # the value of the old background switch, dropped at load
        pg.goto(f"http://127.0.0.1:{r.port}/"); pg.wait_for_timeout(7500)      # past the start-up release check (6 s): a late one would redraw the chip mid-step
        # su() removes the boxes of earlier steps but not their 20 s auto-close timer (avvisoAuto, explore.js): a stale one firing later draws
        # a chip in the middle of a step; no step here tests the auto-close, so on this page the notices stay until closed
        pg.evaluate("() => { const f = window.avvisoAuto; window.avvisoAuto = (el, o = {}) => f(el, { ...o, ms: 1e9 }); }")
        def box(): return pg.inner_text("#updbox") if pg.query_selector("#updbox") else ""
        def run(reply, silent, cmd="update_check"):
            pg.evaluate("document.getElementById('updbox')?.remove()")
            pg.evaluate("r=>{window.__calls=[];window.__reply={update_check:r,selfupdate_check:{status:'none'}}}", reply)
            pg.evaluate(f"DESKUPD.check({str(silent).lower()})"); pg.wait_for_timeout(200)
        def manual(reply, apply):
            # a check by hand that finds an update downloads it at once: no «Download» click
            pg.evaluate("document.getElementById('updbox')?.remove()")
            pg.evaluate("([r,a])=>{window.__calls=[];window.__reply={update_check:r,update_apply:a,selfupdate_check:{status:'none'}}}", [reply, apply])
            pg.evaluate("DESKUPD.check(false)"); pg.wait_for_timeout(200)
        def lite(on):
            # Light mode faked (leggera.js): holds the background download of a new app version
            pg.evaluate("on => { if (!('__lg' in window)) window.__lg = window.LEGGERA; window.LEGGERA = on ? { on: () => true } : window.__lg; }", on)
        def silent_quiet():
            run({"status": "uptodate"}, True); assert box() == "", box()
            run({"status": "error", "error_key": "update.error.offline"}, True); assert box() == "", box()
            calls = pg.evaluate("__calls"); assert calls == ["update_check"], calls
        step("the silent check says nothing when up to date or on error", silent_quiet)
        def manual_uptodate():
            run({"status": "uptodate"}, False); assert pg.query_selector("#updbox [data-a=close]")
            assert pg.query_selector("#updbox [data-a=back]") is None, "nothing to go back to: no «Previous version»"
            pg.click("#updbox [data-a=close]"); assert pg.query_selector("#updbox") is None
        step("the manual check says it is up to date and closes", manual_uptodate)
        def settings_focus():
            pg.evaluate("window.__reply={update_check:{status:'uptodate'},selfupdate_check:{status:'none'}}")
            pg.locator("#np-set").press("Enter")
            pg.locator("#uip-upd").press("Enter")
            pg.wait_for_selector("#updbox [data-a=close]:focus", timeout=3000)
            pg.keyboard.press("Enter")
            assert pg.query_selector("#updbox") is None and pg.query_selector("#np-set:focus")
        step("the Settings check focuses Close and Enter returns to the gear", settings_focus)
        def fallback_focus():
            pg.evaluate("""window.__reply={update_check:{status:'uptodate'},selfupdate_check:{status:'error'},
                release_check:{status:'newer',version:'9.0.7'}}""")
            pg.locator("#np-set").press("Enter")
            pg.locator("#uip-upd").press("Enter")
            pg.wait_for_selector("#relbox:focus", timeout=3000)
            pg.keyboard.press("Tab")
            assert pg.query_selector("#relbox a:focus")
            pg.keyboard.press("Tab")
            assert pg.query_selector("#relbox button:focus")
            pg.keyboard.press("Enter")
            assert not pg.query_selector("#relbox") and pg.query_selector("#np-set:focus")
        step("manual fallback release link takes focus and Close returns to Settings", fallback_focus)
        def offline_escape():
            pg.evaluate("window.__reply={update_check:{status:'error',error_key:'update.error.offline'},selfupdate_check:{status:'none'}}")
            pg.locator("#np-set").press("Enter")
            pg.locator("#uip-upd").press("Enter")
            pg.wait_for_selector("#updbox [data-a=close]:focus", timeout=3000)
            copy = pg.locator("#updbox [data-a=copy]")
            copy.focus()
            copy.dispatch_event("keydown", {"key": "Escape", "isComposing": True})
            assert pg.query_selector("#updbox [data-a=copy]:focus")
            pg.keyboard.press("Escape")
            assert pg.query_selector("#updbox") is None and pg.query_selector("#np-set:focus")
        step("Escape dismisses an offline check and returns to Settings after composition", offline_escape)
        def manual_downloads():
            manual({"status": "available", "files": 1, "bytes": 1000}, {"status": "ready"}); pg.wait_for_selector("#updbox [data-a=restart]")
            assert "update_apply" in pg.evaluate("__calls") and pg.query_selector("#updbox [data-a=go]") is None
            pg.click("#updbox [data-a=close]")
        step("a check by hand that finds an update downloads it at once and offers the restart", manual_downloads)
        def bg_switch_gone():
            assert pg.evaluate("localStorage.getItem('mzlab.bg.off')") is None, "the old switch value is dropped"
            h = pg.evaluate("DESKUPD.row()")
            assert 'id="uip-upd"' in h and 'class="imp-ib"' in h and "uip-bg" not in h and "uip-back" not in h, h
        step("the settings row is one line with the arrow only; the old background switch value is dropped", bg_switch_gone)
        READY = "The update is ready: it installs when you close mzLab, or now."
        def buttons(sel): return pg.eval_on_selector_all(sel + " .upd-buttons button", "b => b.map(x => x.innerText)")
        def restarts(): return pg.evaluate("__calls.filter(c => c === 'update_restart').length")
        def polls(n): pg.wait_for_function("n => __calls.filter(c => c === 'selfupdate_busy').length >= n", arg=n, timeout=20000)      # the app looks at its jobs once a second
        def pages_quiet():
            run({"status": "available", "files": 3, "bytes": 2500000, "stages": True}, True); pg.wait_for_function("__calls.includes('update_apply')")
            pg.evaluate("new Promise(r => setTimeout(r, 300))"); assert box() == "" and "update_restart" not in pg.evaluate("__calls"), box()
            # an app that would change the pages in use, a version that failed here, Light mode: nothing by itself
            run({"status": "available", "files": 3, "bytes": 2500000}, True); assert "update_apply" not in pg.evaluate("__calls") and box() == ""
            pg.evaluate("localStorage.setItem('mzlab.upd.bad', 'bad1')")
            run({"status": "available", "version": "bad1", "stages": True}, True); assert "update_apply" not in pg.evaluate("__calls")
            pg.evaluate("localStorage.removeItem('mzlab.upd.bad')"); lite(True)
            run({"status": "available", "stages": True}, True); assert "update_apply" not in pg.evaluate("__calls"); lite(False)
        step("new pages download in silence for the next start: no box, no restart", pages_quiet)
        def apply():
            manual({"status": "available", "files": 3, "bytes": 2500000, "stages": True}, {"status": "ready"}); pg.wait_for_selector("#updbox [data-a=restart]")
            assert READY in box() and buttons("#updbox") == ["Install and relaunch", "Keep working"], box()
            assert "Components" not in pg.inner_text("#desk-updates") and "Application" not in pg.inner_text("#desk-updates")
            pg.evaluate("window.__reply.selfupdate_busy = {total: 0}"); pg.click("#updbox [data-a=restart]"); pg.wait_for_function("__calls.includes('update_restart')")
            assert restarts() == 1
            assert "update-progress" not in pg.evaluate("Object.keys(__handlers)"), "the progress listener must be removed"
        step("asked by hand, the pages alone use the same words and buttons and the click restarts", apply)
        def ready(busy):
            # downloaded, with the jobs the app would report
            manual({"status": "available", "files": 1, "bytes": 1000}, {"status": "ready"}); pg.wait_for_selector("#updbox [data-a=restart]")
            pg.evaluate("b => { window.__calls = []; window.__reply.selfupdate_busy = b; }", busy)
        def never_alone():
            ready({"total": 0}); pg.evaluate("new Promise(r => setTimeout(r, 5000))"); assert restarts() == 0 and READY in box(), "no restart without a click"
            pg.click("#updbox [data-a=close]"); assert box() == ""
            ready({}); pg.click("#updbox [data-a=restart]"); pg.wait_for_function("__calls.includes('update_restart')")      # an app that cannot tell its jobs
        step("the app never restarts for its pages without a click", never_alone)
        def waits():
            ready({"total": 1}); pg.click("#updbox [data-a=restart]"); pg.wait_for_function("document.getElementById('updbox').innerText.includes('work in progress')", timeout=10000)
            assert buttons("#updbox") == ["Keep working"], "no button that cuts a running job"
            polls(4); assert restarts() == 0, "restarted during a job"
            pg.evaluate("window.__end = LAVORI.hold('flow'); window.__reply.selfupdate_busy = { total: 0 }"); polls(7); assert restarts() == 0, "a job of the page counts too"
            pg.evaluate("__end()"); pg.wait_for_function("__calls.includes('update_restart')", timeout=10000)
            assert pg.evaluate("localStorage.getItem('mzlab.upd.reopen')") is None, "nothing was open: nothing to bring back"
            ready({"total": 1}); pg.click("#updbox [data-a=restart]"); pg.wait_for_function("document.getElementById('updbox').innerText.includes('work in progress')")
            pg.click("#updbox [data-a=close]"); pg.evaluate("window.__reply.selfupdate_busy = { total: 0 }; new Promise(r => setTimeout(r, 2500))"); assert restarts() == 0, "«Keep working» takes the restart back"
        step("after the click a running job is waited for, then the app restarts", waits)
        def unsaved():
            pg.evaluate("import(new URL('static/dirty-registry.js', location.href).href).then(m => { window.__dirty = true; m.register({ id: 'try', label: 'Try', refresh: async () => window.__dirty, save: async () => true, confirm: async () => false }); })")
            ready({"total": 0}); pg.click("#updbox [data-a=restart]"); pg.evaluate("new Promise(r => setTimeout(r, 1500))"); assert restarts() == 0, "the user chose to stay"
            pg.evaluate("window.__dirty = false"); pg.click("#updbox [data-a=restart]"); pg.wait_for_function("__calls.includes('update_restart')", timeout=15000)
        step("a click with unsaved work asks about it first", unsaved)
        def apply_error():
            manual({"status": "available", "files": 1, "bytes": 1000}, {"status": "error", "error_key": "update.error.hash"})
            pg.wait_for_selector("#updbox [data-a=close]")      # the error text comes from a lazy module: wait for it, not a fixed time
            assert "update_apply" in pg.evaluate("__calls")
            assert pg.query_selector("#updbox [data-a=restart]") is None and pg.query_selector("#updbox [data-a=close]")
            pg.click("#updbox [data-a=close]")
            manual({"status": "available", "files": 1, "bytes": 1000}, "throw")
            pg.wait_for_selector("#updbox [data-a=close]")      # the download ends before the next check, which a running one would swallow
            assert pg.query_selector("#updbox [data-a=close]") and not pg.query_selector("#updbox [data-a=restart]")
        step("errors on download show only Close", apply_error)
        def newapp():
            run({"status": "newapp", "min": "9.9"}, False)
            assert "9.9" in box() and pg.query_selector("#updbox a") is None, box()
            pg.click("#updbox [data-a=close]")
            run({"status": "newapp", "min": "9.9"}, True); assert box() == "", box()
        step("a newer app is needed: said after a check by hand, with no link; the silent check leaves it to the notice of the new version", newapp)
        def error_detail_copy():
            manual({"status": "available", "files": 1, "bytes": 1000, "version": "abc123"}, {"status": "error", "error_key": "update.error.hash", "detail": "static/a.js: got 2/aaaa1111, want 3/bbbb2222, tries 2"})
            pg.wait_for_selector("#updbox [data-a=copy]")
            assert "static/a.js: got 2/aaaa1111" in box(), box()
            pg.evaluate("window.__clip = ''; navigator.clipboard.writeText = async t => { window.__clip = t; }; navigator.clipboard.write = async () => { throw new DOMException('no', 'NotAllowedError'); }; 0")
            pg.click("#updbox [data-a=copy]"); pg.wait_for_function("__clip !== ''")
            c = pg.evaluate("__clip")
            assert "update.error.hash" in c and "static/a.js: got 2/aaaa1111" in c and "abc123" in c and pg.evaluate("MZLAB_COMMIT") in c, c
        step("a failed update shows the failed file and «Copy details» copies key, detail, commit and manifest version", error_detail_copy)
        def upd(): return pg.evaluate("__calls.filter(c => c.startsWith('update'))")       # the page makes other desktop calls on load (the data folder)
        # `auto` also asks for a release (6 s): on this page it would come in the middle of a later step
        AUTO = "(() => { const st = window.setTimeout; window.setTimeout = (f, d, ...a) => d > 5000 ? 0 : st(f, d, ...a); try { DESKUPD.auto(); } finally { window.setTimeout = st; } })()"
        def every_start():
            # a real start first: a new page, with nobody calling the check
            pg2 = ctx.new_page(); pg2.add_init_script(FAKE); pg2.add_init_script("window.MZLAB_NO_AUTO_UPD = false")
            pg2.goto(f"http://127.0.0.1:{r.port}/"); pg2.wait_for_function("window.__calls.some(c => c === 'update_check')", timeout=30000); pg2.close()
            # every start asks (in the background); up to date or offline shows nothing, an update shows the proposal
            pg.evaluate("document.getElementById('updbox')?.remove(); window.MZLAB_NO_AUTO_UPD = false; window.__calls=[]; window.__reply={update_check:{status:'uptodate'}}")
            pg.evaluate(AUTO); pg.wait_for_function("__calls.some(c => c === 'update_check')", timeout=15000)
            assert upd() == ["update_check"], upd(); pg.evaluate("new Promise(r => setTimeout(r, 200))"); assert box() == "", "up to date: nothing shown"
            pg.evaluate("document.getElementById('updbox')?.remove(); window.__calls=[]; window.__reply={update_check:{status:'error',error_key:'update.error.offline'}}")
            pg.evaluate(AUTO); pg.wait_for_function("__calls.some(c => c === 'update_check')", timeout=15000)
            pg.evaluate("new Promise(r => setTimeout(r, 200))"); assert box() == "", "offline: nothing shown"
            pg.evaluate("window.__calls=[]; window.__reply={update_check:{status:'available',files:2,bytes:2000,version:'abc123',stages:true},update_apply:{status:'ready'}}")
            pg.evaluate(AUTO); pg.wait_for_function("__calls.some(c => c === 'update_apply')", timeout=15000)
            pg.evaluate("new Promise(r => setTimeout(r, 200))"); assert box() == "", "downloaded: nothing shown"
            pg.evaluate("window.MZLAB_NO_AUTO_UPD = true")
        step("the start check runs at every start and never shows a box", every_start)
        def rel(reply, force=True):
            pg.evaluate("document.getElementById('relbox')?.remove()")
            pg.evaluate("r=>{window.__calls=[];window.__reply={release_check:r}}", reply)
            pg.evaluate(f"DESKUPD.release({str(force).lower()})")
        def rel_calls(): return pg.evaluate("__calls.filter(c => c === 'release_check')")
        def release_notice():
            pg.evaluate("localStorage.removeItem('mzlab.rel.seen')")
            rel({"status": "none"}); pg.wait_for_function("__calls.includes('release_check')"); assert pg.query_selector("#relbox") is None
            rel("throw"); pg.wait_for_function("__calls.includes('release_check')"); assert pg.query_selector("#relbox") is None
            rel({"status": "newer", "version": "9.9.9"}); pg.wait_for_selector("#relbox")
            t = pg.inner_text("#relbox"); assert "9.9.9" in t, t
            a = pg.query_selector("#relbox a"); assert a.get_attribute("href") == "https://github.com/mzCommons/mzlab/releases/latest" and a.get_attribute("rel") == "noopener noreferrer"
        step("a newer release shows a notice with the link; none or an error shows nothing", release_notice)
        def release_seen():
            pg.click("#relbox button"); assert pg.query_selector("#relbox") is None
            assert pg.evaluate("localStorage.getItem('mzlab.rel.seen')") == "9.9.9"
            rel({"status": "newer", "version": "9.9.9"}); pg.wait_for_function("__calls.includes('release_check')"); pg.evaluate("0")
            assert pg.query_selector("#relbox") is None, "closed for that version: not shown again"
            rel({"status": "newer", "version": "9.9.10"}); pg.wait_for_selector("#relbox")
        step("a notice closed for a version does not come back for that version, only for a newer one", release_seen)
        def release_daily():
            pg.evaluate("localStorage.setItem('mzlab.rel.last',String(Date.now()))")
            rel({"status": "newer", "version": "99.0.0"}, False); pg.evaluate("new Promise(r => setTimeout(r, 0))")
            assert rel_calls() == [], "asked twice in a day"
            pg.evaluate("localStorage.setItem('mzlab.rel.last','1')")
            rel({"status": "newer", "version": "99.0.0"}, False); pg.wait_for_selector("#relbox")
            assert rel_calls() == ["release_check"]
        step("the release check runs at most once a day", release_daily)
        def su(check, install=None, force=True, extra=None):
            pg.evaluate("['relbox','rolledbox','updchip'].forEach(i => document.getElementById(i)?.remove())")
            pg.evaluate("([a,b,x])=>{window.__calls=[];window.__reply=Object.assign({selfupdate_check:a,selfupdate_install:b,release_check:{status:'newer',version:'7.0.0'}},x||{})}", [check, install, extra])
            pg.evaluate(f"DESKUPD.release({str(force).lower()})")
        def self_install():
            pg.evaluate("localStorage.removeItem('mzlab.rel.seen')")
            su({"status": "newer", "version": "8.0.0"}, {"status": "restarting"}); pg.wait_for_selector("#relbox")
            assert "release_check" not in pg.evaluate("__calls"), "the app can install it: no second question"
            bs = pg.query_selector_all("#relbox button"); assert len(bs) == 2 and bs[0].inner_text() == "Install and relaunch", [b.inner_text() for b in bs]
            assert pg.eval_on_selector_all("#relbox a", "a => a.map(x => x.innerText)") == ["What's new in 8.0.0"], "the app installs it: the only link is the page of the changes"
            bs[0].click(); pg.wait_for_function("document.getElementById('relbox').innerText.includes('opens again by itself')")
            assert "selfupdate_install" in pg.evaluate("__calls")
        step("where the app can update itself the notice installs the new version and says it restarts", self_install)
        def self_busy():
            pg.evaluate("localStorage.removeItem('mzlab.rel.seen')"); lite(True)
            busy = {"selfupdate_busy": {"total": 2, "what": "2 conversions"}, "selfupdate_install_when_idle": {"status": "restarting"}, "selfupdate_install_now": {"status": "restarting"}}
            def open_box(keyboard=False):
                su({"status": "newer", "version": "8.0.0"}, {"status": "restarting"}, extra=busy); pg.wait_for_selector("#relbox")
                if keyboard:
                    pg.locator("#relbox button").first.press("Enter")
                else:
                    pg.click("#relbox button")
                pg.wait_for_function("document.getElementById('relbox').innerText.includes('2 conversions')")
            open_box()
            labels = pg.eval_on_selector_all("#relbox button", "b => b.map(x => x.innerText)")
            assert labels[:3] == ["Wait and install when done", "Install now (stops 2 jobs)", "Later"], labels
            assert "selfupdate_install" not in pg.evaluate("__calls"), "nothing installs before a choice"
            pg.click("text=Wait and install when done"); pg.wait_for_function("__calls.includes('selfupdate_install_when_idle')")
            open_box(); pg.click("text=Install now"); pg.wait_for_function("__calls.includes('selfupdate_install_now')")
            open_box(); pg.click("#relbox >> text=Later"); pg.wait_for_function("__calls.includes('selfupdate_wait_cancel')")
            assert not any(c.startswith("selfupdate_install") for c in pg.evaluate("__calls")), "Later installs nothing"
            open_box(keyboard=True)
            assert pg.inner_text("#relbox button:focus", timeout=3000) == "Wait and install when done"
            pg.keyboard.press("Enter")
            assert pg.inner_text("#relbox button:focus", timeout=3000) == "Later"
            pg.wait_for_function("__calls.includes('selfupdate_install_when_idle')")
            open_box(keyboard=True)
            pg.locator("#relbox").get_by_text("Later", exact=True).press("Enter")
            assert pg.inner_text("#relbox button:focus", timeout=3000) == "Install and relaunch"
            assert not any(c.startswith("selfupdate_install") for c in pg.evaluate("__calls"))
            lite(False)
        step("with jobs running the install offers wait, install now or later and installs only as chosen", self_busy)
        def self_background():
            pg.evaluate("localStorage.removeItem('mzlab.rel.seen')")
            su({"status": "newer", "version": "8.0.0"}, {"status": "restarting"}, extra={"selfupdate_prefetch": {"status": "ready", "version": "8.0.0"}})
            pg.wait_for_selector("#relbox"); pg.wait_for_function("__calls.includes('selfupdate_prefetch')")
            pg.wait_for_function("document.getElementById('relbox').innerText.includes('update is ready')")
            assert pg.query_selector("#relbox progress") is None, "the bar goes once ready"
            b = pg.query_selector_all("#relbox button")[0]; assert b.inner_text() == "Install and relaunch" and not b.is_disabled()
            n = pg.evaluate("__calls.filter(c => c === 'selfupdate_prefetch').length"); assert n == 1
            b.click(); pg.wait_for_function("__calls.includes('selfupdate_install')")
        step("with the background download the box goes progress, ready, install, and asks for the download once", self_background)
        def self_background_lite():
            pg.evaluate("localStorage.removeItem('mzlab.rel.seen')"); lite(True)
            su({"status": "newer", "version": "8.0.0"}, {"status": "restarting"}); pg.wait_for_selector("#relbox")
            pg.evaluate("new Promise(r => setTimeout(r, 100))")
            assert "selfupdate_prefetch" not in pg.evaluate("__calls") and "update is ready" not in pg.inner_text("#relbox")
            lite(False)
        step("while Light mode is on nothing is downloaded before the click", self_background_lite)
        def chip_stays():
            pg.evaluate("localStorage.removeItem('mzlab.rel.seen'); localStorage.removeItem('mzlab.rel.box.seen')"); lite(True)
            su({"status": "newer", "version": "8.1.0"}); pg.wait_for_selector("#relbox")
            wait_for_js(pg, "!document.querySelector('#updchip')", timeout=10000)   # the chip of the step before goes away a moment after the new box shows
            pg.click("#relbox button:last-child"); wait_for_js(pg, "!document.querySelector('#relbox')", timeout=10000)
            c = pg.wait_for_selector("#updchip"); assert c.get_attribute("aria-label") and "New version available" in c.inner_text()
            assert pg.evaluate("localStorage.getItem('mzlab.rel.pending')") == "8.1.0"
            pg.focus("#updchip")  # the chip can be drawn again after the wait above
            pg.keyboard.press("Enter")
            pg.wait_for_selector("#relbox")
            assert pg.query_selector("#updchip") is None
            pg.click("#relbox button:last-child"); pg.wait_for_selector("#updchip")
            su({"status": "newer", "version": "8.1.0"}, force=False); pg.wait_for_selector("#updchip"); assert pg.query_selector("#relbox") is None, "Light mode: only the chip, the click downloads"
            su({"status": "none"}); pg.evaluate("new Promise(r => setTimeout(r, 100))")
            assert pg.query_selector("#updchip") is None and pg.evaluate("localStorage.getItem('mzlab.rel.pending')") is None
            lite(False)
        step("closing the update box leaves a chip that reopens it and goes once the version is installed", chip_stays)
        def quiet_program():
            def found(at_close, prefetch=None):
                su({"status": "newer", "version": "8.2.0"}, force=False, extra={"selfupdate_prefetch": prefetch or {"status": "ready", "version": "8.2.0", "at_close": at_close}}); pg.wait_for_function("__calls.includes('selfupdate_prefetch')")
                pg.evaluate("new Promise(r => setTimeout(r, 300))")
            pg.evaluate("['seen','at'].forEach(k => localStorage.removeItem('mzlab.rel.box.' + k))")
            pg.focus("#np-set")
            found(True); assert pg.query_selector("#updchip") and pg.query_selector("#relbox") is None, "closing installs it: only the chip"
            assert pg.query_selector("#np-set:focus"), "a background check must not move focus"
            pg.click("#updchip"); pg.wait_for_function("document.getElementById('relbox')?.innerText.includes('update is ready')")
            assert buttons("#relbox") == ["Install and relaunch", "Keep working"] and "8.2.0" in pg.inner_text("#relbox a")
            found(True, {"status": "error", "detail": "x"}); assert not pg.query_selector("#updchip, #relbox"), "a failed download is silent: the next start asks again"
            found(False); assert pg.query_selector("#relbox"), "a click is needed: the box, once"
            found(False); assert pg.query_selector("#updchip") and pg.query_selector("#relbox") is None, "then the chip for a week"
            pg.evaluate("localStorage.setItem('mzlab.rel.box.at', String(Date.now() - 8 * 864e5)); localStorage.setItem('mzlab.rel.box.seen', '8.1.9')")
            found(False); assert pg.query_selector("#relbox")
        step("the program downloads in silence: a chip where closing installs it, a box once a week where a click is needed", quiet_program)
        def self_error():
            su({"status": "newer", "version": "8.0.0"}, {"status": "error", "detail": "signature mismatch"}); pg.wait_for_selector("#relbox")
            pg.click("#relbox button"); pg.wait_for_function("document.getElementById('relbox').innerText.includes('signature mismatch')")
            t = pg.inner_text("#relbox"); assert "nothing was changed" in t, t
            assert pg.query_selector("#relbox a").get_attribute("href") == "https://github.com/mzCommons/mzlab/releases/latest"
            assert pg.query_selector_all("#relbox button")[0].inner_text() != "Install and relaunch", "no second try from the same notice"
        step("a failed install says nothing changed, shows the cause and only then gives the download link", self_error)
        def self_full():
            su({"status": "newer", "version": "8.0.0"}, {"status": "error", "detail": "copy of this version: (os error 28)", "full": True}); pg.wait_for_selector("#relbox")
            pg.locator("#relbox button").first.press("Enter"); pg.wait_for_function("document.getElementById('relbox').innerText.includes('free some space')")
            b = pg.query_selector_all("#relbox button")[0]; assert b.inner_text() == "Install and relaunch" and b.is_enabled(), "the same button tries again"
            assert pg.evaluate("b => document.activeElement === b", b), "the keyboard stays on it"
            assert "os error" not in pg.inner_text("#relbox")
            assert pg.eval_on_selector_all("#relbox a", "a => a.map(x => x.innerText)") == ["What's new in 8.0.0"], "no download link: that needs room too"
        step("a full disk says to free space and keeps the button", self_full)
        def self_none_off():
            su({"status": "none"}); pg.wait_for_function("__calls.includes('selfupdate_check')"); pg.evaluate("new Promise(r => setTimeout(r, 50))")
            assert pg.query_selector("#relbox") is None and "release_check" not in pg.evaluate("__calls")
            su({"status": "off"}); pg.wait_for_selector("#relbox")
            assert "7.0.0" in pg.inner_text("#relbox") and len(pg.query_selector_all("#relbox button")) == 1, "off: the old notice with the link only"
            assert pg.query_selector("#relbox a")
            su({"status": "off", "why": "readonly"}); pg.wait_for_function("document.getElementById('relbox')?.innerText.includes('cannot be written')")
            su({"status": "off", "why": "package"}); pg.wait_for_function("document.getElementById('relbox')?.innerText.includes('no package')")
        step("no newer version: nothing; a build that cannot update itself keeps the notice with the link and says why", self_none_off)
        def self_hint():
            for hint, words in (("password", "ask for your password"), ("move", "Applications folder")):
                su({"status": "newer", "version": "8.0.0", "hint": hint}, extra={"selfupdate_prefetch": {"status": "ready", "version": "8.0.0"}})
                pg.wait_for_function("document.getElementById('relbox')?.innerText.includes('update is ready')")
                assert words in pg.inner_text("#relbox"), pg.inner_text("#relbox")
            su({"status": "newer", "version": "8.0.0"}, extra={"selfupdate_prefetch": {"status": "ready", "version": "8.0.0", "at_close": True}})
            pg.wait_for_function("document.getElementById('relbox')?.innerText.includes('The update is ready: it installs when you close mzLab, or now.')")
        step("the notice says before the click if the system asks for a password or the app moves, and if closing is enough", self_hint)
        def alone():
            # time runs 20 times faster on this page: the seconds of the count are its one-second timer and Date.now
            fast = "(() => { const R = Date.now.bind(Date), t0 = R(), si = window.setInterval; Date.now = () => t0 + (R() - t0) * 20; window.setInterval = (f, d, ...a) => si(f, d === 1000 ? 50 : d, ...a); })();"
            pg3 = ctx.new_page(); pg3.on("pageerror", lambda e: r.errs.append(("pageerror", str(e)))); pg3.add_init_script(fast + FAKE)
            pg3.add_init_script("window.SITO_PUBBLICO = Object.freeze({scaricaApp: false, docs: false})")      # as in the installed app (sito.js): lib.py turns the switches of the site on
            pg3.goto(f"http://127.0.0.1:{r.port}/"); pg3.wait_for_function("window.__calls.includes('selfupdate_check')", timeout=30000)
            calls = lambda: pg3.evaluate("__calls.filter(c => c === 'selfupdate_install_alone').length")
            here = lambda: pg3.evaluate("document.getElementById('relbox')?.innerText || ''")
            counting = "document.getElementById('relbox')?.innerText.includes('restarts by itself')"
            def offer(alone_=True, reply=None):
                pg3.evaluate("['relbox', 'updchip'].forEach(i => document.getElementById(i)?.remove())")
                pg3.evaluate("r => { window.__calls = []; window.__reply = r; }", {"selfupdate_check": {"status": "newer", "version": "8.0.0"},
                    "selfupdate_prefetch": {"status": "ready", "version": "8.0.0", "alone": alone_}, "selfupdate_install_alone": reply or {"status": "restarting"}})
                pg3.evaluate("DESKUPD.release(true)"); pg3.wait_for_function("document.getElementById('relbox')?.innerText.includes('update is ready')")
            still = lambda ms: pg3.evaluate("ms => new Promise(r => setTimeout(r, ms))", ms)      # ms / 50 = seconds for the notice
            pg3.mouse.move(5, 5)
            offer(False); still(1500); assert calls() == 0 and "is ready" in here(), "the native side did not allow it"
            # work in progress: a file, the drawing page, a text on the screen, a dialog
            busy = {"a file": ("E.files.push({gone: false})", "E.files[0].gone = true"), "a session": ("window.__f = E.files.splice(0); S.sess = []", "S.sess = null; E.files.push(...window.__f)"), "the drawing page": ("S.view = 'draw'", "S.view = 'data'"),
                    "a drawing opened before": ("document.getElementById('kframe').setAttribute('src', 'about:blank')", "document.getElementById('kframe').removeAttribute('src')"),
                    "a text": ("(() => { const t = document.createElement('textarea'); t.id = 'fake-t'; document.body.append(t); t.value = 'x'; })()", "document.getElementById('fake-t').remove()"),
                    "an update of the pages": ("document.body.insertAdjacentHTML('beforeend', '<div id=updbox>50%</div>')", "document.getElementById('updbox').remove()"),
                    "a dialog": ("(() => { const d = document.createElement('dialog'); d.id = 'fake-d'; document.body.append(d); d.show(); })()", "document.getElementById('fake-d').remove()")}
            offer()
            for name, (on, off) in busy.items():
                pg3.evaluate(on + "; 0"); still(1200); assert calls() == 0 and "is ready" in here(), f"{name}: {here()}"; pg3.evaluate(off + "; 0")
            assert pg3.evaluate("E.files.length") == 1      # a file the user closed (it stays in the list as gone) holds nothing
            # nobody at work: the count, then a key stops it and the next count waits longer
            pg3.wait_for_function(counting, timeout=5000); pg3.keyboard.press("Shift"); pg3.wait_for_selector("#updchip"); assert here() == "" and calls() == 0
            still(1200); assert here() == "", "the second count waits a minute"
            pg3.wait_for_function(counting, timeout=8000)
            labels = pg3.eval_on_selector_all("#relbox button", "b => b.map(x => x.innerText)"); assert labels == ["Install and relaunch", "Keep working"], labels
            pg3.click("#relbox >> text=Keep working"); pg3.wait_for_selector("#updchip"); still(4000); assert here() == "" and calls() == 0, "Keep working holds until the next start"
            # jobs running when the count ends: it waits; then nothing holds it
            offer(reply={"status": "held", "why": "jobs"}); pg3.mouse.move(5, 5); pg3.wait_for_function("__calls.includes('selfupdate_install_alone')", timeout=8000)
            pg3.wait_for_selector("#updchip"); pg3.evaluate("window.__calls = []; window.__reply.selfupdate_install_alone = {status: 'restarting'}")
            pg3.wait_for_function("__calls.includes('selfupdate_install_alone')", timeout=8000); assert "opens again by itself" in here(), here()
            still(1500); assert calls() == 1, "asked once"; pg3.close()
        step("the installed app, where the switches of the public site are off, asks for a new version; with one ready and no file open the app relaunches by itself after a count that work, a key or «Keep working» stops", alone)
        def self_rolled():
            pg.evaluate("localStorage.setItem('mzlab.rel.last','1')")
            su({"status": "skipped", "version": "8.0.0", "rolled": {"version": "8.0.0", "back_to": "1.0.0"}}, None, False)
            pg.wait_for_selector("#rolledbox"); t = pg.inner_text("#rolledbox")
            assert "8.0.0 did not start" in t and "1.0.0 was put back" in t, t
            assert pg.query_selector("#relbox") is None and pg.query_selector("#rolledbox a") is None
        step("after a return to the previous version the page says so once; the skipped version is not offered", self_rolled)
        def prev_restore():
            pg.evaluate("document.getElementById('updbox')?.remove()")
            pg.evaluate("window.__calls=[];window.__reply={prev_state:{prev:'aaa111',rolled:null},prev_restore:{status:'ready',from:'bbb222',to:'aaa111'}}")
            pg.evaluate("DESKUPD.state()"); pg.wait_for_function("__calls.includes('prev_state')"); pg.evaluate("new Promise(r => setTimeout(r, 50))")
            assert pg.query_selector("#updbox") is None, "no return happened: no notice"
            assert 'uip-back' not in pg.evaluate("DESKUPD.row()"), "not in the settings"
            pg.evaluate("window.__reply.update_check={status:'uptodate'}; DESKUPD.check(false)")
            pg.click("#updbox [data-a=back]"); pg.wait_for_selector("#updbox [data-a=restart]")
            assert "prev_restore" in pg.evaluate("__calls")
            pg.click("#updbox [data-a=restart]"); pg.wait_for_function("__calls.includes('update_restart')")
            assert pg.evaluate("localStorage.getItem('mzlab.upd.bad')") == "bbb222"
            run({"status": "uptodate"}, False); assert pg.query_selector("#updbox [data-a=back]") is None, "once used, the button goes"
        step("«Previous version» is in the box of a check by hand; it asks the app to go back and offers the restart", prev_restore)
        def rolled_notice():
            pg.evaluate("document.getElementById('updbox')?.remove(); localStorage.removeItem('mzlab.upd.bad')")
            pg.evaluate("window.__calls=[];window.__reply={prev_state:{prev:null,rolled:{from:'bbb222',to:'aaa111',reason:'failed'}}}")
            pg.evaluate("DESKUPD.state()"); pg.wait_for_selector("#updbox [data-a=close]")
            assert pg.evaluate("localStorage.getItem('mzlab.upd.bad')") == "bbb222"
            pg.click("#updbox [data-a=close]")
            run({"status": "available", "files": 2, "bytes": 1000, "version": "bbb222", "stages": True}, True); assert box() == "" and "update_apply" not in pg.evaluate("__calls"), "the failed version is not offered by the silent check"
            manual({"status": "available", "files": 2, "bytes": 1000, "version": "bbb222"}, {"status": "ready"}); pg.wait_for_selector("#updbox [data-a=restart]")
            assert "update_apply" in pg.evaluate("__calls"), "asked by hand it is downloaded"
            run({"status": "available", "files": 2, "bytes": 1000, "version": "ccc333", "stages": True}, True); pg.wait_for_function("__calls.includes('update_apply')")      # a newer version downloads again
            pg.evaluate("localStorage.removeItem('mzlab.upd.bad')")
        step("an automatic return after a failed update is told once, and that version is not offered again by the silent check", rolled_notice)
        def no_test_builds():
            pg.evaluate("['build.on', 'build.last', 'build.seen'].forEach(k => localStorage.setItem('mzlab.' + k, '1'))")
            pg.reload(); pg.wait_for_function("__calls.includes('selfupdate_check')")
            assert pg.evaluate("Object.keys(localStorage).filter(k => k.startsWith('mzlab.build.'))") == [], "the old switch is forgotten"
            assert pg.evaluate("__args.selfupdate_check.builds") is False, "a program that had it on is told to go back to the releases"
            pg.click("#np-set"); pg.wait_for_selector("#uipset #uip-upd"); assert "Test builds" not in pg.inner_text("#uipset"); pg.keyboard.press("Escape")
        step("no «Test builds» in the settings: a copy that had it on goes back to the releases by itself", no_test_builds)
        def combined():
            pg.reload()
            pg.wait_for_function("__calls.includes('selfupdate_check')")
            lite(False)
            pg.set_viewport_size({"width": 360, "height": 620})
            pg.emulate_media(reduced_motion="reduce")
            pg.evaluate("""() => {
              const invoke = __TAURI__.core.invoke;
              window.pending = {};
              __TAURI__.core.invoke = (cmd, args) => ["update_check","selfupdate_check","selfupdate_prefetch","update_apply"].includes(cmd)
                ? new Promise(resolve => { pending[cmd] = result => { delete pending[cmd]; resolve(JSON.stringify(result)); }; })
                : invoke(cmd, args);
              window.manualCheck = () => {
                const d = document.createElement('div'); d.innerHTML = DESKUPD.row(); document.body.append(d);
                DESKUPD.bind(d); d.querySelector('#uip-upd').click();
              };
              manualCheck();
            }""")
            def finish(cmd, reply):
                pg.wait_for_function("cmd => !!pending[cmd]", arg=cmd)
                pg.evaluate("([cmd, r]) => pending[cmd](r)", [cmd, reply])
            def one(): return pg.locator("#desk-updates > .upd-section").count() == 1
            assert "Checking" in box() and one()
            finish("update_check", {"status": "available", "stages": True})
            pg.evaluate("new Promise(r => setTimeout(r, 200))"); assert "Checking" in box() and one(), "one answer, when both are known"
            finish("selfupdate_check", {"status": "newer", "version": "9.0.0"})
            pg.wait_for_function("!!pending.selfupdate_prefetch && !!pending.update_apply")
            assert one() and box() == ""
            def tick(total, sent):
                pg.evaluate("([total,bytes])=>__handlers['selfupdate-progress']({payload:{total,bytes}})", [total, sent])
            meter = pg.locator("#relbox progress")
            tick(None, 50)
            assert meter.get_attribute("value") is None and "%" not in pg.inner_text("#relbox")
            tick(100, 50)
            assert meter.get_attribute("value") == "50" and pg.inner_text("#relbox").count("50%") == 1
            assert not pg.locator("#relbox [role=status] progress, #relbox [role=status] .upd-percent").count()
            pg.focus("#relbox summary")
            pg.keyboard.press("Enter")
            tick(100, 100)
            assert meter.get_attribute("value") is None and pg.locator("#relbox details[open]").count()
            assert pg.locator("#relbox button").first.is_disabled()
            assert pg.evaluate("document.activeElement.matches('#relbox summary') && document.querySelector('#desk-updates').scrollWidth <= 336")
            finish("selfupdate_prefetch", {"status": "ready", "version": "9.0.0", "at_close": True})
            pg.wait_for_selector("#relbox >> text=Keep working")
            assert "when you close mzLab" in pg.inner_text("#relbox")
            assert one() and buttons("#relbox") == ["Install and relaunch", "Keep working"]
            assert pg.query_selector("#relbox:focus"), "focus follows the removed Details control"
            pg.locator("#relbox button:last-child").press("Enter")
            assert pg.query_selector("#updchip:focus")
            pg.keyboard.press("Enter")
            pg.wait_for_selector("#relbox >> text=Keep working")
            assert pg.query_selector("#relbox:focus") and not pg.query_selector("#updchip")
            # the click waits for the pages still on their way: one restart brings both
            pg.evaluate("window.__calls = []; __reply.selfupdate_install = {status: 'restarting'}"); pg.click("#relbox >> text=Install and relaunch")
            pg.wait_for_function("__calls.includes('selfupdate_busy')"); pg.evaluate("new Promise(r => setTimeout(r, 500))")
            assert "selfupdate_install" not in pg.evaluate("__calls")
            finish("update_apply", {"status": "ready"}); pg.wait_for_function("__calls.includes('selfupdate_install')")
            assert "update_restart" not in pg.evaluate("__calls") and one()
            # a failed download, then a good one
            pg.evaluate("manualCheck()")
            finish("selfupdate_check", {"status": "newer", "version": "9.0.1"}); finish("update_check", {"status": "available", "stages": True})
            finish("selfupdate_prefetch", {"status": "error", "detail": "mock verification failure"}); finish("update_apply", {"status": "ready"})
            pg.wait_for_selector("#relbox >> text=mock verification failure"); assert one()
            pg.click("#relbox >> text=Try again")
            finish("selfupdate_prefetch", {"status": "ready", "version": "9.0.1"})
            pg.wait_for_selector("#relbox >> text=The update is ready to install"); assert not pg.query_selector("#relbox progress")
            # the program cannot be asked: said only if the pages have nothing either
            pg.evaluate("manualCheck()"); finish("selfupdate_check", {"status": "error"}); finish("update_check", {"status": "uptodate"})
            pg.wait_for_selector("#updbox >> text=Update check failed"); assert one() and buttons("#updbox") == ["Try again", "Close"]
            pg.click("#updbox >> text=Try again"); finish("selfupdate_check", {"status": "error"}); finish("update_check", {"status": "available"})
            pg.wait_for_function("!!pending.update_apply"); pg.evaluate("__handlers['update-progress']({payload:{bytes:10,total_bytes:0}})")
            assert pg.locator("#updbox progress").get_attribute("value") is None
            finish("update_apply", {"status": "ready"}); pg.wait_for_selector("#updbox button[data-a=restart]"); assert one() and READY in box()
            assert not pg.evaluate("__calls.includes('update_restart')")
        step("pages and program checked together: one box, unknown totals, a failure, one restart for both", combined)
finally:
    r.close()
for s in steps: print(s)
print("ERRORS", [e for e in r.errs if e[0] != "console.warning"][:5])
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
