"""Desktop files opened from outside and the notice «make mzLab the default app?» (mzlab/web/predefinito.js) with a simulated Tauri:
the queue goes into the Data view, the dialog (Yes / Not now / Don't ask again, Esc, focus, labels), what Yes shows for each answer of the system (done, partial, Windows settings, steps),
the question at a start of the app, the event of a second launch, the settings row."""
# covers: mzlab/web/predefinito.js
import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_predefinito.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
FAKE = """window.MZLAB_DESKTOP = true; window.__calls = []; window.__open = {files: [], ask: false}; window.__handlers = {}; window.__ups = []; window.__apply = {outcome: 'steps'}; window.__start = false; window.__starts = 0; window.__standing = 'other';
window.MZLAB_TOFILE = f => ({ fake: f.name, id: f.id });
window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push(a && a.answer ? c + ':' + a.answer : c);
    if (c === 'take_opened') { const o = window.__open; window.__open = {files: [], ask: false}; return o; }
    if (c === 'assoc_answer' && a && a.answer === 'si') return window.__apply;
    if (c === 'assoc_get' && a && a.start) window.__starts++;
    if (c === 'assoc_get') return {answer: null, count: 0, standing: window.__standing, due: !!(a && a.start && window.__start)};
    return JSON.stringify({}); } },
  event: { listen: async (n, f) => { window.__handlers[n] = f; return () => {}; } } };"""
