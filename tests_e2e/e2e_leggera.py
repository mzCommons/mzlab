"""Light mode (leggera.js, docs/agenti/light-mode.md), synthetic files, dev server, signals faked in the page: a low, discharging battery (under 25 %) holds the warm-up of the pointed
folder (no `api/warm` request reaches the engine, the folder says the files are prepared on opening, the switch is in the operation log), plugging in resumes it; the
browser's data saving, 2 GB of memory and 2 cores each turn it on; no signal at all means off; there is no setting and an old stored value is dropped.
The service worker's side (no background fill while on, resumed when off) is in tests/sw_cache_node.mjs: the dev server has no service worker."""
# covers: mzlab/web/leggera.js, mzlab/web/riscalda.js, mzlab/web/cartella-puntata.js, mzlab/web/settings.js
import sys, os, base64, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pathlib import Path
from lib import *
import synth
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
D = Path(tempfile.mkdtemp(prefix="leggera_e2e_")); NAMES = ["a.mzML", "b.mzML"]
for i, n in enumerate(NAMES): synth.write_full(D / n, 5, seed=1 + i)
B64 = {n: base64.b64encode((D / n).read_bytes()).decode() for n in NAMES}
# the signals: a battery the test plugs in and out, data saving it turns on; every warm-up request is counted before it reaches the engine
SIGNALS = """(() => { const b = new EventTarget(); b.charging = %s; b.level = %s; window.__bat = b; window.__warm = 0; window.__save = %s;
  Object.defineProperty(Navigator.prototype, 'getBattery', { value: %s, configurable: true });
  Object.defineProperty(Navigator.prototype, 'connection', { get: () => (%s ? { saveData: window.__save, addEventListener() {} } : undefined), configurable: true });
  window.showDirectoryPicker = async () => (await navigator.storage.getDirectory()).getDirectoryHandle('prova', { create: true }); })()"""
PUT = """async ([path, b64]) => { const d = await (await navigator.storage.getDirectory()).getDirectoryHandle('prova', { create: true });
  const w = await (await d.getFileHandle(path, { create: true })).createWritable(); await w.write(Uint8Array.from(atob(b64), c => c.charCodeAt(0))); await w.close(); }"""
NOSTART = "try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}"
r = Run(port=8830 + 171, wd="/tmp/wd_leggera")
def launch(p, **kw):
    kw = dict(viewport={"width": 1500, "height": 1400}, reduced_motion="no-preference", **kw)
    try: return p.chromium.launch_persistent_context(tempfile.mkdtemp(prefix="leggera_prof_"), **kw)
    except Exception:          # a Playwright without its own headless shell (the cloud image): the Chromium that is installed
        exe = next(Path("/opt/pw-browsers").glob("chromium-*/chrome-linux64/chrome"), None); assert exe, "no Chromium"
        return p.chromium.launch_persistent_context(tempfile.mkdtemp(prefix="leggera_prof_"), executable_path=str(exe), **kw)
def page(ctx, charging="false", save="false", level="0.1", battery=True, connection=True, stored=None, extra=""):
    pg = ctx.new_page(); pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
    pg.add_init_script("try{sessionStorage.setItem('mzlab.coiReload',new URLSearchParams(location.search).get('ripn')||'1');}catch(_){}")      # no isolating reload mid-test (lib.Run.page does the same)
    pg.add_init_script(NOSTART + ("localStorage.setItem('mzlab.light','%s');" % stored if stored else "") + "Object.defineProperty(Navigator.prototype,'hardwareConcurrency',{get:()=>8,configurable:true});" + extra)
    pg.add_init_script(SIGNALS % (charging, level, save, "async () => window.__bat" if battery else "undefined", "true" if connection else "false"))
    pg.goto(f"http://127.0.0.1:{r.port}/"); pg.wait_for_selector("#cartpick", timeout=60000)
    pg.wait_for_function("window.LEGGERA", timeout=60000); pg.evaluate("window.LEGGERA.known")
    # counted outermost, once the page has put its own engine route on fetch: every warm-up request is seen before it reaches the engine
    pg.evaluate("(() => { const f = window.fetch; window.fetch = (u, o) => { if (String(u).includes('api/warm')) window.__warm++; return f(u, o); }; })()")
    return pg
