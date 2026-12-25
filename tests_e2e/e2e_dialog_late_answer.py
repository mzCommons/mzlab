"""The windows that share one dialog (Method, MSn tree, Compatible formulas): the answer for a file or an ion that is no longer asked for is dropped, and a refusal of the engine
is said with its own message, not read as data. Invented data (tools/dati_sintetici.py)."""
# covers: mzlab/web/metodo-finestra.js, mzlab/web/composizione.js, mzlab/web/browser.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " ".join(str(e).split())[:400]))
D = synth("dlglate"); A, B = "HR_DDA-Exploris-t30.mzML", "HR_DDA-Fusion-t30.mzML"
# __hold(text): the next requests with `text` in their address wait for __go(); __left: how many still wait or are being answered
HOLD = """(() => { const real = window.fetch; let what = null, go = () => {}, gate = null; window.__left = 0; window.__held = 0;
  window.__hold = w => { what = w; window.__held = 0; gate = new Promise(ok => { go = ok; }); }; window.__go = () => { what = null; go(); };
  window.fetch = async (u, o) => { const s = String(u && u.url || u); if (what === null || !s.includes(what)) return real(u, o);
    window.__left++; window.__held++; try { await gate; return await real(u, o); } finally { setTimeout(() => { window.__left--; }, 0); } }; })()"""
BODY = "() => document.querySelector('#bigbody').innerText.replace(/\\s+/g, ' ')"
K = "n => E.files.find(f => f.file.startsWith(n)).k"
def let_go(pg):
    assert pg.evaluate("__held") > 0, "no request was held: the case is not tested"
    pg.evaluate("__go()"); wait_for_js(pg, "__left === 0"); ready(pg); hold(pg, 300)
def shut(pg): pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#bigdlg').open")
r = Run(port=9298, wd="/tmp/wd_dlg_late")
try:
    with sync_playwright() as p:
        pg = r.page(p); load(pg, [D / A, D / B], 6000, 2); pg.evaluate("setVisOf(E.files, true)"); ready(pg); pg.evaluate(HOLD)
        a, b = pg.evaluate(K, A), pg.evaluate(K, B); la, lb = A.replace(".mzML", ""), B.replace(".mzML", "")
        ask = "k => { E.cur = k; showMethod(); }"
        def method():
            pg.evaluate("k => __hold('method?k=' + k)", a); pg.evaluate(ask, a); wait_for_js(pg, "__held > 0"); shut(pg)
            pg.evaluate(ask, b); wait_for_js(pg, f"document.querySelector('#bigbody').innerText.includes('{lb}')"); let_go(pg)
            got = pg.evaluate(BODY); assert lb in got and la not in got, got[:200]; shut(pg)
        step("Method of a second file: the late answer of the first does not replace it", method)
        def other():
            pg.evaluate("k => __hold('method?k=' + k)", a); pg.evaluate(ask, a); wait_for_js(pg, "__held > 0"); shut(pg)
            pg.evaluate("DDA.openList()"); wait_for_js(pg, "!!document.querySelector('#ddatb tr[data-r]')"); let_go(pg)
            assert pg.evaluate("!!document.querySelector('#ddatb tr[data-r]')"), pg.evaluate(BODY)[:200]; shut(pg)
        step("another window opened meanwhile keeps its contents", other)
        def refused():
            pg.evaluate("k => COMP.tree(k, 'C6H6')", a); pg.click("#mt-go"); wait_for_js(pg, "!!document.querySelector('#mt-out .fail')")
            got = pg.evaluate("document.querySelector('#mt-out').innerText"); want = pg.evaluate("I18N.t('err.tree.needStages')"); assert got.strip() == want.strip(), got; shut(pg)
        step("MSn tree of a file with MS2 only: the message of the engine", refused)
        def formulas():
            count = "() => { const o = document.querySelector('#cmp-out'); return o && o.querySelector('tr[data-i]') ? o.innerText : ''; }"
            seen = []
            for mz in (152.0706, 195.0877):
                pg.evaluate("mz => COMP.open({ mz, polarity: 'positive' })", mz); wait_for_js(pg, f"({count})() !== ''"); seen.append(pg.evaluate(count)); shut(pg)
            assert seen[0] != seen[1], "the two ions give the same list: the case is not tested"
            pg.evaluate("__hold('composition?mz=152')"); pg.evaluate("COMP.open({ mz: 152.0706, polarity: 'positive' })"); wait_for_js(pg, "__held > 0"); shut(pg)
            pg.evaluate("COMP.open({ mz: 195.0877, polarity: 'positive' })"); wait_for_js(pg, f"({count})() !== ''"); let_go(pg)
            assert pg.evaluate(count) == seen[1], "the formulas of the other ion are shown"; shut(pg)
        step("Compatible formulas: the late answer of the other ion is dropped", formulas)
finally: r.close()
r.report(); print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
