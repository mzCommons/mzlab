"""Search box (palette, Ctrl/⌘K): a number is matched in Rust against the neutral losses, the adducts and the lab contaminants (the chip says
«compatible», never a verdict); a formula gives its mass and ions; a word gives commands. Keyboard, axe, 400 px, no engine miss."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_ricerca.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:300]))
AXE = axe_path()
RUN = """(sel) => axe.run(document.querySelector(sel) || document, {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}})
  .then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => [v.id, v.impact, v.nodes.length]))"""
r = Run(port=8902, wd="/tmp/wd_ricerca")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 950})
        if AXE: pg.add_script_tag(path=AXE)
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML"), str(EX / "FullScan-30min.mzML")])
        pg.click("#opbtn"); ready(pg)
        def opn():
            pg.evaluate("document.activeElement && document.activeElement.blur()"); pg.keyboard.press("Control+k"); pg.wait_for_selector("#paletta:not([hidden])")
        txt = lambda: pg.inner_text("#paletta")
        def typ(q, want=None):
            pg.fill("#pal-in", q)
            if want: wait_for_js(pg, f"document.querySelector('#pal-l').innerText.includes({want!r})")
        def empty():
            opn(); t = txt(); assert "Try:" not in t and "Enter runs" not in t and "Not in the bar" not in t, t
            ph = pg.get_attribute("#pal-in", "placeholder"); assert all(w in ph.lower() for w in ("number", "formula", "command")) and len(ph) <= 30, ("the placeholder names the three things to type, in a few words", ph)
            assert pg.locator("#pal-l li[role=option]").count() <= 12, "no endless command list"
            pg.keyboard.press("Escape")
        step("empty field: a short list, no «Try» line, no key hint, a short placeholder", empty)
        def number():
            opn(); typ("18", "H2O"); t = txt()
            assert "Neutral loss" in t and "Adduct" in t, t
            assert "Δ" not in t, "low resolution: compatibility only, no decimals"
            assert pg.evaluate("window.MZLAB_LR_MISS || []") == [], pg.evaluate("window.MZLAB_LR_MISS")
        step("18: a neutral loss and an adduct are compatible (LR, no deltas)", number)
        def keys():
            n0 = pg.get_attribute("#pal-in", "aria-activedescendant"); pg.keyboard.press("ArrowDown")
            assert pg.get_attribute("#pal-in", "aria-activedescendant") != n0 and pg.locator("#pal-l [aria-selected=true]").count() == 1
            pg.keyboard.press("ArrowUp"); pg.keyboard.press("Enter"); wait_for_js(pg, "document.querySelector('#paletta').hidden")
            wait_for_js(pg, "(BARRA.curTab === 'addloss' && BARRA.curSub === 'losses')"); assert pg.input_value("#calcin") == "18", "the loss panel opens with the number"; wait_for_js(pg, "document.activeElement.id === 'calcin'"); pg.evaluate("BARRA.close(false)")
        step("↑↓ and Enter open the panel of the first result", keys)
        def cont():
            opn(); typ("63.04", "Contaminant"); pg.locator("#pal-l li[role=option]", has_text="Contaminant").first.click()
            wait_for_js(pg, "BARRA.curTab === 'lists'"); assert pg.input_value("#lst-q") == "63.04", pg.input_value("#lst-q")
            assert not pg.evaluate("[...document.querySelectorAll('dialog')].some(d => d.open)"), "the side panel, never a pop-up"
            pg.evaluate("BARRA.close(false)")
        step("a contaminant hit opens the Lists panel of the side panel with the number", cont)
        def esc():
            opn(); typ("18", "Neutral loss"); pg.keyboard.press("Escape"); wait_for_js(pg, "document.querySelector('#paletta').hidden")
            assert not pg.is_visible("#paletta"), (pg.evaluate("document.activeElement.id||document.activeElement.tagName"), pg.evaluate("document.querySelector('#paletta').hidden"))
        step("Esc closes", esc)
        def formula():
            opn(); typ("C6H12O6", "180"); t = txt(); assert "Formula" in t, t
            typ("C6H12O6+Na", "203"); assert "203" in txt(), txt()
            pg.keyboard.press("Escape")
        step("formula: mass and ions, also with the adduct typed", formula)
        def word():
            opn(); typ("smoothing", "Smoothing"); assert pg.locator("#pal-l li[role=option]").count() >= 1
            typ("calc", "Calculator"); pg.keyboard.press("Escape")
        step("word: the commands", word)
        def typos():
            def top(q, want):
                typ(q, want); assert want in pg.inner_text("#pal-l li[role=option]"), (q, pg.inner_text("#pal-l"))
            opn(); top("smtng", "Smoothing")                # letters in order, not side by side
            top("smothing", "Smoothing")                    # a lost letter
            top("calcualtor", "Calculator")                 # two letters swapped
            top("calc", "Calculator")                       # the exact word still first
            pg.keyboard.press("Escape")
        step("typos: letters in order, a lost letter and a swap find the command; the exact word stays first", typos)
        def jumps():
            opn(); typ("m/z 305.2", "Extract the ion m/z 305.2"); pg.locator("#pal-l li[role=option]", has_text="Extract the ion m/z").first.click()
            wait_for_js(pg, "E.panels.some(q => q.type === 'xic' && q.traces.some(t => Math.abs(t.mz - 305.2) < 0.5))"); pg.evaluate("E.panels.filter(q => q.type === 'xic').forEach(q => closePanel(q))")
            opn(); typ("rt 1.5", "Cursor to RT 1.5 min"); pg.keyboard.press("Enter"); wait_for_js(pg, "E.panels.some(q => q.type === 'chrom' && Math.abs(q.cur - 1.5) < 0.2)")
            opn(); typ("1.5 min", "Cursor to RT 1.5 min"); pg.keyboard.press("Escape")
        step("«m/z 305.2» extracts its XIC, «rt 1.5» and «1.5 min» move the chromatogram cursor", jumps)
        first = lambda: pg.inner_text("#pal-l li[role=option]")
        def words_before_numbers():
            for q, want in (("xic 364", "Extract the ion m/z 364"), ("xic 317.1642", "Extract the ion m/z 317.1642")):
                opn(); typ(q, want); assert want in first(), (q, txt()); pg.keyboard.press("Escape")
            opn(); typ("M+H 363", "neutral mass 363"); assert "364" in first() and "[M+H]" in first(), txt(); pg.keyboard.press("Escape")
        step("«xic 364» extracts that ion and «M+H 363» gives the ion of that neutral mass, as the first row", words_before_numbers)
        def plain_words():
            for q, want in (("help", "Help and about"), ("save", "Save figure or data"), ("compare", "Compare files")):
                opn(); typ(q, want); assert want in first(), (q, txt()); assert not pg.locator("#pal-l li[role=option]").first.get_attribute("aria-disabled") == "true"; pg.keyboard.press("Escape")
            opn(); typ("save", "Study report"); assert "Save panel layout" in txt(); typ("save", "Save figure"); pg.keyboard.press("Enter")
            pg.wait_for_selector("#ctx:not([hidden])"); assert "PNG" in pg.inner_text("#ctx") and "CSV" in pg.inner_text("#ctx"), pg.inner_text("#ctx"); pg.keyboard.press("Escape")
            pg.evaluate("soloFile(E.files[0])"); wait_for_js(pg, "tabFiles().filter(f => f.vis).length === 1")
            opn(); typ("compare", "Compare files"); pg.keyboard.press("Enter"); wait_for_js(pg, "tabFiles().filter(f => f.vis).length === 2")
            opn(); typ("help", "Help and about"); pg.keyboard.press("Enter"); pg.wait_for_selector("#helppop:not([hidden])"); pg.keyboard.press("Escape")
        step("«help», «save» and «compare» give their command first, and Enter runs it", plain_words)
        def xic_formula():
            opn(); typ("C6H12O6", "Extract ions of C6H12O6"); pg.locator("#pal-l li[role=option]", has_text="Extract ions of").first.click()
            wait_for_js(pg, "E.panels.some(q => q.type === 'xic' && q.traces.length >= 2)")
            opn(); typ("C6H12O6+Na", "Extract the ion"); pg.keyboard.press("Escape")
        step("a formula extracts its common adducts in one XIC panel; with an adduct typed, that ion", xic_formula)
        def iso_links():
            opn(); typ("C6H12O6", "Isotopes")
            t = pg.inner_text("#pal-l")
            assert "Look up C6H12O6 in PubChem" in t and "Predict metabolites of C6H12O6" in t, t
            assert pg.locator("#pal-l .pal-iso[aria-label^='Isotope pattern'] svg.pal-sp text.pal-sp-n").count() >= 2
            pg.keyboard.press("Escape")
        step("a formula shows its isotope pattern and the two compound links", iso_links)
        def table_rows():
            pg.evaluate("TABELLA.fromText('row ID,row m/z,row retention time,FullScan-0min.mzML Peak area\\n12,412.2500,1.5,1000\\n13,181.0707,2.0,500')")
            opn(); typ("feature 12", "Feature 12")
            typ("412.2500", "Feature 12"); typ("rt 2", "Feature 13"); typ("C6H12O6", "Feature 13")
            pg.locator("#pal-l li[role=option]", has_text="Feature 13").first.click()
            wait_for_js(pg, "document.querySelector('#paletta').hidden && BARRA.isOpen('stat') && PROFILO.state.text === '181.0707'")
            pg.evaluate("BARRA.close(false)")
        step("a feature table open: its features are found by ID, m/z, RT and by the ion of a formula, and the row opens its time profile", table_rows)
        def axe_ok():
            if not AXE: return
            opn(); typ("18", "Neutral loss"); v = pg.evaluate(RUN, "#paletta"); assert not v, v; pg.keyboard.press("Escape")
        step("axe clean with results", axe_ok)
        def narrow():
            ctx = r.b.new_context(viewport={"width": 400, "height": 800}, locale="en-US", reduced_motion="reduce")
            q = ctx.new_page(); q.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
            q.goto(f"http://127.0.0.1:{r.port}/?telefono=0"); ready(q)
            try:
                stage(q, [EX / "FullScan-0min.mzML"]); q.click("text=Load data"); ready(q)
                q.click("#tb-search"); q.wait_for_selector("#paletta:not([hidden])"); q.fill("#pal-in", "18")
                wait_for_js(q, "document.querySelector('#pal-l').innerText.includes('Adduct')")
                assert q.evaluate("document.documentElement.scrollWidth - document.documentElement.clientWidth") <= 1, "no sideways scroll"
                assert q.evaluate("(()=>{const b=document.querySelector('#paletta .pal-b').getBoundingClientRect();return b.left>=0&&b.right<=innerWidth})()")
            finally:
                ctx.close()
        step("400 px: the box fits", narrow)
        step("no engine miss and no console error", lambda: (lambda m: m == [] or (_ for _ in ()).throw(AssertionError(m)))(pg.evaluate("window.MZLAB_LR_MISS || []")))
finally:
    r.close()
for s in steps: print("  ", s)
print("--- BROWSER ERRORS", len(r.errs))
for e in r.errs: print(e)
bad = [e for e in r.errs if "escape its sandboxing" not in str(e)]   # Ketcher iframe, known
sys.exit(1 if any(s[1] != "ok" for s in steps) or bad else 0)
