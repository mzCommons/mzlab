"""Desktop files opened from outside and the window «Open data files with mzLab» (mzlab/web/predefinito.js, predefinito-dialogo.js) with a simulated Tauri:
the queue goes into the Data view, the window as a question (Open all / Not now / Don't ask again, Esc, focus, labels), a switch for each maker, what it shows for each answer
of the system (done, Windows settings, macOS, nobody else, errors), the question at a start of the app, the event of a second launch, the settings row."""
# covers: mzlab/web/predefinito.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
FAKE = """window.MZLAB_DESKTOP = true; window.__calls = []; window.__open = {files: [], ask: false}; window.__handlers = {}; window.__ups = []; window.__sys = 'win'; window.__old = null; window.__stuck = []; window.__fail = ''; window.__types = {open: [10, 10, ''], thermo: [0, 1, 'Photo viewer'], sciex: [1, 3, ''], other: [0, 2, 'Scan tool']}; window.__left = [];
window.__table = () => ({system: window.__sys, groups: Object.entries(window.__types).map(([id, [on, n, by]]) => ({id, kinds: Array.from({length: n}, (_, i) => '.' + id + i), on, by: by && on < n ? [by] : []})), left: window.__left});
window.__start = false; window.__starts = 0; 
window.MZLAB_TOFILE = f => ({ fake: f.name, id: f.id });
window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push(a && a.ids ? 'set:' + a.ids.join('+') + ':' + a.answer : a && a.answer ? c + ':' + a.answer : c);
    if (c === 'take_opened') { const o = window.__open; window.__open = {files: [], ask: false}; return o; }
    if (c.startsWith('assoc_') && !(a && a.start) && window.__fail) throw window.__fail;
    if (c === 'assoc_get' && !(a && a.start)) return window.__old || {...window.__table(), left: []};
    if (c === 'assoc_answer' && a.ids) { window.__left = []; for (const id of a.ids) { const g = window.__types[id]; if (window.__stuck.includes(id)) window.__left.push('.' + id + '0'); else g[0] = a.answer === 'on' ? g[1] : 0; } return window.__table(); }
    if (c === 'assoc_get' && a && a.start) window.__starts++;
    if (c === 'assoc_get') return {due: !!(a && a.start && window.__start)};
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
        t = lambda k, **a: pg.evaluate("([k, a]) => I18N.t(k, a)", [k, a])
        sw = lambda g: f"#predefdlg input[data-g={g}]"
        B = lambda k: f"#predefdlg button[data-k='{k}']"
        types = lambda **g: pg.evaluate("g => { window.__types = g; window.__left = []; window.__stuck = []; window.__fail = ''; }", g)
        MIX = dict(open=[10, 10, ""], thermo=[0, 1, "Photo viewer"], sciex=[1, 3, ""], other=[0, 2, "Scan tool"])
        def ask():
            types(**MIX); pg.focus("body"); arrive(F("d.mzML"), True); pg.wait_for_selector("#predefdlg[open]")
        def gone(): pg.wait_for_function("!document.getElementById('predefdlg')")
        def called(c): pg.wait_for_function("c => window.__calls.includes(c)", arg=c)
        def labelled():
            ask(); d = dlg()
            assert pg.inner_text("#predef-t") == t("predef.title")
            assert d.get_attribute("aria-labelledby") == "predef-t" and d.get_attribute("aria-describedby") == "predef-d"
            names = pg.evaluate("[...document.querySelectorAll('#predefdlg button')].map(b => b.dataset.k)")
            assert names == ["predef.never", "predef.later", "predef.all"], names
            assert pg.evaluate("document.activeElement.dataset.k") == "predef.all", "focus starts on the main button"
            assert all(b["width"] >= 24 and b["height"] >= 24 for b in pg.evaluate("[...document.querySelectorAll('#predefdlg button, #predefdlg input')].map(b => b.getBoundingClientRect().toJSON())"))
            assert not [c for c in pg.evaluate("window.__calls") if c.startswith("set:")], "nothing changes before a choice"
        step("the window is modal, labelled, with the focus on its main button, and changes nothing by itself", labelled)
        def rows():
            assert pg.evaluate("[...document.querySelectorAll('#predefdlg input[role=switch]')].map(i => [i.dataset.g, i.checked])") == [["open", True], ["thermo", False], ["sciex", False], ["other", False]]
            txt = pg.inner_text("#predefdlg")
            for part in (".thermo0", t("predef.now", app="Photo viewer"), t("predef.photo"), t("predef.some", n=1, total=3), t("predef.folders")): assert part in txt, (part, txt)
        step("a row for each maker: its types, the switch, how many are on and the program that opens them now", rows)
        def tab_stays():
            for _ in range(8):
                pg.keyboard.press("Tab"); assert pg.evaluate("document.activeElement === document.body || !!document.activeElement.closest('#predefdlg')")
        step("Tab never leaves the modal dialog for the page behind", tab_stays)
        def later():
            pg.click(B("predef.later")); gone(); called("assoc_answer:no")
        step("Not now answers «no» and closes", later)
        def esc():
            ask(); pg.keyboard.press("Escape"); gone(); called("assoc_answer:no")
        step("Esc is «Not now»", esc)
        def never():
            ask(); pg.click(B("predef.never")); gone(); called("assoc_answer:mai")
        step("Don't ask again answers «mai»", never)
        def everything():
            ask(); pg.keyboard.press("Enter"); called("set:thermo+sciex+other:on")
            pg.wait_for_selector(B("predef.all"), state="hidden")
            assert pg.evaluate("[...document.querySelectorAll('#predefdlg input')].every(i => i.checked)") and pg.inner_text("#predef-msg") == ""
            assert pg.evaluate("document.activeElement.dataset.k") == "predef.done", "the focus goes to Close"
            pg.keyboard.press("Enter"); gone()
            assert "assoc_answer:no" not in pg.evaluate("window.__calls")
        step("one button turns on every maker that is not on yet, and the question is over", everything)
        def one_and_back():
            ask(); pg.click(sw("thermo")); called("set:thermo:on"); pg.wait_for_function("document.querySelector('#predefdlg input[data-g=thermo]').checked")
            assert not pg.is_checked(sw("other"))
            assert pg.query_selector(B("predef.never")) is None and pg.is_visible(B("predef.done")) and pg.is_visible(B("predef.all"))
            pg.click(sw("thermo")); called("set:thermo:off")
            pg.wait_for_function("!document.querySelector('#predefdlg input[data-g=thermo]').checked"); assert t("predef.now", app="Photo viewer") in pg.inner_text("#predefdlg")
            pg.click(B("predef.done")); gone()
        step("one switch changes only its maker, and turning it off gives the types back", one_and_back)
        def stuck(system, on, key):
            pg.evaluate("s => { window.__sys = s; }", system); ask()
            if not on: pg.evaluate("() => { window.__types.thermo[0] = 1; }"); pg.evaluate("dispatchEvent(new Event('focus'))"); pg.wait_for_function("document.querySelector('#predefdlg input[data-g=thermo]').checked")
            pg.evaluate("() => { window.__stuck = ['thermo']; }"); pg.click(sw("thermo")); pg.wait_for_function("document.getElementById('predef-msg').textContent !== ''")
            assert t(key, types=".thermo0") in pg.inner_text("#predef-msg"), pg.inner_text("#predef-msg")
            assert pg.is_checked(sw("thermo")) == (not on), "the switch shows what the system says"
        def windows():
            stuck("win", True, "predef.left.win"); pg.click(B("predef.win.open")); called("assoc_answer:settings")
            pg.evaluate("() => { window.__types.thermo[0] = 1; dispatchEvent(new Event('focus')); }")
            pg.wait_for_function("document.getElementById('predef-msg').textContent === ''"); assert pg.is_checked(sw("thermo"))
            pg.click(B("predef.done")); gone()
            stuck("win", False, "predef.left.win.off"); pg.click(B("predef.done")); gone()
        step("Windows wants the user to confirm: the window opens its settings and is up to date when the user comes back", windows)
        def others():
            for a in (("mac", True, "predef.left.mac"), ("mac", False, "predef.left.mac.off"), ("linux", True, "predef.left.linux"), ("linux", False, "predef.left.off")):
                stuck(*a); pg.click(B("predef.done")); gone()
            ask(); assert t("predef.photo") not in pg.inner_text("#predefdlg"), "Linux tells a photo by its content"
            pg.keyboard.press("Escape"); gone(); pg.evaluate("() => { window.__sys = 'win'; }")
        step("macOS and Linux: what did not change is named, with the reason", others)
        def errors():
            for why, key in (("no mzlab.desktop file", "predef.cannot"), ("old", "predef.old"), ("access denied", None)):
                pg.evaluate("w => { window.__fail = w === 'old' ? '' : w; window.__old = w === 'old' ? {answer: null, count: 0, standing: 'other'} : null; }", why); pg.evaluate("DESKDEF.ask()")
                assert dlg() is None, "no question when there is nothing to choose"
                pg.evaluate("loadScript('predefinito-dialogo.js').then(() => DESKDEFDLG.ask())"); pg.wait_for_selector("#predefdlg[open]")
                assert (t(key) if key else t("predef.error", detail=why)) in pg.inner_text("#predefdlg")
                pg.click(B("predef.done")); gone()
            pg.evaluate("() => { window.__fail = ''; window.__old = null; }")
        step("a copy that is not installed, an older app and an error each say so", errors)
        def at_start():
            pg.wait_for_function("window.__starts > 0")   # the page asks by itself 3 s after the load: let that go by, or it shows a second dialog in the middle of this step
            pg.evaluate("window.__start = false"); pg.evaluate("DESKDEF.start()")
            assert pg.query_selector("#predefdlg[open]") is None, "a start that is not due shows nothing"
            pg.evaluate("window.__start = true"); pg.evaluate("DESKDEF.start()"); pg.wait_for_selector("#predefdlg[open]")
            pg.wait_for_function("document.getElementById('predefdlg').contains(document.activeElement)")   # Esc before the dialog has the focus goes to the page behind
            pg.evaluate("window.__calls = []"); pg.keyboard.press("Escape")
            try: pg.wait_for_function("!document.getElementById('predefdlg')")
            except Exception: raise AssertionError(f"still open after Esc: {pg.evaluate('[window.__calls, window.__starts]')}") from None   # an answer «no» here = Esc arrived and the question came again
            pg.evaluate("window.__start = false")
        step("the question comes by itself only at a start the native counter calls due", at_start)
        def settings_row():
            types(**(MIX | {"thermo": [1, 1, ""]}))
            pg.click("#np-set"); pg.wait_for_selector("#uip-predef"); pg.evaluate("window.__calls = []")
            pg.wait_for_function("document.getElementById('uip-predef-st').textContent.length > 0")
            assert pg.inner_text("#uip-predef-st") == t("predef.settings.on", groups=f"{t('predef.g.open')}, {t('predef.g.thermo')}")
            pg.click("#uip-predef"); pg.wait_for_selector("#predefdlg[open]")
            assert pg.query_selector(B("predef.never")) is None and pg.is_visible(B("predef.all")), "opened by the user: no question"
            pg.keyboard.press("Escape"); gone()
            assert not [c for c in pg.evaluate("window.__calls") if c.startswith(("set:", "assoc_answer"))]
        step("the settings row names what opens with mzLab and opens the same window, without the question", settings_row)
        def settings_row_silent():
            types(thermo=[0, 1, ""]); pg.evaluate("window.__calls = []")
            pg.click("#np-set"); pg.wait_for_selector("#uip-predef"); called("assoc_get"); frames(pg, 2)
            assert pg.evaluate("(e => [e.textContent, e.offsetHeight])(document.getElementById('uip-predef-st'))") == ["", 0], "a row with nothing to say draws an empty box"
            pg.keyboard.press("Escape")
        step("when nothing opens with mzLab the settings row shows no empty box", settings_row_silent)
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
        def busy_launch():
            page = r.b.new_page()
            page.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
            page.add_init_script(FAKE)
            page.goto(f"http://127.0.0.1:{r.port}/")
            page.wait_for_function("window.qqReady && !!window.__handlers['mzlab-open']", timeout=60000)
            page.evaluate("""async () => {
                const blobs = await Promise.all([0, 15].map(async n => (await fetch('static/esempi/FullScan-' + n + 'min.mzML')).blob()));
                const size = Math.max(...blobs.map(b => b.size));
                window.arrived = 0;
                window.MZLAB_TOFILE = f => { window.arrived++; return new File([blobs[f.id], ' '.repeat(size - blobs[f.id].size)], f.name); };
                const submit = window.upload0, gate = new Promise(ok => { window.release = ok; });
                window.submitted = 0;
                window.upload0 = async (...args) => { window.submitted++; await gate; return submit(...args); };
                window.launch = id => {
                    window.__open = {files: [{id, name: 'S1.mzML', size}], ask: false};
                    window.__handlers['mzlab-open']({});
                };
                launch(0);
            }""")
            page.wait_for_function("window.submitted === 1")
            # Another run and a repeat of it arrive before the first index is available.
            page.evaluate("() => { launch(1); launch(1); }")
            page.wait_for_function("window.arrived === 3")
            page.evaluate("release()")
            page.wait_for_function("!UPBUSY && document.querySelector('#cartinfo').textContent === I18N.t('load.dup.one', {name: 'S1.mzML'})", timeout=60000)
            names = page.evaluate("ST.files.map(f => f.name).sort()")
            assert names == ["S1.mzML", "S1_2.mzML"], names
            assert page.evaluate("window.submitted") == 2
            page.close()
        step("busy second launches compare equal-sized runs and suppress only the true repeat", busy_launch)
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
            assert "Double-click" in pg.inner_text("#predefdlg") and "Don't ask again" in pg.inner_text("#predefdlg")
        step("the texts come from the English catalog too", lang_en)
finally:
    r.close()
for s in steps: print(s)
print("ERRORS", [e for e in r.errs if e[0] != "console.warning"][:5])
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