def state(pg): return pg.evaluate("window.LEGGERA.state()")
try:
    with sync_playwright() as p:
        ctx = launch(p)
        pg = page(ctx)
        for n in NAMES: pg.evaluate(PUT, [n, B64[n]])
        def held_on_battery():
            assert state(pg) == {"on": True, "signal": "low-battery"}, state(pg)
            pg.click("#cartpick"); pg.wait_for_selector("#cartbody .cprow")
            pg.wait_for_function("window.RISCALDA && window.RISCALDA.held()", timeout=60000); hold(pg, 3000)
            assert pg.evaluate("window.__warm") == 0, "a warm-up request reached the engine on battery"
            assert pg.evaluate("Object.keys(window.RISCALDA.state().finished).length") == 0
            assert "prepared when you open them" in pg.inner_text("#cartinfo")
            ops = pg.evaluate("(typeof NB !== 'undefined' && NB.ops || []).filter(o => o.op === 'light_mode').map(o => [o.actor, o.state, o.signal, !!o.t])")
            assert ops == [["auto", "on", "low-battery", True]], ops
        step("low battery: no warm-up request, the folder says why, the switch is logged", held_on_battery)
        def resumes_on_mains():
            pg.evaluate("window.__bat.charging = true; window.__bat.dispatchEvent(new Event('chargingchange'))")
            pg.wait_for_function("Object.keys(window.RISCALDA.state().finished).length >= 2", timeout=120000)
            n, f = pg.evaluate("window.__warm"), pg.evaluate("window.RISCALDA.state().finished")
            assert n == 2 and state(pg)["signal"] == "mains", (n, f, state(pg))
            ops = pg.evaluate("NB.ops.filter(o => o.op === 'light_mode').map(o => [o.actor, o.state, o.signal])")
            assert ops[-1] == ["auto", "off", "mains"], ops
        step("plugged in: the warm-up resumes and the switch is logged", resumes_on_mains)
        pg.close()
        def rules():
            a = page(ctx, charging="true", save="true"); s1 = state(a); a.close()
            b = page(ctx, charging="true", extra="Object.defineProperty(Navigator.prototype,'deviceMemory',{get:()=>2,configurable:true});"); s2 = state(b); b.close()
            c = page(ctx, charging="true", extra="Object.defineProperty(Navigator.prototype,'hardwareConcurrency',{get:()=>2,configurable:true});"); s3 = state(c); c.close()
            d = page(ctx, battery=False, connection=False); s4 = state(d)
            e = page(ctx, charging="true"); s5 = state(e)
            f = page(ctx, level="0.9"); s6 = state(f)
            f.evaluate("window.__bat.level = 0.2; window.__bat.dispatchEvent(new Event('levelchange'))"); s7 = state(f)
            assert s1 == {"on": True, "signal": "save-data"}, s1
            assert s2 == {"on": True, "signal": "low-memory"}, s2
            assert s3 == {"on": True, "signal": "few-cores"}, s3
            assert s4 == {"on": False, "signal": "none"}, s4
            assert s5 == {"on": False, "signal": "mains"}, s5
            assert s6 == {"on": False, "signal": "battery"}, s6      # on battery with charge left: not a reason
            assert s7 == {"on": True, "signal": "low-battery"}, s7      # the level falls under 25 %: on without a reload
            for x in (d, e, f): x.close()
        step("save-data, little memory and few cores turn it on; a battery with charge left does not, until it falls under 25 %; no signal means off", rules)
        def no_setting():
            q = page(ctx, charging="true", stored="on")
            assert not state(q)["on"], "a stored 'on' still forces Light mode"
            assert q.evaluate("localStorage.getItem('mzlab.light')") is None
            q.click("#np-set"); q.wait_for_selector("#uipset")
            assert q.evaluate("document.querySelector('input[name=uip-light]')") is None
            q.close()
        step("no setting; an old stored value is dropped without an error", no_setting)
        ctx.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
for s in steps: print("  ", s)
bad = [s for s in steps if s[1] != "ok"]
r.close() if hasattr(r, "srv") else None
sys.exit(1 if bad or any(e for e in r.errs if e[0] in ("pageerror",)) else 0)
