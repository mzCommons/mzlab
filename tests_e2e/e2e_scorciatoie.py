"""Shortcuts of the registry actions/1: one keydown runs the field `shortcut` of the actions. Letters only with the focus on a chart (X, the one XIC entry, anywhere in the Data view) and never in a text field;
Ctrl/⌘ and Alt+1-3 anywhere; the panel «Shortcuts» (key ?) lists the registry (axe clean); the keys of the registry in the palette."""
# covers: mzlab/web/azioni.js, mzlab/web/azioni-tasti.js, mzlab/web/azioni-esc.js, mzlab/web/paletta.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
DIAGS = []
def diag(name):
    """On a failed step keep a screenshot and the state of the tooltip in .verifica/diag/ (the CI uploads that folder), to see why a hint did not show."""
    try:
        d = ROOT / ".verifica" / "diag"; d.mkdir(parents=True, exist_ok=True)
        tag = "".join(c if c.isalnum() else "_" for c in name)[:40]
        pg.screenshot(path=str(d / f"scorciatoie_{tag}.png"))
        info = pg.evaluate("""() => { const q = document.getElementById('qtip'), a = document.activeElement; return JSON.stringify({ qtip: q && { hidden: q.hidden, text: q.innerText, html: q.innerHTML.slice(0, 400), rect: q.getBoundingClientRect().toJSON() },
          active: a && { id: a.id, tag: a.tagName, a: a.dataset.a, cmd: a.dataset.cmd, focusVisible: a.matches(':focus-visible') }, view: typeof S !== 'undefined' ? S.view : null, timeline: window.__tl || null, dialogs: document.querySelectorAll('dialog[open]').length, hasFocus: document.hasFocus(),
          pannelli: (() => { try { const x = AZIONI.get('app.pannelli'), c = { view: S.view, p: E.active }; return [!!x.shortcut, AZIONI.shown(x, c), AZIONI.ready(x, c)]; } catch (e) { return String(e); } })(), activePanel: typeof E !== 'undefined' && E.active ? E.active.type : null }); }""")
        (d / f"scorciatoie_{tag}.json").write_text(info)
        DIAGS.append(f"DIAG {name}: {info[:4000]}")   # printed last: the job log shows only the tail of this test log
    except Exception as e2:
        print("diag failed:", str(e2)[:200])
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_scorciatoie.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:300]))
        diag(name)
AXE = axe_path()
RUN = """(sel) => axe.run(document.querySelector(sel) || document, {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}})
  .then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => [v.id, v.impact, v.nodes.length]))"""
