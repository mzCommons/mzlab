"""The files of the Flow plan compiler (the `flowplan` .wasm module) come down in the background, never in the start-up path: nothing of them is requested while the page loads,
they are fetched afterwards at low priority, and the page answers a click while they come (FLOW-PLAN-SITE, issue #6287: owner rule of 21-22 Dec 2026).
Needs the built site (site/static/wasm-feat with the module `flowplan` in its manifest); SKIP without it. Run from the repo root: python3 tests_e2e/e2e_flowplan_idle.py"""
# covers: flow/lazy/flowplan-wasm.js, tools/moduli/flowplan.toml
import json, sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " | ".join(str(e).split("\n")[:3])[:400]))
man = ROOT / "site" / "static" / "wasm-feat" / "manifest.json"
if not man.exists() or "flowplan" not in json.loads(man.read_text(encoding="utf-8")):
    print("SKIP the built site with the flowplan module in static/wasm-feat/manifest.json is needed"); sys.exit(0)
r = Run(port=8961, wd="/tmp/wd_flowplan_idle")
try:
    with sync_playwright() as p:
        r.b = p.chromium.launch()
        pg = r.b.new_page(viewport={"width": 1500, "height": 1000})
        seen = []          # (ms since the navigation, url, priority header)
        t0 = [0.0]
        cdp = pg.context.new_cdp_session(pg); cdp.send("Network.enable")          # the browser's own priority of each request (Playwright does not show it)
        cdp.on("Network.requestWillBeSent", lambda e: seen.append((time.time() - t0[0], e["request"]["url"], e["request"].get("initialPriority", ""))))
        loaded = []
        pg.on("load", lambda: loaded.append(time.time() - t0[0]))
        t0[0] = time.time()
        pg.goto(f"http://127.0.0.1:{r.port}/")
        pg.wait_for_selector("#sb-panel-file #demo")
        def not_at_start():
            early = [u for t, u, _ in seen if "wasm-feat/flowplan" in u and (not loaded or t <= loaded[0])]          # the .wasm module and its glue, not the small loader the lazy list warms
            assert not early, f"requested before the page finished loading: {early}"
        step("nothing of the Flow plan compiler is requested while the page loads", not_at_start)
        def clicks_during():
            t = time.time(); pg.click("#demobtn"); pg.wait_for_selector("#demochoice", state="visible", timeout=5000)
            assert time.time() - t < 3, "a click was answered late while the module came down"
        step("a click is answered at once while the module comes down", clicks_during)
        def later_low():
            if not any(u.endswith("_bg.wasm") and "wasm-feat/flowplan" in u for _, u, _ in seen):          # up to 60 s: the module waits for an idle page
                pg.wait_for_event("request", lambda q: q.url.endswith("_bg.wasm") and "wasm-feat/flowplan" in q.url, timeout=60000)
                pg.wait_for_load_state("networkidle")
            mine = [(t, u, pr) for t, u, pr in seen if "wasm-feat/flowplan" in u]
            assert mine, "the module files were never requested"
            assert all(t > loaded[0] for t, _, _ in mine), "a file of the module came before the page was loaded"
            print("INFO priority headers:", sorted({pr for _, _, pr in mine}))
            assert all(pr in ("Low", "VeryLow") for _, _, pr in mine), f"not low priority: {[(u, pr) for _, u, pr in mine]}"
        step("the module comes down afterwards, at low priority", later_low)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
