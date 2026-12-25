"""Two DDA files on screen: a scan chosen in a list of one file is opened from that file, also when the Full Scan shows the other one or the file is not ticked.
The scan numbers of two files are alike, so a wrong file gives a scan, not an error. Invented data (tools/dati_sintetici.py)."""
# covers: mzlab/web/lista-file.js, mzlab/web/lista-file-menu.js, mzlab/web/dda-marcatori.js, mzlab/web/dda.js, mzlab/web/msn-elenco.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load, hr_variants
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " ".join(str(e).split())[:400]))
D = synth("ddatwo"); A, B = "HR_DDA-Exploris-t30.mzML", "HR_DDA-Fusion-t30.mzML"
r = Run(port=9296, wd="/tmp/wd_dda_two")
FULL = "n => E.files.find(f => f.file === n + '#MS1').k"
SEEN = "() => { const s1 = E.panels.find(q => q.type === 'spec' && q.duo != null), s2 = E.panels.find(q => q.id === s1.duo), of = q => q._a && q._a.data ? q._a.data[0].f.file.split('#')[0] : null; return [of(s1), of(s2), s2.sid]; }"
def until(pg, want):
    t0 = time.time(); got = pg.evaluate(SEEN)
    while got != want and time.time() - t0 < 15: frames(pg); got = pg.evaluate(SEEN)
    assert got == want, f"{got}, expected {want}"
def full_on(pg, name):
    pg.evaluate("k => { const s = E.panels.find(q => q.type === 'spec' && q.duo != null); s.k = k; ctl(s); draw(s); }", pg.evaluate(FULL, name)); ready(pg)      # the file chosen in the header of the Full Scan
    assert pg.evaluate(SEEN)[0] == name
