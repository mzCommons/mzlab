"""«Identify in library» in the header of the MS² spectrum panel: always there (grey with its reason when no library is installed, a click opens the libraries), the
first library answer next to it as soon as a library is added (best candidate and entropy, no click), the word of the button gives way to its icon in a narrow panel,
and the button belongs to every level from MS² up, never to a survey spectrum. Synthetic file and library; nothing leaves the page."""
# covers: mzlab/web/spettro-ident.js, mzlab/web/azioni-barra.js, mzlab/web/panel-header.js, mzlab/web/libreria.js, mzlab/web/libreria-corpo.js
from lib import Run, free_port, ready, sync_playwright, wait_for_js
from lib_hr import load, synth

BTN, CHIP = ".pnl.spec .hd [data-a=libid]:not([hidden])", ".pnl.spec .hd [data-a=libidh]:not([hidden])"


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
    assert page.evaluate("_ms2.el.querySelector('.hd [data-a=libid]').title") == page.evaluate("I18N.t('libid.nolib')")
    assert page.evaluate("_ms2.el.querySelector('.hd [data-a=libid]').textContent.trim()") == "Identify in library"
    assert page.evaluate("_ms2.el.querySelector('.hd [data-a=libid]').getAttribute('aria-label')") == "Identify in library"
    assert page.evaluate("_ms2.el.querySelector('.hd [data-a=libidh]').hidden"), "no answer without a library"
    assert not page.evaluate("!!_ms1.el.querySelector('.hd [data-a=libid]:not([hidden])')"), "a survey spectrum has no such button"
    box.click(force=True)      # Playwright treats aria-disabled as not enabled; a person can click it
    wait_for_js(page, "document.querySelector('#libdlg') && document.querySelector('#libdlg').open")
    page.evaluate("document.querySelector('#libdlg').close()")


def first_answer(page):
    asked = []
    page.on("request", lambda q: asked.append(q.url) if "contaminanti" in q.url else None)
    # a library made of this very spectrum: the best candidate must be it, with an entropy score near 1
    page.evaluate("""async () => {
        const p = _ms2, d = p._a.data[0].d, y = d.y0 || d.y, prec = LIB.queryOf(p).prec;
        const peaks = Array.from(d.mz, (m, i) => [m, y[i]]).filter(q => q[1] > 0);
        const t = `Name: Self hit\\nPrecursorMZ: ${prec}\\nIon_mode: Positive\\nPrecursor_type: [M+H]+\\nNum Peaks: ${peaks.length}\\n` +
          peaks.map(q => q[0].toFixed(5) + '\\t' + q[1].toFixed(2)).join('\\n') + '\\n\\n';
        await LIB.call('add', {file: new File([t], 'self.msp')});
    }""")
    wait_for_js(page, "(() => { const c = _ms2.el.querySelector('.hd [data-a=libidh]'); return c && !c.hidden; })()")
    t = page.evaluate("_ms2.el.querySelector('.hd [data-a=libidh]').textContent")
    assert t.startswith("Self hit") and float(t.split()[-1]) >= 0.99, t
    assert page.evaluate("_ms2.el.querySelector('.hd [data-a=libid]').getAttribute('aria-disabled')") in (None, "false")
    tip = page.evaluate("_ms2.el.querySelector('.hd [data-a=libidh]').title")
    assert "Self hit" in tip and "entropy" in tip and "cosine" in tip, tip
    assert not asked, f"the quick answer flags no contaminant and fetches no key file: {asked}"
    page.locator(CHIP).click()
    wait_for_js(page, "document.querySelector('#libwhat') && document.querySelector('#libwhat').open")
    page.evaluate("document.querySelector('#libwhat').close()")


def narrow(page):
    word = "getComputedStyle(_ms2.el.querySelector('.hd [data-a=libid] .libid-l')).display"
    page.set_viewport_size({"width": 2300, "height": 900})
    wait_for_js(page, f"{word} !== 'none'")      # room: icon and word
    page.set_viewport_size({"width": 1000, "height": 900})
    wait_for_js(page, f"{word} === 'none'")      # no room: the word goes first, the icon stays
    box = page.locator(BTN).bounding_box()
    assert box and box["width"] >= 24 and box["height"] >= 24, box
    assert page.evaluate("_ms2.el.querySelector('.hd [data-a=libid]').getAttribute('aria-label')") == "Identify in library"
    page.set_viewport_size({"width": 1500, "height": 900})


def levels(page):
    a = "AZIONI.get('panel.libid')"
    assert page.evaluate(f"[1, 2, 3, 4].map(level => !!{a}.available({{p: {{level, uv: false}}}}))") == [False, True, True, True]
    assert not page.evaluate(f"{a}.available({{p: {{level: 2, uv: true}}}})")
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
        narrow(page)
        print("OK the word gives way to the icon in a narrow panel")
        levels(page)
        print("OK every level from MS2 up, never a survey spectrum")
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
finally:
    run.close()
