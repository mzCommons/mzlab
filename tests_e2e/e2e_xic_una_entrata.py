"""One entry for «Extract ion (XIC)»: with no chart, with only a spectrum, with only a map and with a chromatogram open, exactly one visible control opens
the XIC dialog (the XIC button of the panel bar, its hint state, or on a spectrum the clicked-ion button), the work-area bar has no «+ XIC», key X works
anywhere in the Data view and the Search command runs the same action. Synthetic low-resolution file only."""
# covers: mzlab/web/pbar.js, mzlab/web/azioni-barra.js, mzlab/web/eventi.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import pathlib
step = steps = Steps()
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds, numpy as np
D = pathlib.Path(__file__).resolve().parent / "shots" / "xic_una_entrata_tmp"; D.mkdir(parents=True, exist_ok=True)
F = D / "FS_A-t0.mzML"
if not F.exists(): ds.full_scan(F, 0.0, np.random.default_rng(5))
# the visible controls of the bar that open the XIC dialog: the XIC button of a chart, the hint button, the clicked-ion button of a spectrum
CONTROLS = '#pbar [data-a="xic"], #pbar .pbxic, #pbar [data-a="xicb"]'
r = Run(port=8872, wd="/tmp/wd_xicone")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 1000})
        stage(pg, [F]); open_first(pg); ready(pg)
        visible = lambda: pg.evaluate("sel => [...document.querySelectorAll(sel)].filter(b => b.offsetParent && !b.hidden).length", CONTROLS)
        def closed(): wait_for_js(pg, "!document.querySelector('#xicdlg').open")
        def opens(fn):
            fn(); wait_for_js(pg, "document.querySelector('#xicdlg').open"); pg.keyboard.press("Escape"); closed()
        def only(kind):
            # each panel closed with its own X: «Close all» goes to the landing, where the panel bar (and its hint) is not shown
            pg.evaluate("[...E.panels].forEach(q => closePanel(q))"); frames(pg, 3)
            if kind: pg.evaluate("k => reveal(addPanel(k, { tab: 'full', k: 0 }))", kind); ready(pg); frames(pg, 4)
            else: frames(pg, 3)
            assert not pg.locator("#np-xic").count(), "#np-xic is still in the page"
            assert visible() == 1, (kind, visible())
        def none():
            only(None); opens(lambda: pg.click(".pbxic"))
        step("no chart: the hint of the panel bar holds the one button and it opens the dialog", none)
        def spec():
            only("spec"); assert pg.locator('#pbar [data-a="xicb"]').is_visible()
            opens(lambda: (pg.evaluate("document.activeElement.blur()"), pg.keyboard.press("x")))
        step("only a spectrum: the clicked-ion button is the one control, key X opens the dialog", spec)
        def mp():
            only("map"); opens(lambda: pg.click('#pbar [data-a="xic"]'))
        step("only a map: the Extract XIC button opens the dialog", mp)
        def chrom():
            only("chrom"); opens(lambda: pg.click('#pbar [data-a="xic"]'))
            # the pointer is on the button after the click: tooltip.js then keeps the words of `title` in data-tip
            ti = pg.evaluate("""(() => { const b = document.querySelector('#pbar [data-a="xic"]'); return b.getAttribute('title') || b.dataset.tip; })()""")
            assert ti == pg.evaluate("I18N.t('ctx.chrom.xic')"), ti
        step("a chromatogram: the Extract XIC button opens the dialog, its tooltip is the one name", chrom)
        def keys():
            only(None); opens(lambda: (pg.evaluate("document.activeElement.blur()"), pg.keyboard.press("x")))
        step("key X opens the dialog with no chart in the Data view", keys)
        def search():
            only(None); opens(lambda: pg.evaluate("AZIONI.run('data.xic', { view: 'data', p: null })"))
            t = pg.evaluate("document.querySelector('#xicdlg-t').textContent"); assert t == pg.evaluate("I18N.t('cmd.xic.name')") == pg.evaluate("I18N.t('ctx.chrom.xic')"), t
        step("the action and the Search command share the name of the dialog title", search)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
