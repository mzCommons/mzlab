"""Libraries tab opened from the Bench 2b of a campaign feature (ident-campagna.js, ident-assign.js): the feature MS2 is the query and Assign saves into feature_decisions.csv
(downloaded when the browser has no folder handle). Same setup as e2e_attributio_banco.py. Builds the site and the .wasm (SKIP without cargo and wasm-bindgen). Run from the repo root: python3 tests_e2e/e2e_ident_campagna.py"""
import csv, io, json, os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401
from lib_flow import open_campaign

steps = []
TG15 = 'button.tpt-tg[aria-label^="Details of POS 15:"]'
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-attributio-wasm"); sys.exit(0)

DATA = ROOT / "tests" / "data" / "attributio"
tmp = Path(tempfile.mkdtemp(prefix="attrb_"))
FOLDER = tmp / "camp"
shutil.copytree(DATA / "campagna_sintetica", FOLDER)
shutil.copytree(DATA / "campagna_banco", FOLDER, dirs_exist_ok=True)
reuse = os.environ.get("MZLAB_PIPE_SITE")
site = Path(reuse) if reuse else tmp / "site"
env = dict(os.environ, RUNNER_TEMP=str(tmp / "rt"))
if not reuse:
    cmd = [sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)]
    subprocess.run(cmd, check=True)
    from lib_sito import add_wasm; add_wasm(site)
    from lib import build_feat; build_feat(site / "static", env)
else:
    for sub in ("js", "files"):
        for f in (ROOT / "TP_Mine" / sub).glob("*"): shutil.copy2(f, site / "static" / "mzfinder" / f.name)
    ix = site / "static" / "mzfinder" / "indice.json"; d = json.loads(ix.read_text())
    d["js"] = sorted(f.name for f in (ROOT / "TP_Mine" / "js").glob("*.js")); ix.write_text(json.dumps(d))
man = json.loads((site / "static" / "wasm-feat" / "manifest.json").read_text())
for key in ("attributio", "attributio_rev", "attributio_export"):
    cap = lib.wasm_cap(man, key)
    size = (site / "static" / "wasm-feat" / man[key]["wasm"]).stat().st_size
    assert size <= cap, (key, size, cap)
    print(f"  {key} .wasm:", size, "bytes")

PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
URL = f"http://127.0.0.1:{PORT}/"
for _ in range(100):
    try: urllib.request.urlopen(URL, timeout=1).read(); break
    except Exception: threading.Event().wait(0.1)
errs = []
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        pg = b.new_context(viewport={"width": 1280, "height": 1000}, reduced_motion="reduce", accept_downloads=True).new_page()
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');localStorage.setItem('mzlab.admin','1');}catch(_){}")
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.on("console", lambda m: errs.append(m.text) if m.type == "error" and "GL Driver" not in m.text else None)
        pg.goto(URL); pg.wait_for_selector("#drop", timeout=120000)
        open_campaign(pg, FOLDER)

        def table():
            assert pg.evaluate("document.querySelectorAll('#at-table tbody tr.clk').length") == 16
            assert pg.locator(TG15).count() == 1
        step("the table has the 16 features and every row opens", table)

        def opens():
            pg.click(TG15); pg.click("#at-det button[data-act=banco]"); pg.wait_for_selector("#bn-save", timeout=120000)
            pg.click('#at-banco [data-bn=libs]'); pg.wait_for_selector("#bn-libs .idn", timeout=60000)
            assert pg.is_visible("#idn-go") and "POS 15" in pg.inner_text("#bn-libs"), (pg.inner_text("#bn-libs")[:300], "idn-go visible: %s" % pg.is_visible("#idn-go"), errs[-3:])      # the console errors name the cause when the library engine did not start
        step("the Bench of POS 15 opens the Libraries tab with the feature's MS2 as the query", opens)

        def search():
            lib_text = (DATA / "campagna_banco" / "library" / "banco.json").read_text(encoding="utf-8")
            # the way a user does it: through the file input of the tab, which redraws the list of libraries
            pg.set_input_files("#idn-fin", files=[{"name": "banco.jsonl", "mimeType": "application/json", "buffer": lib_text.encode("utf-8")}])
            pg.wait_for_selector("#bn-libs input[data-id]", timeout=60000)
            pg.click("#idn-go"); pg.wait_for_selector("#idn-res tbody tr", timeout=60000)
            assert pg.locator("#idn-assign").count() == 1
        step("a search lists candidates and Assign is there", search)

        def needs_by():
            pg.fill("#idn-by", ""); pg.click("#idn-assign")
            assert "name as reviewer" in pg.inner_text("#idn-asg-msg"), pg.inner_text("#idn-asg-msg")
        step("Assign without a reviewer saves nothing and says why", needs_by)

        def assigns():
            pg.fill("#idn-by", "rev")
            with pg.expect_download() as d: pg.click("#idn-assign")
            assert d.value.suggested_filename == "feature_decisions.csv"
            rows = list(csv.reader(io.StringIO(Path(d.value.path()).read_text(encoding="utf-8")), delimiter=";"))
            head = rows[0]; mine = [dict(zip(head, r)) for r in rows[1:] if r[head.index("feature_id")] == "15"]
            assert len(mine) == 1, rows
            r = mine[0]; assert (r["decided_by"], r["evidence_type"], r["actor"]) == ("rev", "library", "user") and r["evidence_library"] and r["justification"].startswith("Library match:"), r
            pg.wait_for_selector("#idn-asg-ok", timeout=60000)
            assert pg.evaluate("localStorage.getItem('mzlab.attributio.reviewer')") == "rev"
        step("Assign saves the candidate into feature_decisions.csv (downloaded: no folder handle) and marks the row", assigns)

        step("no page error", lambda: errs and (_ for _ in ()).throw(AssertionError(errs[:3])))
        b.close()
finally:
    srv.terminate()
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
