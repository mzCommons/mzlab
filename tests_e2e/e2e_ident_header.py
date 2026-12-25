"""«Identify in library» in the header of the MS² spectrum panel: always there (grey with its reason when no library is installed, a click opens the libraries), the
first library answer next to it as soon as a library is added (best candidate and entropy, no click), the word of the button gives way to its icon in a narrow panel,
and the button belongs to every level from MS² up, never to a survey spectrum. Synthetic file and library; nothing leaves the page."""
# covers: mzlab/web/spettro-ident.js, mzlab/web/azioni-barra.js, mzlab/web/panel-header.js, mzlab/web/libreria.js, mzlab/web/libreria-corpo.js, mzlab/web/banco.js, mzlab/web/ident-specchio.js, mzlab/web/ident-pannello.js
from lib import Run, free_port, ready, sync_playwright, wait_for_js
from lib_hr import load, synth

BTN = ".pnl.spec .hd [data-a=libid]:not([hidden])"
# how many px the controls of the header go past the panel
OVER = "(() => { const e = Math.floor(_ms2.el.getBoundingClientRect().right); return Math.max(...[..._ms2.el.querySelectorAll('.hd button')].filter(b => b.offsetParent).map(b => Math.round(b.getBoundingClientRect().right))) - e; })()"


def open_ms2(page):
    load(page, [synth("ident_header") / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
    page.evaluate("setTab('full')")
    ready(page)
    assert page.evaluate("""async () => {
        const survey = E.panels.find(p => p.type === 'spec' && p.tab === E.tab && p.level === 1);
        const product = E.panels.find(p => p.type === 'spec' && p.tab === E.tab && p.level === 2);
        window._ms1 = survey; window._ms2 = product;
        const scans = await DDA.get(survey.k);
        return DDA.selectMs2(product, scans.sid[0], {zoom:false});
    }""")
    wait_for_js(page, "_ms2._a?.ms2 && _ms2._a?.data[0]?.d.mz.length")
    ready(page)


def no_library(page):
    box = page.locator(BTN)
    box.wait_for(state="visible", timeout=10000)
    wait_for_js(page, "(() => { const b = _ms2.el.querySelector('.hd [data-a=libid]'); return b && b.getAttribute('aria-disabled') === 'true'; })()")
    assert page.evaluate("I18N.t('libid.nolib')") in page.evaluate("_ms2.el.querySelector('.hd [data-a=libid]').title")
    assert page.evaluate("_ms2.el.querySelector('.hd [data-a=libid]').textContent.trim()") == "Identify in library"
    assert page.evaluate("_ms2.el.querySelector('.hd [data-a=libid]').getAttribute('aria-label')").startswith("Identify in library")
    assert not page.evaluate("!!_ms2.el.querySelector('.hd [data-a=libid] .libid-name')"), "no answer without a library"
    assert not page.evaluate("!!_ms1.el.querySelector('.hd [data-a=libid]:not([hidden])')"), "a survey spectrum has no such button"
    box.click(force=True)      # Playwright treats aria-disabled as not enabled; a person can click it
    wait_for_js(page, "document.querySelector('#libdlg') && document.querySelector('#libdlg').open")
    page.evaluate("document.querySelector('#libdlg').close()")


def first_answer(page):
    asked = []
    page.on("request", lambda q: asked.append(q.url) if "contaminanti" in q.url else None)
    page.set_viewport_size({"width": 1440, "height": 900}); page.mouse.move(5, 5); ready(page)      # a pointer on the button would hold its title as an open tooltip
    # a library made of this very spectrum: the best candidate must be it, with an entropy score near 1
    page.evaluate("""async () => {
        const p = _ms2, d = p._a.data[0].d, y = d.y0 || d.y, prec = LIB.queryOf(p).prec;
        const peaks = Array.from(d.mz, (m, i) => [m, y[i]]).filter(q => q[1] > 0);
        const t = `Name: Self hit\\nPrecursorMZ: ${prec * (1 - 1e-8)}\\nIon_mode: Positive\\nPrecursor_type: [M+H]+\\nNum Peaks: ${peaks.length}\\n` +
          peaks.map(q => q[0].toFixed(5) + '\\t' + q[1].toFixed(2)).join('\\n') + '\\n\\n';
        await LIB.call('add', {file: new File([t], 'self.msp')});
    }""")
    wait_for_js(page, "!!_ms2.el.querySelector('.hd [data-a=libid] .libid-name')")
    # the answer is longer than the button was: the header is fitted again and its last control stays inside the panel
    wait_for_js(page, OVER + " <= 0", timeout=5000)
    t = page.evaluate("_ms2.el.querySelector('.hd [data-a=libid]').textContent").strip()
    assert t.startswith("Identify in library") and "Self hit" in t and float(t.split()[-1]) >= 0.99, t
    assert page.evaluate("_ms2.el.querySelector('.hd [data-a=libid]').getAttribute('aria-disabled')") in (None, "false")
    tip = page.evaluate("_ms2.el.querySelector('.hd [data-a=libid]').title")
    assert "Self hit" in tip and "entropy" in tip and "cosine" in tip, tip
    assert not asked, f"the quick answer flags no contaminant and fetches no key file: {asked}"
    page.locator(BTN).click()
    wait_for_js(page, "document.querySelector('#libwhat') && document.querySelector('#libwhat').open")
    page.evaluate("document.querySelector('#libwhat').close()")


def survey_active(page):
    # the search tab with the Full Scan active, or the chromatogram above it: it takes the MS2 spectrum open below
    page.evaluate("BARRA.setTab('idn')")
    for pick in ("_ms1", "E.panels.find(p => p.id === _ms1.link)"):
        page.evaluate(f"setActive({pick})")
        wait_for_js(page, "document.querySelector('#idn-go')?.getAttribute('aria-disabled') === 'false'")
    page.click("#idn-go")      # the precursor of the library is 0.01 ppm below: the row says zero without a minus sign
    wait_for_js(page, "document.querySelector('#idn-res tbody tr')?.innerText.includes('Self hit')")
    row = page.inner_text("#idn-res tbody tr")
    assert "Δ 0.0 ppm" in row, row
    delta = page.evaluate("""async () => { const m = await import(new URL('static/ident-specchio.js', document.baseURI));
        return [[-0.02, 'ppm'], [0.02, 'ppm'], [-1.26, 'ppm'], [-0.00001, 'Da'], [0.0012, 'Da'], [-0.0012, 'Da']].map(a => m.deltaText(...a)); }""")
    assert delta == ["0.0", "0.0", "-1.3", "+0.0000", "+0.0012", "-0.0012"], delta


def filtered_chromatogram(page):
    # one MS2 scan type chosen in the chromatogram: the survey cell itself shows that MS2 spectrum, and the library search has its precursor
    menu = "E.panels.find(p => p.id === _ms1.link).el.querySelector('select[data-a=filt], select.filt') || [...E.panels.find(p => p.id === _ms1.link).el.querySelectorAll('select')].find(s => /MS²/.test(s.textContent) && s.options.length > 2)"
    page.evaluate(f"window._sel = {menu}")
    page.evaluate("(() => { const i = [..._sel.options].findIndex(o => /^MS² /.test(o.textContent.trim())); _sel.selectedIndex = i; _sel.dispatchEvent(new Event('change', {bubbles: true})); })()")
    wait_for_js(page, "_ms1.level === 2 && _ms1._a?.data?.[0]?.d.mz.length && _ms1._prec > 0", timeout=60000)
    assert page.evaluate("LIB.queryOf(_ms1).prec > 0")
    wait_for_js(page, "_ms1.el.querySelector('.hd [data-a=libid]') && !SPIDENT.reason(_ms1)")
    # the search tab takes the active cell, which holds its own MS2 spectrum now, not the other MS2 panel under it
    page.evaluate("setActive(_ms1)")
    assert page.evaluate("_ms1._prec.toFixed(4) !== LIB.queryOf(_ms2).prec.toFixed(4)"), "the two panels must hold different precursors"
    wait_for_js(page, "document.querySelector('.idn')?.innerText.includes(_ms1._prec.toFixed(4)) && document.querySelector('#idn-go')?.getAttribute('aria-disabled') === 'false'")


def narrow(page):
    word = "getComputedStyle(_ms2.el.querySelector('.hd [data-a=libid] .libid-l')).display"
    page.set_viewport_size({"width": 2300, "height": 900})
    wait_for_js(page, f"{word} !== 'none'")      # room: icon and word
    page.set_viewport_size({"width": 1000, "height": 900})
    wait_for_js(page, f"{word} === 'none'")      # no room: the word goes first, the icon stays
    box = page.locator(BTN).bounding_box()
    assert box and box["width"] >= 24 and box["height"] >= 24, box
    assert page.evaluate("_ms2.el.querySelector('.hd [data-a=libid]').getAttribute('aria-label')").startswith("Identify in library")
    page.set_viewport_size({"width": 1500, "height": 900})


def levels(page):
    q = "[1, 2, 3, 4].map(level => SPIDENT.on({type: 'spec', uv: false, level}))"
    assert page.evaluate(q) == [False, True, True, True]
    assert not page.evaluate("SPIDENT.on({type: 'spec', uv: true, level: 2})")
    assert page.evaluate("[2, 3, 4].map(level => AZIONI.get('spec.lib').visible({p: {level, uv: false}}))") == [True, True, True]


run = Run(port=free_port(), wd="/tmp/wd_ident_header")
try:
    with sync_playwright() as pw:
        page = run.page(pw, flow_hidden=True, viewport={"width": 1500, "height": 900})
        open_ms2(page)
        no_library(page)
        print("OK button always there, grey with its reason, click opens the libraries")
        first_answer(page)
        print("OK first answer next to the button as soon as a library exists; the chip opens the candidates")
        survey_active(page)
        print("OK the search takes the open MS2 spectrum when the Full Scan or the chromatogram is active")
        narrow(page)
        print("OK the word gives way to the icon in a narrow panel")
        levels(page)
        print("OK every level from MS2 up, never a survey spectrum")
        filtered_chromatogram(page)
        print("OK the MS2 spectrum of a chromatogram filtered to one scan type has its precursor")
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
finally:
    run.close()