r = Run(port=8927, wd="/tmp/wd_predefinito")
try:
    with sync_playwright() as p:
        r.b = p.chromium.launch()
        ctx = r.b.new_context(viewport={"width": 1400, "height": 900})
        pg = ctx.new_page(); pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');localStorage.setItem('mzlab.upd.last',String(Date.now()));localStorage.setItem('mzlab.rel.last',String(Date.now()))}catch(e){}")
        pg.add_init_script(FAKE)
        pg.goto(f"http://127.0.0.1:{r.port}/"); pg.wait_for_function("window.DESKDEF && typeof window.upload === 'function'", timeout=20000)
        pg.evaluate("() => { window.upload = (files, into) => { window.__ups.push([files.map(f => f.fake), into]); }; }")
        F = lambda *n: [{"id": i + 1, "name": x, "size": 10} for i, x in enumerate(n)]
        def arrive(files, ask, via_event=False):
            pg.evaluate("() => { window.__calls = []; window.__ups = []; }")
            pg.evaluate("o => { window.__open = o; }", {"files": files, "ask": ask})
            if via_event: pg.evaluate("() => window.__handlers['mzlab-open']({ payload: null })")
            else: pg.evaluate("DESKDEF.take()")
            pg.wait_for_function("window.__calls.includes('take_opened')")
        def dlg(): return pg.query_selector("#predefdlg[open]")
        def opened_into_data():
            arrive(F("a.mzML", "b.raw"), False)
            pg.wait_for_function("window.__ups.length === 1")
            assert pg.evaluate("window.__ups") == [[["a.mzML", "b.raw"], "data"]], pg.evaluate("window.__ups")
            assert dlg() is None
        step("a file opened from outside goes into the Data view, no question when it is not due", opened_into_data)
        def nothing():
            arrive([], True)             # take() has finished when evaluate returns
            assert pg.evaluate("window.__ups") == [] and dlg() is None
        step("an empty queue does nothing, not even the dialog", nothing)
        def event():
            arrive(F("c.mzML"), False, via_event=True); pg.wait_for_function("window.__ups.length === 1")
            assert pg.evaluate("window.__ups[0][0]") == ["c.mzML"]
        step("a second launch (event mzlab-open) takes the files into the open window", event)
        def labelled():
            pg.focus("body"); arrive(F("d.mzML"), True); pg.wait_for_selector("#predefdlg[open]")
            d = dlg()
            assert pg.evaluate("document.getElementById('predef-t').textContent") == pg.evaluate("I18N.t('predef.title')")
            assert d.get_attribute("aria-labelledby") == "predef-t" and d.get_attribute("aria-describedby") == "predef-d"
            names = pg.evaluate("[...document.querySelectorAll('#predefdlg button')].map(b => b.textContent)")
            assert names == [pg.evaluate(f"I18N.t('{k}')") for k in ("predef.yes", "predef.later", "predef.never")], names
            assert pg.evaluate("document.activeElement.textContent") == names[0], "focus starts on the first button"
            assert all(b["width"] >= 24 and b["height"] >= 24 for b in pg.evaluate("[...document.querySelectorAll('#predefdlg button')].map(b => b.getBoundingClientRect().toJSON())"))
        step("the dialog is modal, labelled, with the focus inside and targets of at least 24 px", labelled)
        def tab_stays():
            for _ in range(6):
                pg.keyboard.press("Tab"); assert pg.evaluate("document.activeElement === document.body || !!document.activeElement.closest('#predefdlg')")
        step("Tab never leaves the modal dialog for the page behind", tab_stays)
        def later():
            pg.click("#predefdlg button:nth-child(2)"); pg.wait_for_function("!document.getElementById('predefdlg')")
            assert "assoc_answer:no" in pg.evaluate("window.__calls")
        step("Not now answers «no» and closes", later)
        def esc():
            arrive(F("e.mzML"), True); pg.wait_for_selector("#predefdlg[open]"); pg.keyboard.press("Escape"); pg.wait_for_function("!document.getElementById('predefdlg')")
            assert "assoc_answer:no" in pg.evaluate("window.__calls")
        step("Esc is «Not now»", esc)
        def never():
            arrive(F("f.mzML"), True); pg.wait_for_selector("#predefdlg[open]"); pg.click("#predefdlg button:nth-child(3)"); pg.wait_for_function("!document.getElementById('predefdlg')")
            assert "assoc_answer:mai" in pg.evaluate("window.__calls")
        step("Don't ask again answers «mai»", never)
        def yes_with(res):
            pg.evaluate("r => { window.__apply = r; }", res)
            arrive(F("g.mzML"), True); pg.wait_for_selector("#predefdlg[open]"); pg.click("#predefdlg button:nth-child(1)")
            pg.wait_for_function("document.querySelectorAll('#predefdlg button').length === 1")
            assert "assoc_answer:si" in pg.evaluate("window.__calls")
            assert pg.evaluate("document.activeElement.textContent") == pg.evaluate("I18N.t('predef.done')")
            txt = pg.inner_text("#predefdlg"); title = pg.inner_text("#predef-t")
            pg.keyboard.press("Enter"); pg.wait_for_function("!document.getElementById('predefdlg')")
            return title, txt
        def yes():
            title, txt = yes_with({"outcome": "steps"})
            assert title == pg.evaluate("I18N.t('predef.guide.title')") and "xdg-mime default mzlab.desktop" in txt, txt     # headless Chromium reports Linux
        step("Yes records «si», asks the app to do it in the same call and, when the system gives no way, shows the steps of this system with a Close button that has the focus", yes)
        def done():
            title, txt = yes_with({"outcome": "done", "done": [".mzML"], "skipped": []})
            assert title == pg.evaluate("I18N.t('predef.applied.title')") and pg.evaluate("I18N.t('predef.applied.done')") in txt and "xdg-mime" not in txt, txt
        step("when the app did it, Yes says so and shows no steps", done)
        def partial():
            title, txt = yes_with({"outcome": "partial", "done": [".mzML", ".wiff"], "skipped": [".raw (Thermo)"]})
            assert ".mzML, .wiff" in txt and ".raw (Thermo)" in txt and "xdg-mime default mzlab.desktop" in txt, txt
        step("when another program owns some kinds, Yes names both groups and shows the steps for the rest", partial)
        def settings_page():
            title, txt = yes_with({"outcome": "settings"})
            assert pg.evaluate("I18N.t('predef.applied.settings')") in txt and "xdg-mime" not in txt, txt
        step("on Windows the system's page was opened: Yes says the user confirms there", settings_page)
        def at_start():
            pg.wait_for_function("window.__starts > 0")   # the page asks by itself 3 s after the load: let that go by, or it shows a second dialog in the middle of this step
            pg.evaluate("window.__start = false"); pg.evaluate("DESKDEF.start()")
            assert pg.query_selector("#predefdlg[open]") is None, "a start that is not due shows nothing"
            pg.evaluate("window.__start = true"); pg.evaluate("DESKDEF.start()"); pg.wait_for_selector("#predefdlg[open]")
            assert pg.inner_text("#predef-t") == pg.evaluate("I18N.t('predef.title')")
            pg.wait_for_function("document.getElementById('predefdlg').contains(document.activeElement)")   # Esc before the dialog has the focus goes to the page behind
            pg.evaluate("window.__calls = []"); pg.keyboard.press("Escape")
            try: pg.wait_for_function("!document.getElementById('predefdlg')")
            except Exception: raise AssertionError(f"still open after Esc: {pg.evaluate('[window.__calls, window.__starts]')}") from None   # an answer «no» here = Esc arrived and the question came again
            pg.evaluate("window.__start = false")
        step("the question comes by itself only at a start the native counter calls due", at_start)
        def settings_row():
            pg.evaluate("window.__standing = 'default'; window.__apply = {outcome: 'done', done: ['.mzML'], skipped: []}")
            pg.click("#np-set"); pg.wait_for_selector("#uipset")
            pg.wait_for_selector("#uip-predef"); pg.evaluate("window.__calls = []")
            pg.wait_for_function("document.getElementById('uip-predef-st').textContent.length > 0")
            assert pg.inner_text("#uip-predef-st") == pg.evaluate("I18N.t('predef.settings.state.default')")
            pg.click("#uip-predef")
            pg.wait_for_selector("#predefdlg[open]")
            assert "assoc_reset" in pg.evaluate("window.__calls")
            assert pg.inner_text("#predef-t") == pg.evaluate("I18N.t('predef.title')"), "the question first: nothing changes before Yes"
            assert "assoc_answer:si" not in pg.evaluate("window.__calls")
            pg.click("#predefdlg button:nth-child(1)"); pg.wait_for_function("document.querySelectorAll('#predefdlg button').length === 1")
            assert "assoc_answer:si" in pg.evaluate("window.__calls")
            pg.keyboard.press("Enter"); pg.wait_for_function("!document.getElementById('predefdlg')")
        step("the setting row tells when mzLab is already the default, forgets the old answer and asks again; only Yes changes anything", settings_row)
        def settings_row_silent():
            pg.evaluate("window.__standing = 'other'; window.__calls = []")
            pg.click("#np-set"); pg.wait_for_selector("#uip-predef"); pg.wait_for_function("window.__calls.includes('assoc_get')"); frames(pg, 2)
            assert pg.evaluate("(e => [e.textContent, e.offsetHeight])(document.getElementById('uip-predef-st'))") == ["", 0], "a row with nothing to say draws an empty box"
            pg.keyboard.press("Escape")
        step("when mzLab is not the default app the settings row shows no empty box", settings_row_silent)
        def opened_files_reach_the_side_list():
            # the real upload (not the recorder above): the files appear in the side list; the drop area stays visible and usable while they load,
            # and a second file added during loading is queued next to the first
            pg2 = ctx.new_page(); pg2.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
            pg2.add_init_script(FAKE)
            pg2.goto(f"http://127.0.0.1:{r.port}/"); pg2.wait_for_function("window.DESKDEF && typeof window.upload === 'function' && window.qqReady === true", timeout=60000)
            pg2.evaluate("""async () => { const b = await (await fetch('static/esempi/FullScan-15min.mzML')).blob();
                window.MZLAB_TOFILE = f => new File([b], f.name); window.__rows = 0; window.__hidden = 0;
                window.__blink = []; const seen = new Set();
                new MutationObserver(() => { const t = [...document.querySelectorAll('#flst .fl')].map(e => e.textContent).join('|');      // a name once in the list never leaves it: not when its progress row becomes the row of an open file
                    for (const n of ['Open_with', 'Second_one', 'Third_one']) if (t.includes(n)) seen.add(n); else if (seen.has(n)) window.__blink.push(n); }).observe(document.body, {subtree: true, childList: true});
                new MutationObserver(() => { if (!document.querySelector('#flst .fl.up')) return; window.__rows++; const d = document.querySelector('#drop');
                    if (d && d.offsetParent !== null && getComputedStyle(d).visibility === 'hidden') window.__hidden++; }).observe(document.body, {subtree: true, attributes: true, childList: true}); }""")
            arrive_on(pg2, F("Open_with.mzML"))
            pg2.wait_for_selector("#flst .fl.up, #flst .fl[data-k]", timeout=60000)
            pg2.evaluate("window.upload([window.MZLAB_TOFILE({name: 'Second_one.mzML'})], 'data')")
            pg2.wait_for_function("(() => { const t = [...document.querySelectorAll('#flst .fl')].map(e => e.textContent); return ['Open_with', 'Second_one'].every(n => t.some(x => x.includes(n))); })()", timeout=60000)   # both in one read: the list is redrawn when the first file ends
            names = pg2.evaluate("[...document.querySelectorAll('#flst .fl')].map(e => e.textContent)")
            assert any("Open_with" in n for n in names), names
            assert any("Second_one" in n for n in names), names
            pg2.wait_for_function("document.querySelectorAll('#flst .fl').length === 2 && !document.querySelector('#flst .fl.up')", timeout=60000)
            pg2.evaluate("OPENNOW.idle().then(() => window.upload([window.MZLAB_TOFILE({name: 'Third_one.mzML'})], 'data'))")   # one more with nothing else loading: its progress row ends with no other row running
            pg2.wait_for_function("document.querySelectorAll('#flst .fl[data-k]').length === 3 && !document.querySelector('#flst .fl.up')", timeout=60000)
            assert pg2.evaluate("window.__blink") == [], ("a name left the list while its file opened", pg2.evaluate("window.__blink"))
            assert pg2.evaluate("window.__hidden") == 0, "the drop area was hidden while files were loading"
            pg2.close()
        def arrive_on(pg2, files):
            pg2.evaluate("o => { window.__open = o; }", {"files": files, "ask": False})
            pg2.evaluate("DESKDEF.take()"); pg2.wait_for_function("window.__calls.includes('take_opened')")
        step("«Open with»: the files appear in the side list, the drop area stays usable and a second file is queued", opened_files_reach_the_side_list)
        def after_load():
            # the app's own webview can fire «load» before the loader has put this script in: the files of a double click must not stay in the queue
            pg3 = ctx.new_page(); pg3.on("pageerror", lambda e: r.errs.append(("pageerror", str(e)))); pg3.add_init_script(FAKE)
            pg3.goto(f"http://127.0.0.1:{r.port}/"); pg3.wait_for_function("window.DESKDEF && typeof window.upload === 'function' && document.readyState === 'complete' && window.__calls.includes('take_opened')", timeout=20000)
            pg3.evaluate("""f => { window.upload = (files, into) => { window.__ups.push([files.map(x => x.fake), into]); }; window.__open = { files: f, ask: false };
                const s = document.createElement('script'); s.src = 'static/predefinito.js?late'; document.body.appendChild(s); }""", F("late.mzML"))
            pg3.wait_for_function("window.__ups.length === 1", timeout=10000)
            assert pg3.evaluate("window.__ups") == [[["late.mzML"], "data"]]
            pg3.close()
        step("a script that runs after the load event still takes the files of the queue", after_load)
        def lang_en():
            pg.goto(f"http://127.0.0.1:{r.port}/"); pg.wait_for_function("window.DESKDEF", timeout=20000)
            pg.evaluate("DESKDEF.ask()"); pg.wait_for_selector("#predefdlg[open]")
            assert "double-click" in pg.inner_text("#predefdlg") and "Don't ask again" in pg.inner_text("#predefdlg")
        step("the texts come from the English catalog too", lang_en)
finally:
    r.close()
for s in steps: print(s)
print("ERRORS", [e for e in r.errs if e[0] != "console.warning"][:5])
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
