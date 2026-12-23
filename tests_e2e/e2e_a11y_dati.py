"""Accessibility of the Data view in the fast path (--smoke, mandatory CI job): axe-core (serious/critical, WCAG 2.2 AA, contrast included) on ten states (start, file, MRM, map, settings, search, calculator, periodic table in light and dark, integration window, MSn tree; moderate/minor best practice on the Data view),
keyboard only (every visible control reachable with Tab, visible focus, no focus trap in the charts, Esc closes each dialog), reflow at 320 CSS px (= 400 % zoom), forced colours
and reduced motion. Known gaps live in docs/agenti/accessibility.md and in KNOWN below (an id there is reported but does not fail).
Unlike e2e_axe_grafici this test does NOT skip when axe is missing: in CI that is a failure."""
# covers: mzlab/web/arrange.js, mzlab/web/settings.js, mzlab/web/paletta.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
sys.path.insert(0, str(ROOT))


AXE = axe_path()
if not AXE:
    print("FAIL axe-core not available (pip install axe-playwright-python)"); sys.exit(1)
KNOWN = set()          # axe rule ids tolerated for now (each one listed in docs/agenti/accessibility.md)
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_a11y_dati.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).replace("\n", " ")[:900]))
    state(name)
DIAG = """(() => { const D = window.__diag = [], T = performance.now(), say = (w, x) => D.push([Math.round(performance.now() - T), w, x, String(new Error().stack).split('\\n').slice(2, 9).map(l => l.replace(/https?:[^ ]*static\\//, '')).join(' < ')]);
  for (const k of ['files', 'panels']) { let v = E[k]; Object.defineProperty(E, k, { configurable: true, enumerable: true, get: () => v, set: n => { say('E.' + k, n && n.length); v = n; } }); }
  window.addEventListener('storage', e => say('storage', e.key)); addEventListener('pagehide', () => say('pagehide', 0)); document.addEventListener('visibilitychange', () => say('visibility', document.visibilityState)); })()"""
def state(name):
    try: LOG.append("STATE " + name[:40] + " | " + MAIN[0].evaluate("""() => JSON.stringify({diag: (window.__diag || ['none']).splice(0), files: E.files.map(f => [f.file, f.vis, f.gone]), panels: E.panels.map(p => p.type), tab: E.tab, view: document.body.className, url: location.href, up: Math.round(performance.now()), land: !!document.querySelector('#drop')?.offsetParent, open: BARRA.isOpen(), calc: BARRA.isOpen('calc'), dlg: [...document.querySelectorAll('dialog[open]')].map(d => d.id), focus: document.activeElement?.id})"""))
    except Exception as e: LOG.append("STATE " + name[:40] + " none " + str(e)[:200])
MAIN = [None]
LOG = []
import atexit; atexit.register(lambda: print("\n".join(LOG), flush=True))
r = Run(port=8868, wd="/tmp/wd_a11y")
RUN = """(sel) => axe.run(document.querySelector(sel) || document, {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}})
  .then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => [v.id, v.impact, v.nodes.length, v.nodes.slice(0, 3).map(n => n.target.join(' ')).join(' | ')]))"""
RUN_MINOR = """() => axe.run(document, {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa','best-practice']}})
  .then(r => r.violations.map(v => [v.id, v.impact, v.nodes.length, v.nodes.slice(0, 3).map(n => n.target.join(' ')).join(' | ')]))"""
from lib_nomi import LABEL_IN_NAME as NAMES  # noqa: E402  (WCAG 2.5.3 by hand, shared with e2e_flow_meta_grid)
def axe_ok(pg, sel="body"):
    v = [x for x in pg.evaluate(RUN, sel) if x[0] not in KNOWN]; assert not v, v
    n = pg.evaluate(NAMES, sel); assert not n, ("label in name", n)
VISIBLE = """() => [...document.querySelectorAll('button, select, input:not([type=hidden]), a[href], [role=button], [role=tab], [tabindex="0"], summary')]
  .filter(e => e.offsetParent !== null && !e.disabled && e.tabIndex >= 0 && !e.closest('[hidden], [inert], dialog:not([open])') && getComputedStyle(e).visibility !== 'hidden')"""
