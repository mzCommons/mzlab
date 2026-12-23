"""Flow, features.union per polarity: the button «One list per polarity» on the card adds a second features.union node that reads the same tables with the other polarity;
the plan keeps both with the parameters of the first. No wasm is needed (the model and the card only). Run from the repo root: python3 tests_e2e/e2e_flow_union_polarity.py"""
import hashlib, json, subprocess, sys, tempfile, socket
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib import free_port, wait_for_js; PORT = free_port()
from lib_flow import more
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:1500]))

tmp = Path(tempfile.mkdtemp())
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(tmp / "site")], check=True)
site = tmp / "site"
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(2000):
    try: socket.create_connection(("127.0.0.1", PORT), timeout=1).close(); break
    except OSError: pass
errs = []
TAB = '#nav button[data-v="flow"]'; FAKE = "".join(l for l in (HERE / "flow_desktop_fake.js").open() if not l.startswith("//"))
PLAN = "document.querySelector('.flx-list').__flow.plan"
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); c = b.new_context(viewport={"width": 1400, "height": 1000}, accept_downloads=True); pg = c.new_page()
        pg.on("pageerror", lambda e: errs.append(str(e))); pg.on("dialog", lambda d: errs.append("dialog: " + d.message))
        pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector(TAB, timeout=120000); pg.evaluate(FAKE)
        pg.click(TAB); pg.wait_for_selector("#flx-root", timeout=30000)
        more(pg, "List of steps"); pg.click('button:is([title="Start new plan"],[data-tip="Start new plan"])')
        pg.click('.fl-it[data-step="features.union"]')
        plan = lambda: pg.evaluate(f"JSON.parse(JSON.stringify({PLAN}.steps))")
        def split():
            wait_for_js(pg, "!!document.querySelector('.fl-card button:is([title^=\"Add node of\"],[data-tip^=\"Add node of\"])')")
            pg.click('.fl-card button:is([title^="Add node of"],[data-tip^="Add node of"])')
            wait_for_js(pg, f"{PLAN}.steps.filter(s => s.step.startsWith('features.union@')).length === 2")
            u = [s for s in plan() if s["step"].startswith("features.union@")]
            assert [s["params"]["polarity"] for s in u] == ["+", "-"] and u[0]["id"] != u[1]["id"] and u[0].get("in") == u[1].get("in"), u
        step("the button adds a union node for the other polarity over the same tables", split)
        def again():
            pg.click('.fl-card:nth-child(2) button:is([title^="Add node of"],[data-tip^="Add node of"])')
            wait_for_js(pg, f"{PLAN}.steps.filter(s => s.step.startsWith('features.union@')).length === 3")
            u = [s for s in plan() if s["step"].startswith("features.union@")]
            assert [s["params"]["polarity"] for s in u[1:]] == ["-", "+"], u
        step("a negative node gets a positive twin", again)
        b.close()
finally:
    srv.terminate()
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
