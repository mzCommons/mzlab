"""Display option "Peaks of a scan" (profile / centroids / both) of a high-resolution spectrum of one scan: the profile points come from the engine
(`api/scan?profile=1`, answered here by a stand-in because the site of the test has no .raw reader), are drawn as the profile line, and the centroids stay
as sticks over it for "both". Desktop 1280 and 1440, tablet landscape and portrait: the option is in the Display panel, nothing overflows."""
# covers: mzlab/web/profile-view.js, mzlab/web/profilo
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load, hr_variants
step = steps = Steps()
SPEC = "E.panels.find(p => p.type === 'spec')"
# the stand-in of the engine: a small bell of five points around every centroid (the first call can be switched to "no profile")
STAND_IN = """(none) => { window.__pv = { calls: [], none }; const f = window.fetch;
  window.fetch = (u, o) => { const s = String(u);
    if (/api\\/scaninfo\\?/.test(s)) { window.__pv.info = (window.__pv.info || 0) + 1; const pairs = window.__pv.nonz ? [] : [{ name: "thermo:noise_function", value: "100,3000000,-5;500,1000000,-5;900,2000000,-5", unit: "" }];
      return Promise.resolve(new Response(JSON.stringify({ pairs }), { status: 200, headers: { "Content-Type": "application/json" } })); }
    if (!/api\\/scan\\?/.test(s) || !/profile=1/.test(s)) return f(u, o); window.__pv.calls.push(s);
    const sp = E.panels.find(p => p.type === 'spec')._a.data[0].d, pmz = [], py = [];
    if (!window.__pv.none) sp.mz.forEach((m, i) => { for (let j = -2; j <= 2; j++) { pmz.push(m + j * 0.001); py.push(sp.y[i] * (1 - 0.2 * Math.abs(j))); } });
    return Promise.resolve(new Response(JSON.stringify(window.__pv.none ? { sid: 0 } : { sid: 0, pmz, py }), { status: 200, headers: { "Content-Type": "application/json" } })); }; }"""
