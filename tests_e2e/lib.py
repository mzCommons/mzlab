import os, re, subprocess, time, sys, shutil, tempfile; from pathlib import Path
from playwright.sync_api import sync_playwright
from lib_xic import XIC_BTN, OPEN_XIC_JS, open_xic; from lib_export import export_click; from lib_steps import Steps; import lib_flow_page   # noqa: F401 (step() of the tests, lib_steps.py; the XIC entry, lib_xic.py; the Draw export dialog, lib_export.py)
# The page has a CSP without unsafe-eval: Playwright's wait_for_function evaluates strings with eval, so it is replaced by a polling version that
# goes through page.evaluate (CDP, not blocked). Same signature for the cases used in the tests (expression string, timeout).
def _wff(self, expression, arg=None, polling=None, timeout=30000):
    import time
    t0 = time.time()
    while True:
        try:
            v = self.evaluate("(() => { return (" + expression + "); })()") if arg is None and isinstance(expression, str) and not expression.strip().startswith(("()", "function")) else self.evaluate(expression, arg)
            if v: return v
        except Exception as e:
            if "Execution context was destroyed" not in str(e) and "Target" not in str(e): last = e
        if (time.time() - t0) * 1000 > timeout: raise TimeoutError("wait_for_function: " + str(expression)[:120])
        self.wait_for_timeout(100)
from playwright.sync_api import Page as _Page
_Page.wait_for_function = _wff
# Every page counts its fetches in flight (window.__qqF) and the time of the last start/end (window.__qqT): ready() below waits for them
# instead of a fixed pause (the fixed pauses were more than half of the time of the e2e).
# A page that replaces window.fetch (browser.js answers `api/...` itself, with the Rust engine) is counted too: the assignment goes through a setter that wraps it.
_TRACK = ("(()=>{if(window.__qqF!==undefined)return;window.__qqF=0;window.__qqT=Date.now();"
          "const wrap=f=>function(...a){window.__qqF++;(window.__qqU=window.__qqU||[]).push(String((a[0]&&a[0].url)||a[0]));window.__qqT=Date.now();const done=()=>{window.__qqF--;window.__qqT=Date.now()};"
          "return f.apply(this,a).then(r=>{done();return r},e=>{done();throw e})};let cur=wrap(window.fetch);"
          "Object.defineProperty(window,'fetch',{configurable:true,get:()=>cur,set:f=>{cur=wrap(f)}})})()")
# The URL of every fetch is kept in window.__qqU (the Rust engine answers `api/...` in the page, so Playwright's request events never see those calls).
# Short timers pending (<= 0.4 s: debounces, redraws, toasts) and the time of the last DOM change are tracked as well: pg.wait_for_timeout(ms) below returns
# as soon as the page has been quiet for a moment (no fetch, no pending short timer, no DOM change) instead of sleeping for the whole `ms`.
_TRACK2 = ("(()=>{if(window.__qqP!==undefined)return;window.__qqP=0;const ids=new Map(),st=window.setTimeout,ct=window.clearTimeout;"
           "window.setTimeout=function(f,d,...a){d=+d||0;if(d>400||typeof f!=='function')return st.call(this,f,d,...a);window.__qqP++;window.__qqT=Date.now();"
           "const id=st.call(this,function(...b){if(ids.delete(id)){window.__qqP--;window.__qqT=Date.now()}return f.apply(this,b)},d,...a);ids.set(id,1);return id};"
           "window.clearTimeout=function(id){if(ids.delete(id)){window.__qqP--;window.__qqT=Date.now()}return ct.call(this,id)};"
           "new MutationObserver(()=>{window.__qqT=Date.now()}).observe(document,{subtree:true,childList:true,attributes:true,characterData:true})})()")
_TRACK = _TRACK + ";" + _TRACK2
_QUIET = ("(idle)=>{const k=document.getElementById('kframe');if(k&&k.getBoundingClientRect().width>0)return false;"
          "return document.getAnimations().length===0&&(window.__qqF||0)===0&&(typeof E==='undefined'||!E.pending||E.pending.length===0)&&(window.__qqP||0)===0&&Date.now()-(window.__qqT||0)>=idle}")
