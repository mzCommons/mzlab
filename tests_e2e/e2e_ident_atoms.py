"""Libraries tab, atoms behind the matched peaks (LIB-FRAG-ATOMS): one button per matched peak under the structure of the chosen candidate; it rings the atoms of the piece the
engine gives (`frag-atoms/1`), steps through the other pieces, and an analog also shows where the change may sit. The mirror does the same under the pointer. At unit
resolution a line says why there is nothing. The level and the table never change. A known molecule with exact masses computed from its formula; synthetic library."""
# covers: mzlab/web/ident-atoms, mzlab/web/ident-assign, mzlab/web/rust-msngrafo
import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_ident_atoms.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).replace("\n", " | ")[:400]))
D = synth("identatoms")
r = Run(port=8967, wd="/tmp/wd_identatoms")
SHOTS = os.environ.get("MZLAB_ATOMS_SHOTS")
SMI, PREC = "CC(=O)NCCc1ccc(O)cc1", 180.10191
AMINE, AMIDE, VINYL, KETENE = 138.09134, 60.04439, 121.06479, 43.01784        # C8H12NO+, C2H6NO+, C8H9O+ and C2H3O+: the two sides of the chain, each also without ammonia
O = 15.99491
LIBP = [(KETENE, 40.0), (AMIDE, 45.0), (95.3000, 20.0), (VINYL, 100.0), (AMINE, 70.0)]
msp = (f"Name: Parent\nPrecursorMZ: {PREC}\nIon_mode: Positive\nPrecursor_type: [M+H]+\nSMILES: {SMI}\nFormula: C10H13NO2\nNum Peaks: {len(LIBP)}\n"
       + "\n".join(f"{m:.5f}\t{i:.1f}" for m, i in LIBP) + "\n\n")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        pg.evaluate("BARRA.setTab('idn')"); pg.wait_for_selector("#idn-go", timeout=15000)
        pg.evaluate("(async t => { await LIB.call('add', {file: new File([t], 'parent.msp')}) })(%s)" % json.dumps(msp))
        def search(peaks, prec, hr=True, mode="exact"):
            prof = {"hr": True, "v": 10, "unit": "ppm"} if hr else {"hr": False, "v": 0.5, "unit": "Da"}
            pg.evaluate("([peaks, prec, prof]) => { LIB.queryOf = () => ({peaks, prec, pol: 1, prof, f: E.files[E.cur], rt: 5.25}); }", [peaks, prec, prof])
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"); pg.wait_for_selector("#hri-body #idn-go", timeout=15000); frames(pg, 3)
            m = pg.locator(f'[data-mode="{mode}"]')
            if m.get_attribute("aria-pressed") != "true": m.click()
            pg.click("#idn-go"); wait_for_js(pg, "document.querySelector('#idn-res').getAttribute('aria-busy') === 'false' && !!document.querySelector('#idn-atoms')?.textContent", 20000)
        ringed = lambda: sorted(int(x) for x in pg.locator("#idn-mol .idn-hl").evaluate_all("e => e.map(x => x.dataset.atom)"))
        say = lambda: pg.inner_text("#idn-atoms-say")
        btn = lambda mz: pg.locator("#idn-atoms [data-pk]", has_text=mz)
        level = lambda: (pg.input_value("#idn-lvl") if pg.locator("#idn-lvl").count() else "", pg.inner_text("#idn-res table"))
        def exact():
            search(LIBP, PREC); pg.wait_for_selector("#idn-atoms [data-pk]", timeout=20000); before = level()
            assert pg.locator("#idn-atoms [data-pk]").count() == 5 and "4 of 5 explained" in pg.inner_text("#idn-atoms"), pg.inner_text("#idn-atoms")
            assert ringed() == [], "nothing is marked until a peak is chosen"
            btn("60.0444").click(); assert ringed() == [0, 1, 2, 3] and "C2H5NO" in say(), (ringed(), say())
            btn("138.0913").focus(); pg.keyboard.press("Enter"); assert ringed() == list(range(3, 13)), ringed()
            assert btn("138.0913").get_attribute("aria-pressed") == "true" and btn("60.0444").get_attribute("aria-pressed") == "false"
            if SHOTS: os.makedirs(SHOTS, exist_ok=True); pg.locator("#idn-atoms").scroll_into_view_if_needed(); pg.screenshot(path=f"{SHOTS}/atoms-exact.png")
            btn("138.0913").click(); assert ringed() == [] and say() == "", "the same button clears it"
            b = btn("95.3000"); assert b.get_attribute("aria-disabled") == "true"; b.focus(); pg.keyboard.press("Enter"); assert ringed() == [] and "No single cut bond" in say(), say()
            assert level() == before, "the level and the table do not change"
        step("each matched peak rings the atoms of its piece, by mouse and keyboard; a peak without a piece says so", exact)
        def mirror():
            pos = pg.evaluate("(() => { const c = document.querySelector('#idn-mir'); c.scrollIntoView({block: 'center'}); const g = c._mg, b = c.getBoundingClientRect(); return [b.x + g.X(%s) * b.width / g.W, b.y + (g.mid - 12) * b.height / g.H, b.x + 3, b.y + 3] })()" % AMIDE)
            btn("138.0913").click(); pg.evaluate("document.querySelector('#idn-mir').scrollIntoView({block: 'center'})")
            pg.mouse.move(pos[0], pos[1]); assert ringed() == [0, 1, 2, 3], ringed()
            pg.mouse.move(pos[2], pos[3]); assert ringed() == list(range(3, 13)), "leaving the bar goes back to the chosen peak"
        step("the pointer on a bar of the mirror shows its atoms", mirror)
        def analog():
            search([(KETENE + O, 40.0), (AMIDE + O, 45.0), (VINYL, 100.0), (AMINE, 70.0)], PREC + O, mode="analog"); pg.wait_for_selector("#idn-atoms [data-pk=regions]", timeout=20000)
            g = pg.locator("#idn-atoms [data-pk=regions]"); assert g.get_attribute("aria-disabled") == "false", pg.inner_text("#idn-atoms")
            g.click(); got = ringed(); assert got and set(got) <= {0, 1, 2, 3} and "may sit on" in say(), (got, say())
            if SHOTS: pg.locator("#idn-atoms").scroll_into_view_if_needed(); pg.screenshot(path=f"{SHOTS}/atoms-analog.png")
        step("an analog: the atoms where the change of mass may sit", analog)
        def low():
            search([(round(m, 1), i) for m, i in LIBP], round(PREC, 1), hr=False); assert "high resolution only" in pg.inner_text("#idn-atoms"), pg.inner_text("#idn-atoms")
            assert pg.locator("#idn-atoms [data-pk]").count() == 0
        step("unit resolution: a line says why, no atoms", low)
        def tablet():
            search(LIBP, PREC); pg.wait_for_selector("#idn-atoms [data-pk]"); pg.set_viewport_size({"width": 1112, "height": 834}); frames(pg, 5)
            o = pg.evaluate("(() => { const b = document.querySelector('#idn-atoms'); return [b.scrollWidth - b.clientWidth, Math.min(...[...b.querySelectorAll('button')].map(x => Math.min(x.offsetHeight, x.offsetWidth)))] })()"); assert o[0] <= 1 and o[1] >= 24, o
        step("tablet: no overflow, targets of 24 px", tablet)
        step("no page errors", lambda: (_ for _ in ()).throw(AssertionError(errs)) if errs else None)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