r = Run(port=8901, wd="/tmp/wd_scorciatoie")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 950})
        if AXE: pg.add_script_tag(path=AXE)
        # the Mac Safari pages come first: run last they held the test open until the late downloads of the page, which the teardown cut (a blob: request WebKit reports)
        SAFARI = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.4 Safari/605.1.15"
        CHROME = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36"
        def page_mac(ua):
            c = r.b.new_context(user_agent=ua, viewport={"width": 1200, "height": 900}, reduced_motion="reduce")
            c.add_init_script("Object.defineProperty(Navigator.prototype,'platform',{get:()=>'MacIntel'});try{sessionStorage.setItem('mzlab.coiReload','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');}catch(_){}")
            q = c.new_page(); q.goto(f"http://127.0.0.1:{r.port}/"); ready(q)
            return c, q
        def rows_mac(ua):
            c, q = page_mac(ua)
            q.evaluate("SCORCIATOIE.apri()"); wait_for_js(q, "document.querySelector('#scorc[open]')")
            rows = q.evaluate("[...document.querySelectorAll('#scorc li')].map(li => [li.querySelector('kbd').textContent, li.querySelector('.sc-n').textContent, li.querySelector('.sc-n').title])")
            c.close(); return rows
        def option_tab():
            safari, chrome = rows_mac(SAFARI), rows_mac(CHROME)
            tab = [x for x in safari if x[0] == "⌥Tab"]
            assert tab and "Safari" in tab[0][1] and "Safari ›" in tab[0][2], f"Safari on a Mac: no ⌥Tab row with its name and the Safari setting in the panel: {safari}"
            assert any(x[0].startswith("⌘") for x in safari), f"the Mac keys are not written as ⌘: {safari}"
            assert not [x for x in chrome if x[0] == "⌥Tab"], f"⌥Tab row outside Safari: {chrome}"
        step("Safari on a Mac: the panel says that ⌥Tab reaches buttons and links (not in other Mac browsers)", option_tab)
        def option_tab_not_taken():
            c, q = page_mac(SAFARI)
            try:
                assert q.evaluate("AZIONI.actions.some(a => a.id === 'app.tabSafari')"), "no ⌥Tab action with a Mac Safari UA"
                # Alt+Tab sends an Alt keydown first: the listener keeps only the Tab one (a `once` listener would be spent on Alt)
                q.evaluate("window.__tabPrev = null; addEventListener('keydown', e => { if (e.key === 'Tab') window.__tabPrev = e.defaultPrevented; })")
                q.keyboard.press("Alt+Tab"); prev = q.evaluate("window.__tabPrev")
                assert prev is False, f"the app took ⌥Tab from Safari (defaultPrevented: {prev})"
            finally:
                c.close()
        step("⌥Tab is left to the browser", option_tab_not_taken)
        def key_tip(q, sel, expected):
            q.hover(sel)
            wait_for_js(q, f"document.querySelector('{sel}').matches(':hover') && !document.getElementById('qtip').hidden", 4000)
            assert q.locator("#qtip kbd").all_text_contents() == [expected], q.inner_text("#qtip")
            q.keyboard.press("Escape")
            assert q.is_hidden("#qtip")
        def mac_tips():
            c, q = page_mac(CHROME)
            try:
                key_tip(q, '#nav [data-v="data"]', "⌥1")
                key_tip(q, '#nav [data-v="flow"]', "⌥2")
                key_tip(q, '#nav [data-v="draw"]', "⌥3")
            finally:
                c.close()
        step("Mac shortcuts on all three navigation tabs", mac_tips)
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML"), str(EX / "FullScan-30min.mzML")])
        pg.click("#opbtn"); ready(pg)
        pnl = lambda t: f"E.panels.filter(q => q.type === '{t}')"
        focus = lambda t: pg.evaluate(f"(()=>{{const q={pnl(t)}.slice(-1)[0]; q.cv.focus(); return q.id}})()")
        n = lambda t: pg.evaluate(f"{pnl(t)}.length")
        def panel_lists_registry():
            pg.evaluate("document.activeElement && document.activeElement.blur()"); pg.keyboard.press("Shift+?")
            wait_for_js(pg, "document.querySelector('#scorc[open]')")
            got = pg.evaluate("[...document.querySelectorAll('#scorc li')].map(li => li.querySelector('kbd').textContent)")
            want = pg.evaluate("AZIONI.actions.filter(a => a.shortcut).map(a => AZIONI.keyText(a.shortcut))")
            assert got and set(got) <= set(want), (got, want)
            for k in ("Alt+1", "Alt+2", "Ctrl+O", "Ctrl+E", "?") if pg.evaluate("!/Mac/.test(navigator.platform)") else ("⌥1", "⌘O", "⌘E", "?"):
                assert k in got, (k, got)
            assert pg.evaluate("document.activeElement.closest('#scorc') !== null"), "the focus is inside the panel"
            if AXE: v = pg.evaluate(RUN, "#scorc"); assert not v, v
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#scorc[open]')")
        step("? opens the panel generated from the registry (axe clean), Esc closes it", panel_lists_registry)
        def tips():
            pg.bring_to_front()
            ready(pg)
            wait_for_js(pg, "E.panels.length >= 2 && E.panels.every(p => p._a) && !document.getElementById('fnext').disabled")
            pg.mouse.move(2, 2)
            frames(pg, 3)
            mac = pg.evaluate("/Mac|iPhone|iPad/.test(navigator.platform)")
            # timeline for diag(): what hides or shows the tooltip in this step (only read when the step fails)
            pg.evaluate("""() => { const t0 = performance.now(), L = window.__tl = [], q = document.getElementById('qtip');
              const add = (k, e) => L.push(Math.round(performance.now() - t0) + 'ms ' + k + ' ' + ((e && e.target && (e.target.id || e.target.tagName)) || '') + (e && e.key ? ' key=' + e.key : ''));
              ['scroll', 'keydown', 'mousedown', 'wheel', 'focusin', 'focusout', 'mouseout'].forEach(k => document.addEventListener(k, e => add(k, e), true));
              new MutationObserver(() => add('qtip.hidden=' + q.hidden + ' text=' + q.textContent.slice(0, 30))).observe(q, { attributes: true, childList: true, characterData: true, subtree: true }); }""")
            pg.focus("#fnext")
            pg.keyboard.press("Shift")
            pg.focus("#sb-toggle")
            pg.wait_for_selector("#qtip kbd:visible", timeout=3500)
            assert pg.inner_text("#qtip kbd") == ("⇧H" if mac else "Shift+H")
            pg.keyboard.press("Escape")
            key_tip(pg, "#fnext", "⌥→" if mac else "Alt+→")
            key_tip(pg, "#sb-toggle", "⇧H" if mac else "Shift+H")
            pg.evaluate("E.panels[0].cv.focus()")
            key_tip(pg, '[data-a="max"]', "F")
            pg.mouse.move(2, 2)
            # a customised binding shows as it is now
            pg.evaluate("window.oldF = AZIONI.get('view.fullscreen').shortcut; AZIONI.get('view.fullscreen').shortcut = { ...window.oldF, key: 'g' }")
            try:
                pg.evaluate("E.panels[0].cv.focus()")
                key_tip(pg, '[data-a="max"]', "G")
            finally:
                pg.evaluate("AZIONI.get('view.fullscreen').shortcut = window.oldF")
        def whole_view_tip():
            # the «whole view» buttons of a zoomed panel show the key of the action they run (Backspace); not zoomed, they are off and show none
            exp = pg.evaluate("AZIONI.keyText(AZIONI.get('chart.intera').shortcut)")
            pg.evaluate("(() => { const p = E.panels.find(x => x.type === 'chrom'); E.active = p; p.zoom = [p._a.x0 + 1, p._a.x1 - 1]; draw(p); p.cv.focus(); })()")
            wait_for_js(pg, "() => { const b = document.querySelector('#pbar [data-a=fit]'); return !!b && !b.disabled && b.getAttribute('aria-disabled') !== 'true' }")
            key_tip(pg, '#pbar [data-a="fit"]', exp)
            # a selected integration takes Backspace: no key on the button then
            pg.evaluate("(() => { const p = E.active; p.ints = [{ id: 7 }]; p.isel = 7; })()")
            pg.mouse.move(2, 2); pg.hover('#pbar [data-a="fit"]')
            wait_for_js(pg, "() => document.querySelector('#pbar [data-a=fit]').matches(':hover') && !document.getElementById('qtip').hidden", 4000)
            assert pg.locator("#qtip kbd").count() == 0, pg.inner_text("#qtip")
            pg.keyboard.press("Escape")
            pg.evaluate("(() => { const p = E.active; p.ints = []; p.isel = null; })()")
        step("the whole-view button shows its key when the chart is zoomed", whole_view_tip)
        step("live hints on global and focused chart controls", tips)
        def nothing_in_a_field():
            pg.evaluate("(()=>{const i=document.createElement('input');i.id='tmpin';document.body.appendChild(i);i.focus()})()")
            before = n("spec") + n("xic")
            for k in ("x", "Enter", "i", "r", "f", "?"): pg.keyboard.press(k)
            assert not pg.evaluate("!!document.querySelector('#scorc[open], dialog[open]')"), "no panel, no dialog"
            assert n("spec") + n("xic") == before
            pg.evaluate("document.getElementById('tmpin').remove()")
        step("the letters do nothing in a text field", nothing_in_a_field)
        def nothing_without_focus():
            pg.evaluate("document.activeElement && document.activeElement.blur()"); before = n("spec") + n("xic")
            for k in ("Enter", "i", "r"): pg.keyboard.press(k)
            assert n("spec") + n("xic") == before and not pg.evaluate("!!document.querySelector('dialog[open]')")
            pg.keyboard.press("x"); wait_for_js(pg, "!!document.querySelector('#xicdlg[open]')")      # X is the one XIC entry anywhere in the Data view (data.xic)
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('dialog[open]')"); assert n("spec") + n("xic") == before
        step("the chart letters need the focus on a chart; X opens the XIC dialog anywhere in the Data view", nothing_without_focus)
        def enter_spectrum():
            focus("chrom"); b = n("spec"); pg.keyboard.press("Enter"); wait_for_js(pg, f"{pnl('spec')}.length === {b + 1}"); ready(pg)
        step("Enter on a chromatogram: the spectrum at the cursor", enter_spectrum)
        def measure():
            focus("spec"); pg.keyboard.press("r"); wait_for_js(pg, f"(()=>{{const q={pnl('spec')}.slice(-1)[0]; return !!(q.meas && q.meas.ref != null)}})()")
        step("R on a spectrum: the measure starts at the highest peak", measure)
        def xic():
            focus("chrom"); pg.keyboard.press("x"); wait_for_js(pg, "!!document.querySelector('dialog[open]') || " + pnl("xic") + ".length > 0")
            if pg.evaluate("!!document.querySelector('dialog[open]')"): pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('dialog[open]')")
        step("X on a chromatogram: the XIC request", xic)
        def integrate():
            focus("chrom"); pg.keyboard.press("i")
            ready(pg)
            if pg.evaluate("!!document.querySelector('dialog[open]')"): pg.keyboard.press("Escape")
        step("I on a chromatogram does not break (integration or its guard)", integrate)
        def fullscreen():
            q = focus("chrom"); pg.keyboard.press("f"); wait_for_js(pg, f"E.panels.find(x => x.id === {q}).el.classList.contains('max')")
            pg.keyboard.press("f"); wait_for_js(pg, f"!E.panels.find(x => x.id === {q}).el.classList.contains('max')")
        step("F: full screen and back", fullscreen)
        def esc_priority():
            q = focus("spec"); panel = f"E.panels.find(x => x.id === {q})"
            pg.evaluate(f"(()=>{{const q={panel}; if (!(q.meas && q.meas.ref != null)) measSet(q, 0)}})()")
            pg.keyboard.press("f"); wait_for_js(pg, f"{panel}.el.classList.contains('max')")
            pg.keyboard.press("Escape"); wait_for_js(pg, f"!(({panel}).meas && ({panel}).meas.ref != null)")
            assert pg.evaluate(f"{panel}.el.classList.contains('max')"), "the first Esc took back the measure only, full screen stays"
            pg.keyboard.press("Escape"); wait_for_js(pg, f"!{panel}.el.classList.contains('max')")
            assert not pg.evaluate("ESC.prossimo()"), "nothing left for Esc"
        step("Esc: one thing per press, measure before full screen", esc_priority)
        def esc_menu_first():
            q = focus("chrom"); panel = f"E.panels.find(x => x.id === {q})"
            pg.keyboard.press("f"); wait_for_js(pg, f"{panel}.el.classList.contains('max')")
            pg.evaluate("document.getElementById('ctx').hidden = false")
            pg.keyboard.press("Escape"); wait_for_js(pg, "document.getElementById('ctx').hidden")
            assert pg.evaluate(f"{panel}.el.classList.contains('max')"), "the menu takes the Esc, full screen stays"
            pg.keyboard.press("Escape"); wait_for_js(pg, f"!{panel}.el.classList.contains('max')")
        step("Esc: an open menu goes before full screen", esc_menu_first)
        def whole_view():
            q = focus("chrom"); panel = f"E.panels.find(x => x.id === {q})"
            pg.evaluate(f"(()=>{{const q={panel}; q.zoom=[q._a.x0+1, q._a.x1-1]; draw(q)}})()")
            pg.keyboard.press("Backspace"); wait_for_js(pg, f"{panel}.zoom == null")
        step("Backspace: whole view (key of the registry)", whole_view)
        def views():
            pg.evaluate("document.activeElement && document.activeElement.blur()")
            pg.keyboard.press("Alt+Digit2"); wait_for_js(pg, "S.view === 'flow'")
            pg.keyboard.press("Alt+Digit3"); wait_for_js(pg, "S.view === 'draw'")
            pg.keyboard.press("Alt+Digit1"); wait_for_js(pg, "S.view === 'data'")
            wait_for_js(pg, "TPDraw.ready()", 120000)      # the Draw editor finishes loading before the next steps, not in the middle of one (it takes the focus then)
        step("Alt+1-3 change view (by code)", views)
        def open_files():
            assert not pg.evaluate("!!document.querySelector('dialog[open]:not([data-page])')"), "a dialog is still open"
            for tries in range(4):      # the Draw editor (Ketcher iframe) of the previous step can take the focus when it finishes loading, late on a slow runner: the key then goes to the iframe; blur again and retry
                pg.evaluate("document.activeElement && document.activeElement.blur()")
                try:
                    with pg.expect_file_chooser(timeout=6000): pg.keyboard.press("Control+o")
                    return
                except Exception:
                    if tries == 3: raise
        step("Ctrl+O opens the file chooser", open_files)
        def palette_key():
            pg.keyboard.press("Control+k"); wait_for_js(pg, "PALETTE.isOpen")
            pg.fill("#pal-in", "report")
            pg.wait_for_selector("#pal-l li .pal-k", timeout=15000)
            dbg = pg.evaluate("(async () => [(await PALETTE.search('report')).map(c => c.id), [BARRA.commands.find(c => c.id === 'report').azione, !!AZIONI.get('app.esporta'), document.querySelector('#pal-l li .pal-t').parentElement.innerHTML.replace(/<svg.*<\\/svg>/s, '')]])()")
            assert pg.locator("#pal-l .pal-k").count() >= 1, ("the palette shows the key of the report", dbg)
            pg.keyboard.press("Escape")
        step("the palette shows the key", palette_key)
        def side_bar():
            def toggle(want):      # a key goes to the Draw iframe when it holds the focus (late on a slow runner): blur again and press again
                for tries in range(4):
                    pg.evaluate("document.activeElement && document.activeElement.blur()")
                    pg.keyboard.press("Shift+H")
                    try: wait_for_js(pg, f"BARRA.open === {str(want).lower()}", 3000); return
                    except Exception:
                        if tries == 3: raise
            o = pg.evaluate("BARRA.open"); toggle(not o); toggle(o)
        step("Shift+H shows/hides the side panels", side_bar)
        def bar_keeps_field_focus():
            pg.evaluate("BARRA.close(false)"); wait_for_js(pg, "!BARRA.open")
            pg.evaluate("document.activeElement && document.activeElement.blur()"); pg.keyboard.press("Shift+H"); wait_for_js(pg, "BARRA.open")
            pg.evaluate("(()=>{const i=document.createElement('input'); i.id='tmpin'; document.body.appendChild(i); i.focus()})()")
            pg.evaluate("new Promise(ok => setTimeout(ok, 90))")      # queued after the side bar's own 90 ms focus timer, so it runs after that timer (order of timers, not a pause)
            assert pg.evaluate("document.activeElement.id") == "tmpin", "the side bar must not take the focus from a field focused after it opened"
            pg.evaluate("document.activeElement.blur(); document.getElementById('tmpin')?.remove()")
        step("a field focused while the side bar opens keeps the focus", bar_keeps_field_focus)
        def files():
            pg.evaluate("document.activeElement && document.activeElement.blur()")
            k0 = pg.evaluate("E.cur"); pg.keyboard.press("Alt+ArrowRight"); wait_for_js(pg, f"E.cur !== {k0}")
            pg.keyboard.press("Alt+ArrowLeft"); wait_for_js(pg, f"E.cur === {k0}")
            pg.evaluate("(()=>{const i=document.createElement('input'); i.id='tmpin'; document.body.appendChild(i); i.focus()})()")
            pg.keyboard.press("Alt+ArrowRight"); frames(pg, 3); assert pg.evaluate("E.cur") == k0, "Alt+Right in a text field must not change file"
            pg.evaluate("document.activeElement.blur(); document.getElementById('tmpin')?.remove()")
        step("Alt+Left/Right: previous/next file, not in a text field", files)
        def remove_all_shows_bar():
            pg.evaluate("BARRA.close(false)"); wait_for_js(pg, "!BARRA.open")
            pg.evaluate("removeAllFiles()"); wait_for_js(pg, "BARRA.open && BARRA.curTab === 'file'")
        step("Remove all brings the side bar back when hidden", remove_all_shows_bar)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
[print(d) for d in DIAGS]