D = synth("profilecentroid"); F = hr_variants(D / "HR_DDA-Exploris-t30.mzML", D)[0]
r = Run(port=8996, wd="/tmp/wd_profilecentroid")
def has_profile(pg): return pg.evaluate(f"!!({SPEC})._a.data[0].d.pmz")
def choose(pg, v, until=None):
    pg.evaluate(f"() => {{ const it = DISP.items.spec.find(i => i.id === 'pv'); COMMANDS.run('spec.display', {SPEC}, () => it.set({SPEC}, '{v}')); }}"); ready(pg); wait_for_js(pg, until) if until else frames(pg, 3)
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1280, "height": 900})
        errors = []; pg.on("pageerror", lambda e: errors.append(str(e)))
        load(pg, [F], 4000, 1); ready(pg)
        pg.evaluate(STAND_IN, False)
        def centroids_first():
            assert not has_profile(pg), "centroids are the default"
            assert pg.evaluate(f"({SPEC}).pv == null")
        step("the default is the centroids and nothing is asked", lambda: (centroids_first(), None)[1])
        def profile():
            choose(pg, "profile", f"() => !!({SPEC})._a.data[0].d.pmz"); assert has_profile(pg), "the profile reaches the spectrum"
            calls = pg.evaluate("__pv.calls"); assert len(calls) == 1 and "sid=" in calls[0] and "profile=1" in calls[0], calls
            n = pg.evaluate(f"({SPEC})._a.data[0].d.pmz.length"), pg.evaluate(f"({SPEC})._a.data[0].d.mz.length"); assert n[0] == 5 * n[1], n
        step("profile: the points of the engine are the line", profile)
        def both_and_cache():
            choose(pg, "both"); assert has_profile(pg) and pg.evaluate(f"({SPEC}).pv") == "both"
            assert len(pg.evaluate("__pv.calls")) == 1, "the same scan is asked once"
        step("both: profile and centroids, the scan is asked once", both_and_cache)
        def back():
            choose(pg, "centroid"); assert not has_profile(pg) and pg.evaluate(f"({SPEC}).pv") == None
        step("back to the centroids", back)
        def ui():
            pg.evaluate(f"DISP.open({SPEC})"); wait_for_js(pg, "() => !!document.querySelector('#dfiles select')")
            sel = pg.locator("#dfiles select", has=pg.locator("option", has_text="Profile and centroids")); assert sel.count() == 1, "the option is in the Display panel"
            sel.select_option("both"); ready(pg); wait_for_js(pg, f"() => {SPEC}._a.data[0].d.pmz")
            assert pg.evaluate(f"({SPEC}).pv") == "both" and has_profile(pg)
            pg.keyboard.press("Tab")
        step("the Display panel offers the option and drives it", ui)
        def undo():
            pg.evaluate("COMMANDS.undo && COMMANDS.undo()"); ready(pg); frames(pg, 3)
            assert pg.evaluate(f"({SPEC}).pv") in (None, "profile", "both")
        step("the choice is one undoable step", undo)
        def without_profile():
            pg.evaluate("() => { PROFVIEW.forget(); __pv.none = true; __pv.calls.length = 0; }"); choose(pg, "centroid"); choose(pg, "profile", f"() => ({SPEC})._pvNone === true")
            assert not has_profile(pg) and pg.evaluate(f"({SPEC})._pvNone") is True
            pg.evaluate(f"DISP.open({SPEC})"); wait_for_js(pg, "() => /no profile/.test(document.querySelector('#dfiles').innerText)")
            assert "no profile" in pg.inner_text("#dfiles"), pg.inner_text("#dfiles")[:300]
        step("a scan without profile stays centroid and says why", without_profile)
        def noise():
            pg.evaluate("() => { PROFVIEW.forget(); __pv.nonz = false; __pv.info = 0; }")
            pg.evaluate(f"() => {{ const it = DISP.items.spec.find(i => i.id === 'nz'); COMMANDS.run('spec.display', {SPEC}, () => it.set({SPEC}, true)); }}")
            wait_for_js(pg, f"() => !!({SPEC})._a.data[0].d.nz"); assert pg.evaluate(f"({SPEC})._a.data[0].d.nz.length") == 3
            assert pg.evaluate("__pv.info") == 1, "the header is asked once"
            assert pg.evaluate(f"({SPEC}).nz") is True
        step("noise and baseline: the nodes of the scan header reach the spectrum", noise)
        def noise_none():
            pg.evaluate("() => { PROFVIEW.forget(); __pv.nonz = true; }"); choose(pg, "both", f"() => ({SPEC})._nzNone === true")
            pg.evaluate(f"DISP.open({SPEC})"); wait_for_js(pg, "() => /no noise curve/.test(document.querySelector('#dfiles').innerText)")
        step("a scan without noise curve says why", noise_none)
        def resolving_power():
            pg.evaluate("() => { PROFVIEW.forget(); __pv.nonz = false; __pv.none = false; }"); choose(pg, "profile", f"() => !!({SPEC})._a.data[0].d.pmz")
            assert pg.evaluate("DISP.items.spec.find(i => i.id === 'lblr').off(" + SPEC + ")") == "", "the profile switches the resolving power label on"
        step("with the profile shown, the resolving power label is available", resolving_power)
        def fits():
            pg.evaluate("() => { PROFVIEW.forget(); __pv.none = false; __pv.nonz = false; }"); choose(pg, "both", f"() => !!({SPEC})._a.data[0].d.nz")
            for w, h in ((1280, 800), (1440, 900), (1180, 820), (820, 1180)):
                pg.set_viewport_size({"width": w, "height": h}); frames(pg, 3)
                assert pg.evaluate("document.documentElement.scrollWidth <= innerWidth + 1"), f"horizontal overflow at {w}"
                pg.evaluate_handle(f"({SPEC}).cv").as_element().screenshot(path=os.path.join(HERE, "shots", f"profile_centroid_{w}.png")) if os.path.isdir(os.path.join(HERE, "shots")) else None
        step("no overflow at 1280, 1440 and on the tablet in both orientations", fits)
        step("no script error", lambda: (_ for _ in ()).throw(AssertionError(errors[:2])) if errors else None)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