try:
    with sync_playwright() as p:
        pg = r.page(p); MAIN[0] = pg
        pg.add_script_tag(path=AXE)
        step("axe: start screen (no file)", lambda: axe_ok(pg))
        # Before the main page loads files: WebKit on macOS shares the origin's stored files and session between profiles, and a restored session keeps the MSn file from opening
        def msn():
            from lib_hr import synth
            from TP_Mine.tests.msn_synth import write_msn, caffeine_nodes
            F = write_msn(synth("a11ymsn") / "MSn_synth_t01.mzML", caffeine_nodes(), n_scans=12)
            q = r.b.new_page(viewport={"width": 1500, "height": 1400}, reduced_motion="reduce")
            q.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
            try:
                q.goto(f"http://127.0.0.1:{r.port}/", timeout=120000); q.wait_for_selector("#drop", timeout=120000)   # WebKit on a loaded runner needs over 30 s for the load event; the load is what wires the file picker, so it is waited for, with the budget of the next wait
                q.set_input_files("#pick", [str(F)])
                q.wait_for_function("[...document.querySelectorAll('#flist input[data-k=use]')].some(i => (i.closest('tr,li,label,div') || i).textContent.includes('MSn_synth_t01'))", timeout=180000)
                q.click("text=Load data"); q.wait_for_function("E.files.some(f => f.kind === 'infusion')", timeout=90000)
                q.evaluate("COMP.tree(E.files.findIndex(f=>f.kind==='infusion'))")
                try: q.wait_for_selector("#mt-tbl tr[data-n]", timeout=60000)
                except Exception:   # where the window stopped: the file kinds and the text of the output
                    print("MSN-STATE", q.evaluate("[E.files.map(f => f.kind + (f.dda ? '/dda' : '')), String((document.querySelector('#mt-out') || {}).textContent).slice(0, 400)]")); raise
                q.add_script_tag(path=AXE); axe_ok(q, "#bigdlg")
            finally:   # the files and the session of this page go, so that the main page does not find them in the shared store
                try: q.evaluate("QQRESET.wipe('files')")
                except Exception as e: print("MSN-WIPE", str(e)[:200])
                q.close()
        step("axe: MSn tree window", msn)
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15"), mz("B_MRM-t0")]); pg.wait_for_timeout(1000)
        pg.click("text=Load data"); ready(pg); pg.wait_for_timeout(1200)
        for k in range(6):
            LOG.append(f"LOAD {k} " + str(pg.evaluate("""async () => { const o = []; const walk = async (d, p) => { for await (const [n, h] of d.entries()) { if (h.kind === 'directory') await walk(h, p + n + '/'); else { let z = -1; try { z = (await h.getFile()).size; } catch (e) { z = String(e); } o.push(p + n + ':' + z); } } };
              try { await walk(await navigator.storage.getDirectory(), ''); } catch (e) { o.push('OPFS ' + e); }
              return JSON.stringify({unopen: (document.querySelector('#unopen') || {}).textContent, err: (document.querySelector('#err') || {}).textContent, loading: (document.querySelector('#loading') || {}).innerText, flist: (document.querySelector('#flist') || {}).innerText, pending: (E.pending || []).length, files: E.files.length, st: (typeof ST !== 'undefined' && ST.files || []).map(f => [f.name, f.use, f._pre]), upb: typeof UPBUSY === 'undefined' ? null : UPBUSY, lr: window.MZLAB_LR ? [[...MZLAB_LR.files.keys()], [...(MZLAB_LR.causes || [])]] : null, resetting: window.QQ_RESETTING, opfs: o.slice(0, 40)}).slice(0, 3500); }""")))
            pg.wait_for_timeout(1500)
        LOG.append("ERRS " + str(r.errs)[:3000])
        pg.add_script_tag(path=AXE)
        pg.evaluate(DIAG)
        step("axe: file loaded (Full Scan panels)", lambda: axe_ok(pg))
        def mrm():
            pg.evaluate("setTab('mrm')"); pg.wait_for_timeout(2500); ready(pg); axe_ok(pg)
            pg.evaluate("setTab('full')"); pg.wait_for_timeout(800)
        step("axe: MRM tab", mrm)
        def map_view():
            pg.evaluate("addPanel('map',{tab:'full'})"); pg.wait_for_timeout(2500); ready(pg); axe_ok(pg)
        step("axe: RT x m/z map", map_view)
        def minor():
            pg.evaluate("setTab('full')"); wait_for_js(pg, "E.tab === 'full'"); v = pg.evaluate(RUN_MINOR); assert not v, v
        step("axe moderate/minor (best practice): Data view", minor)
        def settings():
            pg.click("#np-set"); pg.wait_for_selector("#uipset", state="visible"); axe_ok(pg)
            pg.keyboard.press("Escape"); pg.wait_for_timeout(300)
        step("axe: settings", settings)
        def search():
            pg.keyboard.press("Control+k"); pg.wait_for_selector("#paletta:not([hidden])"); axe_ok(pg)
            pg.keyboard.press("Escape"); pg.wait_for_timeout(300); assert pg.evaluate("document.querySelector('#paletta').hidden"), "Esc must close the search bar"
        step("axe: search bar opens with Ctrl+K and closes with Esc", search)
        def minor_more():
            # states the Data view pass does not open: nested side panels once shared the side pane's region name (landmark-unique), the reset dialog skipped a heading level, the help pop-up and the error line sat outside every landmark
            def mn(what): v = pg.evaluate(RUN_MINOR); assert not v, (what, v)
            for btn, tab in (("#np-addloss", "addloss"), (None, "lists")):
                click_lists(pg) if btn is None else pg.click(btn); wait_for_js(pg, f"!!document.querySelector('#sb-panel-{tab}')?.offsetParent"); mn(tab)
                click_lists(pg) if btn is None else pg.click(btn); wait_for_js(pg, f"!document.querySelector('#sb-panel-{tab}')?.offsetParent")
            pg.click("#newrun"); wait_for_js(pg, "!!document.querySelector('#resetdlg')?.open"); mn("reset dialog")
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#resetdlg')?.open")
            pg.click(".hq[data-help=header]"); wait_for_js(pg, "!document.querySelector('#helppop').hidden"); mn("help pop-up")
            h = pg.evaluate("[document.querySelector('#helppop').getAttribute('role'), document.querySelector('#helppop').getAttribute('aria-label')]"); assert h[0] == "dialog" and h[1], h
            pg.keyboard.press("Escape"); wait_for_js(pg, "document.querySelector('#helppop').hidden")
            pg.evaluate("fail('synthetic error')"); mn("error line")
            assert pg.evaluate("document.querySelector('#err').getAttribute('role')") == "alert", "the error line must be announced (role=alert)"
            pg.evaluate("fail(null)")
        step("axe moderate/minor: side panels, reset dialog, help pop-up, error line", minor_more)

        def calc():
            pg.click("#stbar [data-cmd=addloss]"); wait_for_js(pg, "BARRA.isOpen('calc') && !!document.querySelector('#calcin').offsetParent"); axe_ok(pg, "#calcdlg")
            pg.click("#stbar [data-cmd=addloss]"); wait_for_js(pg, "!BARRA.isOpen('calc')")
        step("axe: calculator window", calc)
        def ptable():
            # the dialog is modal: axe runs on it alone, in both themes; the label-in-name check by hand (number, symbol, mass in the name, in order) runs inside axe_ok
            for th in ("light", "dark"):
                pg.evaluate(f"document.documentElement.setAttribute('data-theme','{th}')")
                pg.click("#np-pt"); wait_for_js(pg, "document.querySelectorAll('#refbody .pt-c').length >= 118"); axe_ok(pg, "#refdlg")
                n = pg.evaluate("document.querySelector('#refbody .pt-c[data-s=\"Cl\"]').getAttribute('aria-label')"); assert n.startswith("17, Cl, 34.9689, Chlorine"), n      # visible text first, in order
                # «Build a formula» on: the row, the marked elements and the pattern (sticks beside their table) in place of the card
                pg.click("#pt-fb"); pg.click('#refbody .pt-c[data-s="Zn"]'); pg.click('#refbody .pt-c[data-s="O"]'); wait_for_js(pg, "document.querySelectorAll('#pt-info .pt-pat tr').length > 3"); axe_ok(pg, "#refdlg")
                pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#refdlg').open")
            pg.evaluate("document.documentElement.removeAttribute('data-theme')")
        step("axe: periodic table dialog (light and dark, names contain the visible text in order; a formula being built with its pattern)", ptable)
        def integration():
            pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]})"); wait_for_js(pg, "(()=>{const p=E.panels.find(p=>p.type==='xic');return !!(p&&p._a&&p._a.sr&&p._a.sr.length)})()")
            pg.evaluate("(()=>{const p=E.panels.find(p=>p.type==='xic');addInt(p,p._a.sr[0],13.9,14.6)})()"); wait_for_js(pg, "!!document.querySelector('#manint-h')", timeout=60000)
            pg.evaluate("(h => { if (h.getAttribute('aria-expanded') !== 'true') h.click(); })(document.querySelector('#manint-h'))")
            wait_for_js(pg, "document.querySelectorAll('#manint-x tr').length > 1", timeout=60000)      # the card must list the peak
            pg.evaluate("document.querySelectorAll('#manint input[data-opt]').forEach(i => { if (!i.checked) i.click(); })"); wait_for_js(pg, "document.querySelector('#manint-x').innerText.includes('Gaussian')", timeout=60000)
            axe_ok(pg, "#manint")
        step("axe: Manual integrations card", integration)
        def esc_closes():
            pg.evaluate("E.panels.find(p=>p.type==='chrom').cv.focus()"); pg.keyboard.press("t"); pg.wait_for_selector("#tdati[open]")
            pg.keyboard.press("Escape"); pg.wait_for_timeout(300); assert not pg.evaluate("!!document.querySelector('#tdati[open]')"), "Esc must close the data table"
            pg.click("#np-set"); pg.wait_for_selector("#uipset", state="visible"); pg.keyboard.press("Escape"); pg.wait_for_timeout(300)
            assert pg.evaluate("(() => { const e = document.querySelector('#uipset'); return !e || e.hidden || e.offsetParent === null; })()"), "Esc must close the settings"
        step("keyboard: Esc closes the data table and the settings", esc_closes)
        # Safari (and WebKit on macOS) moves Tab only between form fields; Alt+Tab visits every control, like Tab elsewhere
        TAB_KEY = "Alt+Tab" if BROWSER == "webkit" else "Tab"
        def tab_reach():
            pg.evaluate("""() => { document.activeElement && document.activeElement.blur(); window.scrollTo(0, 0);
                // Firefox resumes Tab from the last focused element after a blur; put the starting point back at the top of the document
                const b = document.body; b.tabIndex = -1; b.focus(); b.removeAttribute('tabindex'); }""")
            want = pg.evaluate("(" + VISIBLE + ")().length"); seen, bad, trap = set(), [], False
            for i in range(want * 3 + 40):
                pg.keyboard.press(TAB_KEY)
                info = pg.evaluate("""() => { const e = document.activeElement; if (!e || e === document.body) return null;
                    const s = getComputedStyle(e), r = e.getBoundingClientRect();
                    const w = e.closest('.sb-search-box, #quick-card .bar'), ws = w && getComputedStyle(w);   // a search field shows its ring on the box around it
                    const ring = (s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) > 0) || (s.boxShadow && s.boxShadow !== 'none') || !!(ws && ws.outlineStyle !== 'none' && parseFloat(ws.outlineWidth) > 0);
                    const k = e.id || e.dataset.a || e.dataset.o || e.getAttribute('aria-label') || e.className || e.tagName;
                    return [k + '#' + [...document.querySelectorAll(e.tagName)].indexOf(e), !!ring, r.width * r.height > 0]; }""")
                if info is None: continue
                if info[0] in seen: break
                seen.add(info[0])
                if not info[1] and info[2]: bad.append(info[0])
            assert len(seen) >= want * 0.9, f"Tab reached {len(seen)} of {want} visible controls"
            assert not bad, "no visible focus indicator on: " + ", ".join(bad[:12])
        step("keyboard: Tab reaches the visible controls, each with a visible focus indicator", tab_reach)
        def no_trap():
            # Tab and Shift+Tab leave each chart's canvas (and the panel itself within a few presses); Escape on a canvas does not pin the focus.
            # A tab stop after the last panel: past the page's last control each engine sends the focus to its own chrome (Firefox keeps
            # activeElement there), which reads like a trap. The trail of each press ([element, inside the panel]) is printed on a red
            pg.evaluate("(() => { const b = document.createElement('button'); b.id = 'e2e-fine'; b.textContent = 'end'; document.body.appendChild(b); })()")
            def leaves(pid, key):
                trail = []
                for i in range(60):
                    pg.keyboard.press(key)
                    st = pg.evaluate(f"(() => {{ const a = document.activeElement, p = document.querySelector('[data-pid=\"{pid}\"]') || E.panels.find(q => q.id === {pid}).el; return [a ? a.tagName + '.' + (a.id || String(a.className).split(' ')[0]) : '', !!a && p.contains(a)]; }})()")
                    trail.append(st)
                    if st[0] and not st[0].startswith("BODY") and not st[1]: return True
                print("FOCUS-TRAIL", pid, key, trail[:12]); return False
            # a real trap (Tab sent back to the canvas inside the panel) must still be caught
            first = pg.evaluate("E.panels.find(p => p.el && p.el.offsetParent && p.el.querySelector('canvas[tabindex=\"0\"]')).id")
            pg.evaluate(f"(() => {{ const p = E.panels.find(q => q.id === {first}).el; p._trap = e => {{ if (e.key === 'Tab') {{ e.preventDefault(); p.querySelector('canvas[tabindex=\"0\"]').focus(); }} }}; p.addEventListener('keydown', p._trap, true); p.querySelector('canvas[tabindex=\"0\"]').focus(); }})()")
            assert not leaves(first, "Tab"), "a focus trap inside the panel is not detected"
            pg.evaluate(f"(() => {{ const p = E.panels.find(q => q.id === {first}).el; p.removeEventListener('keydown', p._trap, true); }})()")
            def charts():
                return pg.evaluate("E.panels.filter(p => p.el && p.el.isConnected && p.el.offsetParent && p.el.querySelector('canvas[tabindex=\"0\"]')).map(p => [p.id, p.type])")
            pg.evaluate("setTab('full')"); wait_for_js(pg, "E.tab === 'full'")
            for t in ("xic", "map"):
                if not any(c[1] == t for c in charts()):
                    pg.evaluate("addPanel('" + t + "',{tab:'full'" + (",traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]" if t == "xic" else "") + "})"); ready(pg)
                    wait_for_js(pg, "E.panels.some(p => p.type === '" + t + "' && p.el && !!p.el.querySelector('canvas[tabindex]'))")
            todo = charts(); assert len(todo) >= 3, todo
            for pid, typ in todo:
                for key in ("Tab", "Shift+Tab"):
                    pg.evaluate(f"E.panels.find(q => q.id === {pid}).el.querySelector('canvas[tabindex=\"0\"]').focus()")
                    if key == "Tab": pg.keyboard.press("Escape")
                    assert leaves(pid, key), f"keyboard trap in the {typ} chart (panel {pid}) with {key}"
            pg.evaluate("setTab('mrm')"); wait_for_js(pg, "E.tab === 'mrm'"); ready(pg)
            for pid, typ in charts():
                for key in ("Tab", "Shift+Tab"):
                    pg.evaluate(f"E.panels.find(q => q.id === {pid}).el.querySelector('canvas[tabindex=\"0\"]').focus()")
                    assert leaves(pid, key), f"keyboard trap in the {typ} chart (panel {pid}) with {key}"
            pg.evaluate("setTab('full')"); wait_for_js(pg, "E.tab === 'full'"); pg.evaluate("document.getElementById('e2e-fine').remove()")
        step("keyboard: no trap in the chart views (Tab and Shift+Tab leave each chart)", no_trap)
        def reflow():
            ctx = r.b.new_context(viewport={"width": 320, "height": 800}); q = ctx.new_page()
            q.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
            try:
                q.goto(f"http://127.0.0.1:{r.port}/?telefono=0", timeout=120000); q.wait_for_timeout(1500)   # a cold new context on macOS webkit takes over 30 s to load (twice in the night, same as line 43)
                q.set_input_files("#pick", [mz("B_FullMass-t0")]); q.wait_for_timeout(800); open_first(q); ready(q)
                w = q.evaluate("[document.documentElement.scrollWidth, document.documentElement.clientWidth]"); assert w[0] <= w[1] + 1, f"horizontal scroll at 320 px: {w}"
            finally: ctx.close()
        step("WCAG 1.4.10 reflow: 320 CSS px without horizontal page scroll", reflow)
        def forced():
            pg.emulate_media(forced_colors="active"); pg.wait_for_timeout(400)
            try:
                small = pg.evaluate("[...document.querySelectorAll('#dpanels button, #uip button')].filter(e => e.offsetParent && getComputedStyle(e).display !== 'none' && e.getBoundingClientRect().width === 0).length")
                assert small == 0, small
                assert pg.evaluate("matchMedia('(forced-colors: active)').matches"), "forced-colors emulation did not apply"
                axe_ok(pg)
            finally: pg.emulate_media(forced_colors="none")
        step("forced colours: controls keep their size and axe stays clean", forced)
        def motion():
            assert pg.evaluate("matchMedia('(prefers-reduced-motion: reduce)').matches")
            pg.click("#np-set"); pg.wait_for_selector("#uipset", state="visible"); pg.keyboard.press("Escape")
            pg.evaluate("setTab('full')"); pg.wait_for_timeout(700)
            run = pg.evaluate("document.getAnimations().filter(a => a.playState === 'running' && a.effect && a.effect.getComputedTiming().iterations === Infinity).map(a => (a.effect.target && (a.effect.target.id || a.effect.target.className)) + ':' + (a.animationName || a.transitionProperty))")
            assert not run, run
        step("prefers-reduced-motion: no looping animation after the actions", motion)
        def scrolls():
            # every smooth scroll asks FRAME.behavior(): instant for the system setting and for the in-app switch alone, smooth for neither
            pg.evaluate("""() => { window.__sb = []; const o = Element.prototype.scrollIntoView, w = window.scrollTo;
              Element.prototype.scrollIntoView = function (a) { __sb.push(String(a && a.behavior)); return o.call(this, a); };
              window.scrollTo = function (a, b) { if (a && typeof a === 'object') __sb.push(String(a.behavior)); return w.call(window, a, b); }; }""")
            def seen():
                pg.evaluate("__sb.length = 0; reveal(E.panels[0]); tableToView()"); wait_for_js(pg, "__sb.length >= 2")
                return pg.evaluate("[...new Set(__sb)]")
            try:
                got = seen(); assert pg.evaluate("FRAME.behavior()") == "auto" and got == ["auto"], ("system setting", got)
                pg.emulate_media(reduced_motion="no-preference"); pg.evaluate("document.documentElement.removeAttribute('data-a11y-reduce')")   # settings.js had set it at load
                got = seen(); assert pg.evaluate("FRAME.behavior()") == "smooth" and got == ["smooth"], ("no setting, no switch", got)
                pg.evaluate("document.documentElement.setAttribute('data-a11y-reduce', '')")
                got = seen(); assert pg.evaluate("FRAME.behavior()") == "auto" and got == ["auto"], ("in-app switch alone", got)
            finally:
                pg.evaluate("document.documentElement.removeAttribute('data-a11y-reduce')"); pg.emulate_media(reduced_motion="reduce")
        step("reduced motion (system setting or in-app switch): scrolls are instant", scrolls)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