_real_wft = _Page.wait_for_timeout
_STAT = [0, 0]          # milliseconds asked for and really waited by the quiet pauses (MZLAB_E2E_STATS=1 prints them at the end)
import atexit
atexit.register(lambda: print("PAUSE STATS asked %.1f s, waited %.1f s" % (_STAT[0] / 1000, _STAT[1] / 1000)) if get_env("E2E_STATS") else None)
def _quiet_wft(self, ms):
    """Pause of at most `ms`: it ends earlier when the page has been quiet for max(100 ms, ms/10). Pauses of 150 ms or less stay real (the polling loops use them).
    MZLAB_E2E_PAUSE=exact brings back the fixed pauses (to tell a real bug from a missing wait); hold(pg, ms) is a pause that is always real."""
    if ms <= 150 or get_env("E2E_PAUSE") == "exact": return _real_wft(self, ms)
    import time
    idle, t0 = max(100, ms // 10), time.time()
    _STAT[0] += ms
    try:
        _real_wft(self, 60)
        while (time.time() - t0) * 1000 < ms:
            try:
                if self.evaluate(_QUIET, idle): return
            except Exception:
                return _real_wft(self, max(0, ms - int((time.time() - t0) * 1000)))
            _real_wft(self, 40)
    finally:
        _STAT[1] += (time.time() - t0) * 1000
        if get_env("E2E_STATS") == "2" and (time.time() - t0) * 1000 > ms * 0.8:
            try: print("SLOW PAUSE", ms, self.evaluate("[window.__qqF, window.__qqP, Date.now() - window.__qqT]"))
            except Exception: pass
_Page.wait_for_timeout = _quiet_wft
# Files given to the start screen (#pick): the call returns when all of them are in the list (the tests used to sleep and hope), as stage() does.
_real_sif = _Page.set_input_files
def _sif(self, selector, files, **k):
    _real_sif(self, selector, files, **k)
    n = sum(1 for f in files if str(f).lower().endswith(".mzml")) if isinstance(files, (list, tuple)) else 0       # a .dam goes to the other box
    if selector == "#pick" and n:
        try: self.wait_for_function(f"document.querySelectorAll('#flist input[data-k=use]').length>={n}", timeout=20000)
        except TimeoutError: pass
        _timings(self)
AUTO_TIMES = True       # False: the test looks at the raw proposals (e2e_ruoli_tempi)
def _timings(self):
    """Two or more samples: the tests that are not about roles and times write the missing times here (in the table, then quietly in the open files, as the old opening did)."""
    if not AUTO_TIMES: return
    try:
        if not self.evaluate("typeof RUOLI !== 'undefined' && typeof ST !== 'undefined' && ST.files.length >= 2"): return
        self.wait_for_function("RUOLI.busy() === 0 && ST.files.every(f => f.prop)", timeout=20000)
        self.evaluate("""() => { let t = 0; const e = []; ST.files.forEach(f => { if (RUOLI.timed(f) && f.time == null) { t += 10; f.time = t; if (OPENNOW.isOpen(f.name)) e.push({ file: f.name, role: RUOLI.roleOf(f), time: t, tconf: true }); } });
          if (e.length) SAMPLES.apply(e, true); renderFiles(); }""")
    except Exception: pass
LOADED = "typeof UPBUSY !== 'undefined' && UPBUSY === 0 && OPENNOW.busy() === 0 && !document.querySelector('#flst .fl.up')"
def loaded(pg, timeout=120000):
    """Waits until nothing is read or opened any more; on a timeout the message says what is still busy."""
    try: pg.wait_for_function(LOADED, timeout=timeout)
    except Exception as e:
        st = pg.evaluate("() => ({ up: UPBUSY, busy: OPENNOW.busy(), queue: OPENNOW.state(), rows: Array.from(document.querySelectorAll('#flst .fl.up')).map(r => (r.dataset.up || '') + ':' + r.className), conv: CONVROWS.rows.map(r => r.name + ':' + r.state + (r.msg ? ' [' + r.msg + ']' : '')), up: (document.querySelector('#up') || {}).innerText })")
        raise TimeoutError(f"{e} | still busy: {st}") from None
def diag(pg):
    """What the page holds right now, for the message of a failed step: conversion rows, the files of the Data tab, the notice line, and mzlab/files/ in OPFS (name, size, age)."""
    try:
        return pg.evaluate("""async () => {
          const o = { conv: CONVROWS.rows.map(r => r.name + ':' + r.state + (r.msg ? ' [' + r.msg + ']' : '')), files: (ST.files || []).map(f => f.name), up: (document.querySelector('#up') || {}).innerText, busy: [UPBUSY, OPENNOW.busy()] };
          try {
            const d = await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab').then(r => r.getDirectoryHandle('files')), out = [];
            for await (const [n, h] of d.entries()) { try { const f = await h.getFile(); out.push(n + ':' + f.size + ':' + (Date.now() - f.lastModified) + 'ms'); } catch (e) { out.push(n + ':' + e.name); } }
            o.opfs = out;
          } catch (e) { o.opfs = String(e); }
          return o; }""")
    except Exception as e: return f"diag failed: {str(e)[:80]}"
def open_first(pg, timeout=120000):
    """The first file shown: the files open as soon as they are read, hidden, and the landing stays until the student shows one.
    Waits until nothing is read or opened any more, then clicks the row of the first file of the sample table that is not a blank (firstOpenK) in the side list, unless a file is already shown."""
    loaded(pg, timeout)
    _timings(pg)
    # in the order of the sample table (by time), not the order the files were read
    k = pg.evaluate("""() => { if (E.files.some(f => f.vis && !f.gone)) return -1; const at = f => ST.files.findIndex(r => r.name === f.file.split('#')[0]);
      const fs = E.files.filter(f => !f.gone).sort((a, b) => at(a) - at(b)); if (!fs.length) return -1;
      return fs[firstOpenK(fs.map(f => ({ file: f.file, type: f.type })))].k; }""")
    if k < 0: return
    row = pg.locator(f"#flst .fl .nm[data-k='{k}']")
    if row.count() and row.first.is_visible(): _real_click(pg, f"#flst .fl .nm[data-k='{k}']")
    else: pg.evaluate("k => soloFile(E.files[k])", k)
    pg.wait_for_function("E.files.some(f => f.vis && !f.gone)", timeout=timeout)
def show_table(pg):
    """The sample table in place of the panels («Sample table», #samptab), after the first file is shown (open_first)."""
    open_first(pg)
    if pg.is_hidden("#wtable"): _real_click(pg, "#samptab")
    pg.wait_for_selector("#wtable", state="visible", timeout=10000)
def open_mzfinder(pg, host="tp-right", timeout=120000, page=False):
    """Loads the mzFinder package of the page (what Flow and the shared views use) and adds an empty #<host> div where a test mounts a component by hand."""
    pg.wait_for_function("!!window.QTOOLS && typeof window.QTOOLS.ensure === 'function'", timeout=timeout)
    pg.evaluate("() => window.QTOOLS.ensure()")
    pg.wait_for_function("!!window.TPTAB && !!window.TPLAZY", timeout=timeout)
    # the Data view stays visible now and its one-shot decorative leaf (9 s) would keep `getAnimations()` busy: reduced motion, as the a11y setting does
    pg.evaluate("() => document.documentElement.setAttribute('data-a11y-reduce', '1')")
    # page=True: the host is a full-screen scrolling page of its own (the table tests measure rows against the viewport)
    pg.evaluate("([h, page]) => { if (document.getElementById(h)) return; const o = document.createElement('div'); o.className = 'tp'; o.style.display = 'block'; if (page) o.style.cssText += ';position:fixed;inset:0;overflow:auto;z-index:2147483000;background:var(--bg,#fff)'; const d = document.createElement('div'); d.id = h; o.appendChild(d); document.body.appendChild(o); if (window.TPHELP) window.TPHELP.attach(o); }", [host, page])
_real_click = _Page.click
def _click(self, selector, *a, **k):
    # «Load data» is gone: the files are open already, the click is the first click on a file
    if isinstance(selector, str) and (selector == "#opbtn" or "Load data" in selector): return open_first(self)
    return lib_flow_page.click(_real_click, self, selector, *a, **k)
_Page.click = _click
_real_wfs = _Page.wait_for_selector
def _wfs(self, selector, *a, **k):
    # waiting for «Load data» = waiting for the end of the loading (the button is gone)
    if isinstance(selector, str) and (selector == "#opbtn" or "Load data" in selector):
        return loaded(self, k.get("timeout", 120000))
    return _real_wfs(self, selector, *a, **k)
_Page.wait_for_selector = _wfs
_real_ast = _Page.add_script_tag
def _add_script_tag(self, *a, **k):
    """The page forbids inline scripts (CSP script-src without 'unsafe-inline'): a file or a text is run with evaluate, as from the console, not as a <script> tag."""
    path, content = k.get("path"), k.get("content")
    if path or content:
        self.evaluate(content if content else open(path, encoding="utf-8").read())
        return None
    return _real_ast(self, *a, **k)
_Page.add_script_tag = _add_script_tag
_Page.set_input_files = _sif
def hold(pg, ms):
    """A pause that is really `ms` long (something that only time can bring, with nothing in the page to wait for)."""
    _real_wft(pg, ms)
from playwright.sync_api import Browser as _Br, BrowserContext as _Ctx
_np, _nc = _Br.new_page, _Br.new_context
# The public site hides the desktop-app download (sito.js); the tests run with it on, as the code still offers it.
# MZLAB_SITO_PRODUZIONE=1 (e2e_sito_pubblico) leaves the production values.
_SITE = "window.SITO_PUBBLICO=Object.freeze({scaricaApp:true,docs:true})"
def _site():
    return None if os.environ.get("MZLAB_SITO_PRODUZIONE") else _SITE
# Draw's side cards start folded but for three (disegno-riquadri.js): the tests that work inside them find them open, as a student who opened them
# would; e2e_disegno_riquadri asks for the real first visit (draw_cards=True).
_CARDS_OPEN = ("try{if(!localStorage.getItem('mzlab.draw.tabs'))localStorage.setItem('mzlab.draw.tabs',JSON.stringify(Object.fromEntries("
               "['lb-card','cut-card','mech-card','chk-card','cip-card','sub-card'].map(k=>[k,1]))))}catch(e){}")
PICK_AUTO = ("try{new MutationObserver(()=>{const b=document.querySelector('dialog#wiffchoose[open] button.go');if(b&&!b.disabled&&!b.dataset.auto){b.dataset.auto='1';setTimeout(()=>b.click(),0)}}).observe(document,{childList:true,subtree:true})}catch(e){}")          # the chooser always asks: a test that is not about it answers like a user who keeps the default ticks; e2e_wiff_choose asks for the dialog itself (pick_dialog=True)
def _extra(c, cards=False, pick=False, hidden=False): [c.add_init_script(js) for off, js in ((cards, _CARDS_OPEN), (pick, PICK_AUTO), (hidden, "try{localStorage.setItem('mzlab.dev.flow','1')}catch(e){}")) if not off]      # flow_hidden=True leaves storage untouched to test the default. ?flow=0 disables Flow.
def _start_prefs(k):
    """The site starts in English with the light theme whatever the browser says. A test that asks for a dark system scheme wants that UI,
    so the stored choice it would have made is set for it (only if the page has none yet). `lang_auto=True` (kept for old callers) leaves the real defaults."""
    if k.pop("lang_auto", False): return None
    js = ""
    if k.get("color_scheme") == "dark": js += "if(!localStorage.getItem('mzlab.prefs'))localStorage.setItem('mzlab.prefs',JSON.stringify({v:2,theme:'auto'}));"
    # once per tab: a test that resets the site's data must see the default afterwards, not the seeded choice again
    return ("try{if(window.name.indexOf('|mzseed')<0){window.name+='|mzseed';" + js + "}}catch(e){}") if js else None
def _new_page(self, *a, **k):
    k.setdefault("locale", "en-US")
    sp, dc, pd, fh = _start_prefs(k), k.pop("draw_cards", False), k.pop("pick_dialog", False), k.pop("flow_hidden", False)
    pg = _np(self, *a, **k); pg.add_init_script(_TRACK); _extra(pg, dc, pd, fh)
    if sp: pg.add_init_script(sp)
    if _site(): pg.add_init_script(_site())
    return pg
def _new_context(self, *a, **k):
    k.setdefault("locale", "en-US")
    sp, dc, pd, fh = _start_prefs(k), k.pop("draw_cards", False), k.pop("pick_dialog", False), k.pop("flow_hidden", False)
    c = _nc(self, *a, **k); c.add_init_script(_TRACK); _extra(c, dc, pd, fh)
    if sp: c.add_init_script(sp)
    if _site(): c.add_init_script(_site())
    return c
_Br.new_page, _Br.new_context = _new_page, _new_context


class _PersistentWebKit:
    """Stand-in for a WebKit Browser: every context is a persistent one (temporary profile directory, removed on close).
    The ephemeral context of Browser.new_page() has no website data store on disk and OPFS (the engine's file store) throws there (macOS)."""
    def __init__(self, bt, kw):
        self._bt, self._kw, self._open = bt, kw, []
    def new_context(self, **k):
        import tempfile
        k.setdefault("locale", "en-US")
        sp, dc, pd, fh = _start_prefs(k), k.pop("draw_cards", False), k.pop("pick_dialog", False), k.pop("flow_hidden", False)
        d = tempfile.mkdtemp(prefix="mzlab-wkprofile-")
        c = self._bt.launch_persistent_context(d, **self._kw, **k)
        self._open.append((c, d)); c.add_init_script(_TRACK); _extra(c, dc, pd, fh)
        if sp: c.add_init_script(sp)
        if _site(): c.add_init_script(_site())
        return c
    def new_page(self, **k):
        c = self.new_context(**k)
        return c.pages[0] if c.pages else c.new_page()
    def close(self):
        for c, d in self._open:
            try: c.close()
            except Exception: pass
            shutil.rmtree(d, ignore_errors=True)
        self._open = []
def stage(pg, files, timeout=90000):
    """Give the files to the start screen and wait until ALL of them are in the sample table (they open as soon as they are read)."""
    pg.set_input_files("#pick", [str(f) for f in files])
    pg.wait_for_function(f"document.querySelectorAll('#flist input[data-k=use]').length>={len(files)}", timeout=timeout)


def click_lists(pg):
    """Known contaminants has no button of its own: it lives in the Libraries menu of the toolbar (the same row toggles the panel)."""
    pg.click("#stbar [data-cmd=libraries]"); pg.wait_for_selector("#stmenu [data-cmd=lists]")
    pg.click("#stmenu [data-cmd=lists]")


def open_editor(pg):
    """Draw: the labels, the substructure search, the drawing check and the stereodescriptors are in the Editor menu, which closes on a click elsewhere."""
    if not pg.is_visible("#draw-editor-body"): pg.click("#draw-editor")


def open_labels(pg):
    """Draw: the Labels card (#lb-card: formula, mass, decimals, arrows) lives in the Editor menu and is folded: the card-open event shows the menu and unfolds it."""
    if pg.is_visible("#lb-dec"): return
    pg.evaluate("document.dispatchEvent(new CustomEvent('mzlab-card-open', { detail: document.querySelector('#lb-card') }))")
    pg.wait_for_selector("#lb-dec", state="visible")


def wait_for_js(pg, expr, timeout=30000):
    """Wait until the JavaScript expression is truthy: the state-based way to wait (never a fixed pause, never a raised timeout)."""
    pg.wait_for_function(expr, timeout=timeout)


def frames(pg, n=2):
    """Let the page draw `n` animation frames (events handled, canvases repainted): frame-based, not a fixed pause."""
    pg.evaluate("n => new Promise(ok => { const f = () => (--n > 0 ? requestAnimationFrame(f) : ok()); requestAnimationFrame(f); })", n)


def hd_click(pg, sel, keep=False):
    """Click a header control (CSS `sel`) the way a user reaches it: when a narrow header has moved it into the «⋯» menu, open that menu first and close it
    afterwards (`keep=True` leaves it open, for a control that opens a pop-up of its own inside the menu)."""
    opened = pg.evaluate("s => { const m = document.querySelector(s)?.closest('.hmore'); if (!m || !m.hidden) return false; m.closest('.pnl').querySelector('[data-a=more]').click(); return true; }", sel)
    pg.click(sel)
    if opened and not keep:
        pg.evaluate("s => { const m = document.querySelector(s)?.closest('.hmore'); if (m && !m.hidden) m.closest('.pnl').querySelector('[data-a=more]').click(); }", sel)

def wait_still(pg, sel, ms=300, timeout=30000):
    """Wait until the first element matching `sel` has had the same position and size for `ms` milliseconds (it is not moving or growing any more)."""
    pg.evaluate("window.__fermo = null")
    pg.wait_for_function("function (a) { const e = document.querySelector(a.sel); if (!e) return false; const r = e.getBoundingClientRect(), k = [r.x, r.y, r.width, r.height].map(v => Math.round(v * 10)).join(), t = performance.now(); "
                         "const w = window.__fermo && window.__fermo.sel === a.sel ? window.__fermo : (window.__fermo = {sel: a.sel, k, t}); if (w.k !== k) { w.k = k; w.t = t; } return t - w.t >= a.ms; }",
                         arg={"sel": sel, "ms": ms}, timeout=timeout)


from lib_saved import saved      # noqa: E402,F401  (kept here for `from lib import *`)


def ctrl_wheel(pg, dx, dy):
    """Ctrl/⌘ + wheel (the pinch of the trackpad): the zoom of the charts; the wheel alone scrolls the page."""
    pg.keyboard.down("Control"); pg.mouse.wheel(dx, dy); pg.keyboard.up("Control")
def ready(pg, timeout=90000, settle=400):
    """Wait until the page is quiet: no loading screen, no file shown before its index, no request to the server in flight, nothing started or ended for `settle` ms."""
    import time as _t
    t0 = _t.time()
    while True:
        q = pg.evaluate("() => { const l = document.querySelector('#loading'); return (!l || l.hidden) && (window.__qqF || 0) === 0 && (typeof E === 'undefined' || !E.pending || E.pending.length === 0 && !E.files[0]?._pre) ? Date.now() - (window.__qqT || 0) : -1; }")
        if q >= settle:
            bad = pg.evaluate("() => (typeof STATO === 'undefined' ? [] : STATO.verifica())")
            if bad: raise AssertionError("page state invariants broken: " + "; ".join(bad))
            return
        if _t.time() - t0 > timeout / 1000: raise TimeoutError("ready: the page is still loading")
        pg.wait_for_timeout(50)
def drawer(pg, tab="file", pin=True):
    """Open a tool of the toolbar drawer (the file list by default). Docked next to the charts. `pin` is kept for old callers."""
    pg.evaluate(f"(()=>{{BARRA.setTab('{tab}',{{noFocus:true,instant:true}})}})()"); pg.wait_for_timeout(300)
def close_side(pg):
    """Closes the side panel as a user does: the × of the full-width sheet (phone) or else the panel button of the main header."""
    pg.click("#sb-x" if pg.is_visible("#sb-x") else "#sb-toggle")
def open_ms2(pg):
    """Expands the product-ion (MS2) group of the file list (it starts folded), by clicking its header as a user does."""
    drawer(pg)
    if pg.locator("#flst .fgh[data-gt=ms2] .chv[aria-expanded=false]").count(): pg.click("#flst .fgh[data-gt=ms2] .chv")
    pg.wait_for_selector("#flst input[data-pr]", state="visible", timeout=10000)
def pick_kind(pg, value, panel="E.panels.find(q=>q.type==='chrom')"):
    """Chooses what a chromatogram panel plots (pda, press, an:<id>, reg) with the picker, as a user does."""
    pg.evaluate(f"{panel}.el.querySelector('[data-o=kind]').click()")
    pg.wait_for_function(f"!!{panel}.el.querySelector('.can-pop:not([hidden]) [data-kind=\"{value}\"]')")
    pg.evaluate(f"{panel}.el.querySelector('.can-pop [data-kind=\"{value}\"]').click()")

def open_kind(pg, kind):
    """As a student does: click, in the file list, the first file of an experiment type ('full', 'ms2', 'mrm'): that type becomes the current one."""
    k = pg.evaluate("kind => (E.files.find(f => f.kind === kind && !f.gone) || {}).k", kind)
    assert k is not None, f"no {kind} file loaded"
    if not pg.is_visible("#flst"): pg.click("#stbar [data-cmd=file]")      # the file list is a drawer: open it first
    # a folded group (product ion starts folded) is opened first; the groups are the acquisition modes of the engine (`msn`, `dda`, ...), not the kind of the file
    while pg.locator("#flst .fgh .chv[aria-expanded=false]").count() and not pg.is_visible(f"#flst .fl[data-k='{k}'] .nm"): pg.click("#flst .fgh .chv[aria-expanded=false] >> nth=0")
    pg.wait_for_selector(f"#flst .fl[data-k='{k}'] .nm", state="visible")
    # two clicks on one name within 400 ms are a double click of the list («only this file», lista-file.js): two separate clicks on the same file are spaced past it
    pg.wait_for_function("k => !window.__okLast || window.__okLast.k !== k || performance.now() - window.__okLast.t > 450", arg=k)
    pg.click(f"#flst .fl[data-k='{k}'] .nm")
    pg.evaluate("k => { window.__okLast = { k, t: performance.now() }; }", k)
def shut(pg, sel):
    """Close a floating window by its × button. In the Dati view the calculator and the reference tables are tabs of the sidebar (no × there): then there is nothing to close."""
    if pg.is_visible(sel): pg.click(sel)
def a11y_open(pg):
    """The readability controls of the settings are flat (never folded): nothing to open before touching font, contrast or palette."""
    pg.wait_for_selector("#uip-list")
def set_pal(pg, v):
    a11y_open(pg); pg.select_option("#uip-pal", v)
def get_env(suffix: str, default=None):
    """Read MZLAB_<suffix> or legacy QQQ_<suffix> (MZLAB_* takes precedence)."""
    return os.environ.get(f"MZLAB_{suffix}", os.environ.get(f"QQQ_{suffix}", default))


# Browser of the tests: MZLAB_BROWSER / QQQ_BROWSER=chromium (default) | firefox | webkit (the engine of Safari); tools/verifica.py --browser sets it.
# Every script asks for `p.chromium`: here it is pointed at the chosen browser, so no test has to change.
BROWSER = get_env("BROWSER", "chromium")
if BROWSER != "chromium":
    from playwright.sync_api import Playwright as _PW
    _PW.chromium = property(lambda self: getattr(self, BROWSER))
    if BROWSER == "webkit":
        from playwright.sync_api import BrowserType as _BT
        _launch = _BT.launch
        _BT.launch = lambda self, **kw: _PersistentWebKit(self, kw) if self.name == "webkit" else _launch(self, **kw)
# Two rules of iOS Safari that Chromium's touch emulation does not follow, for the iPad tests (an init script):
# a long press fires no native contextmenu, and a tap fires mousedown / mouseup / click only when the touched node or an ancestor below <body>
# responds to clicks (an interactive element, a click or mouse listener of its own, cursor:pointer); listeners on the document do not count.
IOS_TOUCH = """(() => {
  addEventListener('contextmenu', e => { if (e.isTrusted) { e.stopImmediatePropagation(); e.preventDefault(); } }, true);
  const own = new WeakSet(), T = new Set(['click', 'mousedown', 'mouseup']), add = EventTarget.prototype.addEventListener;
  EventTarget.prototype.addEventListener = function (t, f, o) { if (T.has(t) && this instanceof Element) own.add(this); return add.call(this, t, f, o); };
  const I = 'a[href],button,input,select,textarea,label,summary,[role=button],[role=menuitem],[role=link],[role=tab],[role=option],[role=checkbox],[onclick]';
  const ok = n => { for (let e = n instanceof Element ? n : n && n.parentElement; e && e !== document.body && e !== document.documentElement; e = e.parentElement)
    if (own.has(e) || e.onclick || e.onmousedown || e.onmouseup || e.matches(I) || getComputedStyle(e).cursor === 'pointer') return true; return false; };
  let at = 0; addEventListener('touchend', () => { at = Date.now(); }, true);
  for (const t of T) addEventListener(t, e => { if (e.isTrusted && Date.now() - at < 1000 && !ok(e.target)) e.stopImmediatePropagation(); }, true);
})();"""
FILES = ["B_FullMass-t0", "B_FullMass-t15", "B_FullMass-t60", "B_MS2-t15", "B_MRM-t0"]
# Paths are relative to this folder: code = parent of tests_e2e; the lab files come from the private data repository
# (tools/dati_percorsi.py finds it), or from $MZLAB_MZML / $MZLAB_DAM (QQQ_* aliases)
HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools"))
import chromium_cloud  # noqa: E402
chromium_cloud.abilita()
from dati_percorsi import percorso  # noqa: E402

def _find_mz():
    env = get_env("MZML")
    if env and Path(env).exists(): return Path(env)
    c = percorso("dati/3200 qtrap/mzML")
    if c and (c / "B_FullMass-t0.mzML").exists(): return c
    return ROOT.parent / "esempio_conversione" / "mzml"

def _find_dam():
    env = get_env("DAM")
    if env and Path(env).exists(): return Path(env)
    name = "Lab_inq_FullMass_pos_max480.dam"
    c = percorso(f"dati/3200 qtrap/dam/{name}")
    if c: return c
    return ROOT.parent / "QqQ" / "Metodi inquinanti" / name

MZ = _find_mz()
DAM = _find_dam()
SH = str(HERE / "shots") + "/"
os.makedirs(SH, exist_ok=True)
def mz(f): return str(MZ / f"{f}.mzML")
def wasm_cap(man: dict, key: str) -> int:
    """Inclusive byte limit for `key`: apply the build tolerance to the `tetto` of the module in tools/moduli/ that lists the key (a fused module has one cap for all its keys)."""
    import sys
    sys.path.insert(0, str(ROOT / "tools"))
    import moduli
    return next(moduli.tollerato(r["tetto"]) for r in moduli.load_manifests().values() if key in r.get("chiavi", {}))

def free_port() -> int:
    import socket
    with socket.socket() as so:
        so.bind(("127.0.0.1", 0)); return so.getsockname()[1]
def copy_file(src, dst):
    """Copy a file into the shared site/ only when it differs, by an atomic rename: tests that run together (every one makes sure the site has the current sources) never see a half-written file."""
    src, dst = Path(src), Path(dst)
    b = src.read_bytes()
    if dst.exists() and dst.read_bytes() == b: return
    t = dst.with_name(f".{dst.name}.{os.getpid()}.tmp"); t.write_bytes(b); os.replace(t, dst)
def write_file(dst, text):
    """As copy_file(), for a text."""
    dst = Path(dst); b = text.encode("utf-8")
    if dst.exists() and dst.read_bytes() == b: return
    t = dst.with_name(f".{dst.name}.{os.getpid()}.tmp"); t.write_bytes(b); os.replace(t, dst)
def build_feat(static, env=None):
    """Give the copy of the site the .wasm of mzFinder: copied from site/static when built there, else tools/build_feat_wasm.sh, one process at a time: it shares cargo's target/ and its artefacts, so parallel tests would clash."""
    import json, subprocess, tempfile
    from flock_util import lock_exclusive
    ready = ROOT / "site" / "static"
    man = ready / "wasm-feat" / "manifest.json"
    if man.exists() and "feat" in json.loads(man.read_text()):          # already built in the shared site (CI, local runs): copy it instead of building again; a manifest of the routes only has no mzFinder
        for d in ("wasm-feat", "wasm-lettori"):
            if (ready / d).is_dir(): shutil.copytree(ready / d, Path(static) / d, dirs_exist_ok=True)
        return
    with open(os.path.join(tempfile.gettempdir(), "mzlab-build-feat.lock"), "w") as lk:
        lock_exclusive(lk)
        subprocess.run(["tools/build_feat_wasm.sh", str(static)], cwd=ROOT, check=True, env=env, capture_output=True)


# tools/verifica.py runs several tests at once (MZLAB_E2E_PARALLEL=1 / QQQ_E2E_PARALLEL=1): then every Run takes a free port and its own work folder,
# because a few tests share the fixed ones (they were written to run one after the other)
PARALLEL = get_env("E2E_PARALLEL") == "1"
class Run:
    def __init__(s, port=8811, wd="/tmp/wd1", fresh=True):
        s._hold = None
        if PARALLEL:          # the port stays bound by this process until the server has it: free_port() alone lets two tests pick the same one, and the first server to close then cuts the loads of the other (net::ERR_FAILED on a script)
            import socket
            h = socket.socket()
            if os.name != "nt": h.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)       # the server's connections of the test leave TIME_WAIT entries on this port: without it a test that binds the port again (e2e_impronta_lenta) gets 'Address already in use'
            h.bind(("127.0.0.1", 0)); h.listen(256); port = h.getsockname()[1]; wd = f"{wd}_{port}"
            if os.name == "nt": h.close()          # Windows cannot hand a socket to a child (no pass_fds): the port is released at once, as before the socket was kept
            else: s._hold = h
        s.port, s.wd, s.errs, s.sw, s.navs = port, wd, [], [], []
        if fresh: shutil.rmtree(wd, ignore_errors=True)
        s._log = tempfile.TemporaryFile(mode="w+", encoding="utf-8")       # the built site with the Rust engine (tools/prepara_sito.py): what the students get; a log file, not a pipe: nobody drains a pipe and the server blocks on its own request log when it fills
        s.srv = subprocess.Popen([sys.executable, str(Path(__file__).with_name("servi.py")), str(port), str(ROOT / "site")] + ([f"--fd={s._hold.fileno()}"] if s._hold else []), cwd=str(ROOT),
                                 stdout=s._log, stderr=subprocess.STDOUT, text=True, **({"pass_fds": (s._hold.fileno(),)} if s._hold else {}))
        # ready as soon as the server answers (it was a fixed 2 s wait)
        import urllib.request
        t0 = time.time()
        while time.time() - t0 < 15:
            try:
                urllib.request.urlopen(f"http://127.0.0.1:{port}/", timeout=1).read(); break
            except Exception:
                time.sleep(0.1)
    def page(s, p, tour=False, qaqc=False, motion=False, draw_cards=False, touch=False, **ctx):
        s.b = p.chromium.launch()
        pg = s.b.new_page(**{"viewport": {"width": 1500, "height": 2200}, "reduced_motion": "no-preference" if motion else "reduce", "draw_cards": draw_cards, **({"has_touch": True} if touch else {}), **ctx})
        pg.add_init_script("try{sessionStorage.setItem('mzlab.coiReload',new URLSearchParams(location.search).get('ripn')||'1');}catch(_){}")          # the one reload of the first visit (browser.js isolateOnce) would cut a test short: e2e_isolamento is the one that wants it
        if not tour:
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        else:          # the tour tests want the invitation of the tour, but not the hint of the side-by-side panels: it shows up after a few seconds (later under load) over the spectrum and takes the clicks of the test
            pg.add_init_script("try{localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        if qaqc:       # QA/QC is hidden for now: only this switch (as ?qaqc=1) shows it
            pg.add_init_script("try{localStorage.setItem('mzlab.dev.qaqc','1');}catch(_){}")
        pg.on("pageerror", lambda e: None if "ResizeObserver loop" in str(e) else s.errs.append(("pageerror", str(e) + " @ " + " | ".join((getattr(e, "stack", "") or "").split("\n")[1:5]))))          # diagnostics: the first stack frames say which script threw. WebKit alone reports the ResizeObserver notice as an error; errori.js drops it too
        pg.on("console", lambda m: s.errs.append(("console." + m.type, m.text)) if m.type in ("error", "warning") and "GL Driver Message" not in m.text and "using link preload but not used" not in m.text else None)       # not page errors: software-GL hints of the 3D viewer, and WebKit's note that a preloaded script was injected later than a few seconds after load; pg.context.on("console", lambda m: s.sw.append((m.type, m.text)) if m.page is None else None)       # the latter is the service worker: printed by report(), not an error of the page
        pg.on("requestfailed", lambda r: s.errs.append(("reqfail", r.url, r.failure))); pg.on("framenavigated", lambda f: s.navs.append(time.strftime("%H:%M:%S ") + f.url) if f == pg.main_frame else None)       # printed by report(): a page that started again under the test explains missing panels
        pg.on("response", lambda r: s.errs.append(("http%d" % r.status, r.url)) if r.status >= 400 else None)
        pg.goto(f"http://127.0.0.1:{s.port}/")
        pg.wait_for_timeout(800)
        return pg
    def release_port(s):
        """For a test that stops this server and binds `s.port` itself: the socket kept here would answer 'Address already in use'."""
        if s._hold: s._hold.close(); s._hold = None
    def close(s):
        try: s.b.close()
        except Exception: pass
        s.srv.terminate()
        if s._hold: s._hold.close()
        s._log.seek(0); s.log = s._log.read()
        shutil.rmtree(s.wd, ignore_errors=True)       # the uploaded files (80 MB each for the high-resolution ones) are not kept: the disk of a session is limited
    def report(s):
        print("--- SERVER LOG (tail)\n", s.log[-1500:])
        print("--- BROWSER ERRORS", len(s.errs))
        print(*s.errs, *(["--- SERVICE WORKER", *s.sw[-20:]] if s.sw else []), "--- PAGE LOADS", *s.navs[-20:], sep="\n")

# ---- .xlsx reading without libraries (zip + XML), plus openpyxl as a second opinion when it is installed
def xlsx_rows(path, n=1):
    """Rows of worksheet n as lists of ('n', float) | ('s', text) | None, read straight from xl/worksheets/sheetN.xml."""
    import zipfile, re
    import xml.etree.ElementTree as ET
    ns = {"m": "http://schemas.openxmlformats.org/spreadsheetml/2006/main"}
    z = zipfile.ZipFile(path); assert z.testzip() is None
    root = ET.fromstring(z.read(f"xl/worksheets/sheet{n}.xml")); rows = []
    for r in root.iter("{%s}row" % ns["m"]):
        row = {}
        for c in r.findall("m:c", ns):
            col = 0
            for ch in re.match(r"[A-Z]+", c.get("r")).group(): col = col * 26 + ord(ch) - 64
            if c.get("t") == "inlineStr": row[col - 1] = ("s", "".join(t.text or "" for t in c.iter("{%s}t" % ns["m"])))
            else:
                v = c.find("m:v", ns); row[col - 1] = ("n", float(v.text)) if v is not None else None
        rows.append([row.get(i) for i in range(max(row) + 1)] if row else [])
    return rows
def xlsx_sheets(path):
    import zipfile, re
    z = zipfile.ZipFile(path); return re.findall(r'<sheet name="([^"]*)"', z.read("xl/workbook.xml").decode("utf-8"))
def xlsx_openpyxl(path):
    try: import openpyxl
    except ImportError: return None
    import shutil, tempfile
    tmp = os.path.join(tempfile.mkdtemp(), "t.xlsx"); shutil.copy(path, tmp)      # downloads have no extension, openpyxl wants one
    return openpyxl.load_workbook(tmp, data_only=True)


def dlmenu(pg, scope, kind):
    """«Download ▾» of a panel: open the menu, then choose the PNG image or the Excel data (kind = 'png' | 'xlsx')."""
    bar(pg, scope, "dl")
    pg.locator("#ctx div", has_text="Image" if kind == "png" else "Excel").first.click()


def axe_path():
    """Path of axe.min.js ($AXE_JS or the axe-playwright-python package), None when axe-core is not available."""
    p = os.environ.get("AXE_JS")
    if p and os.path.exists(p): return p
    try:
        import axe_playwright_python
        q = os.path.join(os.path.dirname(axe_playwright_python.__file__), "axe.min.js")
        return q if os.path.exists(q) else None
    except ImportError:
        return None

from lib_barra import bar, bar_loc, bar_pick  # noqa: E402,F401  (the shared panel bar helpers live in their own file: this one is at its size limit)

def open_search(pg):      # opens Search on an empty field: returns the text of the box (tools dropped from a narrow bar, then the recent commands; may be empty)
    pg.click("#tb-search"); pg.wait_for_selector("#paletta:not([hidden]) #pal-in"); return pg.inner_text("#paletta")
def search_run(pg, label): pg.locator("#pal-l li[role=option]", has_text=label).first.click()      # runs the option of the open Search that holds `label`