try:
    with sync_playwright() as p:
        pg = r.page(p); load(pg, [D / A, D / B], 6000, 2)
        pg.evaluate("setVisOf(E.files, true)"); wait_for_js(pg, "E.panels.some(q => q.type === 'spec' && q.duo != null && q._a)", 60000); ready(pg)
        def alone():
            # each file shown alone fills the MS2 panel by itself, as the first one does: the scan of its tallest ion fragmented nearby
            for name in (A, B, A):
                pg.evaluate("n => soloFile(E.files.find(f => f.file === n + '#MS1'))", name); ready(pg)
                try: wait_for_js(pg, f"(n => {{ const [a, b, sid] = ({SEEN})(); return a === n && b === n && sid != null; }})('{name}')", 15000)
                except Exception: raise AssertionError(f"{name}: {pg.evaluate(SEEN)}")
        step("a file shown alone opens an MS2 of its own", alone)
        def whole():
            # both parts of a file are shown or hidden together, by the arrows of the bar and by the chooser of a graph header. Of two files on screen only one, the last ticked, keeps its MS2 part (esperimenti.js `unici`)
            vis = "E.files.filter(f => f.vis).map(f => f.file)"; both = lambda *n: [x + part for x in n for part in ("#MS1", "#MS2")]
            pg.evaluate("n => soloFile(E.files.find(f => f.file === n + '#MS1'))", A); ready(pg); assert pg.evaluate(vis) == both(A)
            for button, name in (("#fnext", B), ("#fprev", A)): pg.click(button); ready(pg); assert pg.evaluate(vis) == both(name), (button, pg.evaluate(vis))
            pg.evaluate("fileMenu(E.panels[0].el.querySelector('.hd button'))"); names = pg.locator("#fpop .fn"); boxes = pg.locator("#fpop input"); assert names.count() == 2
            for act, want in ((lambda: names.nth(1).click(), both(B)), (lambda: boxes.nth(0).check(), both(A) + [B + "#MS1"]), (lambda: boxes.nth(1).uncheck(), both(A)),
                              (lambda: pg.click("#fpop [data-all='0']"), []), (lambda: pg.click("#fpop [data-all='1']"), both(A) + [B + "#MS1"])):
                act(); ready(pg); assert pg.evaluate(vis) == want, (pg.evaluate(vis), want)
            pg.keyboard.press("Escape"); pg.evaluate("setVisOf(E.files, true)"); ready(pg)
        step("the two parts of a file are shown and hidden together", whole)
        def precursors():
            full_on(pg, B); pg.evaluate("DDA.openList()"); wait_for_js(pg, "!!document.querySelector('#ddatb tr[data-r]')")
            named = pg.evaluate("n => document.querySelector('#bigdlg').innerText.includes(n.replace('.mzML', ''))", A)
            sid = pg.evaluate("""async n => { const D = await DDA.get(E.files.find(f => f.file === n + '#MS1').k), m = parseFloat(document.querySelector('#ddatb tr[data-r]').cells[0].textContent); return D.sid.filter((_, i) => D.prec[i] != null && Math.abs(D.prec[i] - m) < 0.01); }""", A)
            pg.click("#ddatb tr[data-r]"); ready(pg); got = pg.evaluate(SEEN); assert got[:2] == [A, A] and got[2] in sid, (got, sid)
            assert named, "the list does not name its file"
        step("a row of the precursor list opens the scan of the file of the list", precursors)
        def hidden():
            full_on(pg, B); q = pg.evaluate("""async n => { const f = E.files.find(f => f.file === n + '#MS1'), D = await DDA.get(f.k), i = D.prec.findIndex(m => m != null); return [f.k, D.prec[i], D.rt[i], D.sid[i]]; }""", A)
            pg.evaluate("n => setVisOf(E.files.filter(f => f.file.startsWith(n)), false)", A); ready(pg); assert pg.evaluate(SEEN)[0] == B
            pg.evaluate("([k, m, t]) => DDA.openEntry(E.files[k], m, [t - 0.001, t + 0.001])", q[:3]); ready(pg); until(pg, [A, A, q[3]])
            assert pg.evaluate("n => E.files.find(f => f.file === n + '#MS1').vis", A), "the file of the scan is not ticked"
        step("an entry of the inclusion list opens the scan of its file, ticked again when it was not", hidden)
        def after():
            # the shown file unticked, then the other one ticked: both spectra move to it, the MS2 with a scan of its own
            pg.evaluate("n => setVisOf(E.files.filter(f => f.file.startsWith(n)), false)", B); ready(pg)
            for off, on in ((A, B), (B, A)):
                for name, tick in ((off, False), (on, True)): pg.evaluate("([n, on]) => setVisOf(E.files.filter(f => f.file.startsWith(n)), on)", [name, tick]); ready(pg)
                assert pg.evaluate("E.panels.filter(q => q.type === 'spec').length") == 2, pg.evaluate("E.panels.map(q => q.type)")
                wait_for_js(pg, f"(n => {{ const [a, b, sid] = ({SEEN})(); return a === n && b === n && sid != null; }})('{on}')", 15000)
        step("the spectra of a file open after the shown one is unticked", after)
        def without():
            # a file with Full Scans only: the MS2 panel goes on waiting, and comes back with a file that has one
            C = Path(hr_variants(D / A, D)[0]); pg.set_input_files("#pick", str(C)); wait_for_js(pg, f"E.files.some(f => f.file === {C.name!r})"); ready(pg)
            show = "([n, on]) => setVisOf(E.files.filter(f => f.file.startsWith(n)), on)"
            for n in (A, B, C.name): pg.evaluate(show, [n, n == A]); ready(pg)
            pg.evaluate(show, [A, False]); ready(pg); pg.evaluate(show, [C.name, True]); ready(pg)
            assert pg.evaluate("E.panels.filter(q => q.type === 'spec').map(q => E.files[q.k].file)") == [C.name], "only the Full Scan spectrum, on the shown file"
            pg.evaluate(show, [C.name, False]); ready(pg); pg.evaluate(show, [A, True]); ready(pg)
            wait_for_js(pg, f"(n => {{ const [a, b, sid] = ({SEEN})(); return a === n && b === n && sid != null; }})('{A}')", 15000)
        step("a file without MS2 opens its spectrum alone", without)
finally: r.close()
r.report(); print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
