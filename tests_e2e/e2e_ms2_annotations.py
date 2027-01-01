"""MS² right-click groups reuse the library, formula, ruler and export commands."""
# covers: mzlab/web/spettro.js, mzlab/web/panel-menu.js, mzlab/web/picchi.js, mzlab/web/ms2-annotations.js
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import load, synth

r = Run(port=free_port(), wd="/tmp/wd_ms2_annotations")
try:
    with sync_playwright() as p:
        pg = r.page(p, flow_hidden=True, touch=True, viewport={"width": 1440, "height": 900})
        load(pg, [synth("ms2_annotations") / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        pg.evaluate("setTab('full')")
        ready(pg)
        pg.evaluate("""async () => {
          await loadScript('panel-menu.js');
          const ms1 = E.panels.find(p => p.type === 'spec' && p.level === 1);
          const d = await DDA.get(ms1.k);
          window._product = E.panels.find(p => p.type === 'spec' && p.level === 2);
          await DDA.selectMs2(_product, d.sid[0]);
        }""")
        wait_for_js(pg, "window.MENUSUB && _product._a?.ms2 && _product._a.data[0].d.mz.length")
        pg.evaluate("""() => {
          window._spectrumMenu = (level=2, has=true, index=0) => {
            const p = level === 2 ? _product : E.panels.find(p => p.type === 'spec' && p.level === 1);
            const a = p._a, m = has ? a.data[0].d.mz[index] : null;
            const lab = has ? m.toFixed(mzd(p, level)) : '…';
            const e = {clientX:80, clientY:60, preventDefault(){}};
            const entries = AZIONI.forContext({view:'spec', p, a, has, m, lab, e, px:80, py:60, pol:1});
            menu(e, entries);
            return [...document.querySelectorAll('#ctx > [data-azione]')].map(x => x.dataset.azione);
          };
        }""")

        def item(key):
            return pg.locator(f'#ctx [data-azione="{key}"]')

        def enter(key):
            row = item(key)
            row.focus()
            pg.keyboard.press("ArrowRight")
            assert row.get_attribute("aria-expanded") == "true"

        ids = pg.evaluate("_spectrumMenu(1)")
        assert "menu.ms2Formulas" not in ids and "menu.ms2Losses" not in ids, ids
        ids = pg.evaluate("_spectrumMenu(2, false)")
        assert "menu.ms2Losses" in ids, ids
        ids = pg.evaluate("_spectrumMenu()")
        assert ids[:3] == ["spec.lib", "menu.ms2Formulas", "menu.ms2Losses"], ids
        assert "panel.dl" in ids and len(ids) <= 12
        assert item("spec.lib").inner_text() == pg.evaluate("I18N.t('ctx.libWhat')")
        assert item("spec.lib").evaluate("""e => {
          const ref = document.createElement('span');
          ref.innerHTML = AZIONI_ICONE.svg(AZIONI.get('spec.lib').iconKey);
          return e.querySelector('.ic svg').isEqualNode(ref.firstElementChild);
        }""")
        print("MS² grouped menu, library action and unchanged MS¹ menu OK")
        enter("menu.ms2Formulas")
        assert item("spec.generate").is_visible() and item("spec.iso").is_visible()
        pg.keyboard.press("Escape")
        assert item("menu.ms2Formulas").evaluate("e => document.activeElement === e")
        enter("menu.more")
        assert item("spec.copy").is_visible() and item("spec.xic").get_attribute("data-key") == "X"
        pg.keyboard.press("ArrowLeft")
        enter("menu.ms2Losses")
        assert " ".join(item("spec.measure").inner_text().split()).startswith("Measure from m/z ")
        item("spec.measure").focus()
        pg.keyboard.press("Enter")
        wait_for_js(pg, "_product.meas?.ref === _product._a.data[0].d.mz[0]")
        pg.evaluate("measClick(_product, _product._a.data[0].d.mz[1])")
        ready(pg)
        print("Keyboard navigation and picked peak reference OK")
        pg.set_viewport_size({"width": 1024, "height": 768})
        pg.evaluate("_spectrumMenu()")
        enter("menu.ms2Losses")
        labels = item("spec.measure").all_inner_texts()
        assert labels[0].startswith("Measure from") and "neutral losses" in labels[1] and labels[-1] == "Remove measurements", labels  # the loss charge rows (z = 1, 2, 3, unknown) sit between them
        pg.keyboard.press("Escape")
        assert item("panel.dl").inner_text() == "Export…"
        item("panel.dl").click()
        wait_for_js(pg, "!document.querySelector('#ctx').hidden && /mgf/i.test(document.querySelector('#ctx').innerText)")
        print("Measurement lookup and Export menu OK")
        pg.keyboard.press("Escape")
        # Invented centroids match the engine fixture. Keep the actual page route and worker.
        pg.evaluate("""async () => {
          const real = post;
          window._queries = [];
          window.post = async (path, body, raw) => {
            if (path !== "api/ms2annot") return real(path, body, raw);
            _queries.push(body);
            const result = await real(path, body);
            if (window._hold) await new Promise(resolve => { window._resume = resolve; });
            return result;
          };
          DDA.scanData = async p => {
            const mz = [77.0386, 91.5, 103.0542, 120.0808, 120.081, 149.0597, 166.0863];
            const y = [25, 8, 300, 1000, 100, 40, 100];
            p._scan = { sid:p.sid, prec:166.0863, mz, y };
            return { mz, y, scans:1, scan:p._scan, sid:p.sid };
          };
          _product.meas = null;
          _product.thr = 0;
          _product.zoom = null;
          _product.el.dataset.testProduct = "";
          await draw(_product);
        }""")
        wait_for_js(pg, "_product._a.ms2 && _product._tok === _product._a.figureToken")
        form = pg.locator("#ms2-setup")
        # The dialog starts from the analyzer of the file: TOF takes the product-ion tolerance of the engine, an unknown one 5 ppm.
        pg.evaluate("() => { const s = _product._a.ms2; window._was = [s.res, s.file.prof2]; s.res = 'hr'; }")
        for an, tol in [("TOFMS", "10"), ("?", "5")]:
            pg.evaluate("an => { _product._a.ms2.file.prof2 = { hr: true, an, dec: 4, tol: 10, unit: 'ppm' }; }", an)
            pg.evaluate("_spectrumMenu()")
            enter("menu.ms2Formulas")
            pg.keyboard.press("Enter")
            assert form.locator("[name=tol]").input_value() == tol, an
            form.locator("[data-cancel]").click()
            wait_for_js(pg, "!document.querySelector('#ms2-setup')")
        pg.evaluate("() => { const s = _product._a.ms2; [s.res, s.file.prof2] = _was; }")
        pg.evaluate("_spectrumMenu()")
        enter("menu.ms2Formulas")
        pg.keyboard.press("Enter")
        form.locator("[name=formula]").fill("C9H11NO2")
        form.locator("[name=adduct]").fill("[M+H]+")
        form.locator("[name=minrel]").fill("1")
        form.locator("[type=submit]").tap()
        wait_for_js(pg, "_product._a.lbls.some(l => l.formula === subText('C8H10N'))")
        assert pg.evaluate("_queries.length === 1 && _queries[0].peaks[3][1] === 1000")
        assert pg.evaluate("_product._a.ms2.result.peaks[1].status === 'noise'")
        assert not pg.evaluate("_product._a.lbls.some(l => l.m === 120.081)")
        header = pg.locator("[data-test-product] [data-ms2-setup]")
        assert pg.evaluate("subText('C9H11NO2')") in header.inner_text()
        header.tap()
        form.locator("[data-view]").tap()
        assert "C8H10N" in pg.locator("#tdati tbody").inner_text()
        pg.keyboard.press("Escape")
        pg.keyboard.press("Escape")
        for width, height in [(820, 1180), (1280, 800), (1440, 900)]:
            pg.set_viewport_size({"width": width, "height": height})
            pg.evaluate("async () => { _product.zoom = [90, 160]; await draw(_product); }")
            assert pg.evaluate("""() => {
              const labels = _product._a.lbls.filter(l => l.m != null).sort((a,b) => a.x-b.x);
              return labels.length && labels.every((l,i) => !i || labels[i-1].x + labels[i-1].w <= l.x);
            }""")
        assert pg.evaluate("_queries.length === 1")
        print("MS² worker, candidates, collision priority and cached redraws OK")
        # the box of a peak: theoretical m/z, RDB and delta in the unit of the tolerance; a peak without a formula says so
        pg.evaluate("_product.zoom = null")
        box = pg.evaluate("""async () => { await draw(_product); const f = _product._a.data[0].f, one = m => PEAKINFO.extra(_product, { m, y: 1, y0: 1, f }); return [one(120.0808), one(77.0386), one(91.5)]; }""")
        assert "Theoretical m/z 120.08" in box[0] and "RDB " in box[0] and "Δ " in box[0] and ("mDa" in box[0] or "ppm" in box[0]), box[0]
        assert "No formula within the tolerance" in box[2], box[2]
        print("Peak box with theoretical m/z, RDB and delta OK")

        pg.evaluate("_spectrumMenu(2, true, 1)")
        enter("menu.ms2Losses")
        assert item("spec.ms2Losses").nth(1).get_attribute("aria-disabled") == "true"
        pg.keyboard.press("Enter")
        wait_for_js(pg, "_product._a.lbls.some(l => l.formula === subText('−CH2O2'))")
        pg.evaluate("_spectrumMenu(2, true, 3)")
        enter("menu.ms2Losses")
        pg.keyboard.press("ArrowDown")
        pg.keyboard.press("Enter")
        wait_for_js(pg, "_product._a.ms2.result?.ref.index === 3 && _product.leg.textContent.includes('From m/z 120')")
        assert pg.evaluate("_queries.length === 2 && _queries[1].ref.index === 3")
        header.click()
        form.locator("[name=tol]").fill("7")
        form.locator("[type=submit]").click()
        wait_for_js(pg, "_queries.length === 3 && !_product._a.ms2.pending")
        assert pg.evaluate("_queries[2].tol === 7 && _queries[2].ref.index === 3")
        wait_for_js(pg, "_product._a.ms2.losses && _product._a.ms2.result?.ref.index === 3 && _product.leg.textContent.includes('From m/z 120')")
        pg.evaluate("window._hold = true")
        header.click()
        form.locator("[name=tol]").fill("8")
        form.locator("[type=submit]").click()
        wait_for_js(pg, "!!window._resume")
        pg.evaluate("""async () => {
          _product.sid = -123;
          await draw(_product);
          window._resume();
        }""")
        frames(pg)
        assert not pg.evaluate("_product._a.ms2.result || _product._a.lbls.some(l => l.formula)")
        assert "From m/z" not in header.inner_text()
        print("MS² charge-aware losses, picked reference and delayed scan response OK")
finally:
    r.close()
r.report()
