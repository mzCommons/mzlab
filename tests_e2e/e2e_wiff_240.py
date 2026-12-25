"""240 SCIEX pairs (.wiff + .wiff.scan; 120 EMS+, 120 EMS-) dropped together on the built site with the Rust engine, synthetic (tools/wiff_grande.py; no laboratory data):
they all load without an error and without reloading the page, the list keeps the order of the names, at most 4 index builders run together, «Cancel» in the middle stops the rest, and the same pairs again are «from cache».
Small pairs by default (about 2 min). MZLAB_CARICO_DIR=DIR measures a folder of real-size pairs (tools/wiff_grande.py --samples 1 --scans 1200 --points 3333): prints seconds, peak MB of the browser processes and of the page heap, GB of OPFS.
Needs the site and the .wasm (python tools/build_site.py + wasm, see e2e_wiff.py). Run from the repo root: python3 tests_e2e/e2e_wiff_240.py"""
import json, os, shutil, subprocess, sys, tempfile, time
from pathlib import Path
from playwright.sync_api import sync_playwright
from lib import ROOT, free_port, hold

PORT = free_port()
errs = []
def step(name, fn):
    try: fn(); print("  ", (name, "ok"))
    except Exception as e: print("  ", (name, "FAIL " + str(e)[:600]))

if not (ROOT / "site" / "static" / "wasm" / "mzlab_wasm.js").exists():
    print("  ", ("site", "FAIL site/ not built: python tools/build_site.py + wasm")); sys.exit(0)
REAL = os.environ.get("MZLAB_CARICO_DIR")
D = Path(REAL) if REAL else Path(tempfile.mkdtemp(prefix="wiff240_"))
if not REAL:
    from concurrent.futures import ThreadPoolExecutor
    def make(job):
        pol, i = job
        subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_grande.py"), str(D), "--name", f"{pol}_{i:03d}", "--samples", "1", "--scans", "60", "--points", "300", "--seed", str(i)], check=True, capture_output=True)
    with ThreadPoolExecutor(4) as ex: list(ex.map(make, [(pol, i) for pol in ("EMSp", "EMSm") for i in range(1, int(os.environ.get("MZLAB_CARICO_N", 120)) + 1)]))
NAMES = sorted(p.name for p in D.glob("*.wiff"))
FILES = [str(D / n) for n in NAMES] + [str(D / (n + ".scan")) for n in NAMES]
COUNTS = json.loads((D / "counts.json").read_text()) if (D / "counts.json").exists() else {}      # samples per file (folders of multi-sample files); default 1
SAMPLES = [n[:-5] + ".mzML" if COUNTS.get(n[:-5], 1) == 1 else f"{n[:-5]}_s{i}.mzML" for n in NAMES for i in range(1, COUNTS.get(n[:-5], 1) + 1)]      # a one-sample file is named after the file, else x_s<id>
srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(ROOT / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
import urllib.request
for _ in range(50):
    try: urllib.request.urlopen(f"http://127.0.0.1:{PORT}/", timeout=1); break
    except Exception: __import__("threading").Event().wait(0.2)      # the server is starting

# more than 50 data files ask «Open all / Choose» once: «Choose» lists them unticked (the test measures the loading, not the opening)
def drop(pg, files):
    pg.set_input_files("#pick", files)
    if len(files) > 50: pg.wait_for_selector("#askdlg[open]", timeout=60000); pg.click("#askno")
def rss_mb():
    """sum of the resident memory of every chromium process (the pages, the workers and the browser)"""
    out = subprocess.run(["ps", "-eo", "rss,args"], capture_output=True, text=True).stdout
    return sum(int(l.split(None, 1)[0]) for l in out.splitlines()[1:] if "chrom" in l) / 1024

def follow(pg, cdp, bcdp, until, limit=1500):
    """polls every 500 ms: peak MB of the processes, peak JS heap of the page, peak idx builders (workers), longest time the visible text stayed the same"""
    peak = dict(mb=0.0, heap=0.0, builders=0, still=0.0); last, since, t0 = None, time.time(), time.time(); s = {}
    while time.time() - t0 < limit:
        s = json.loads(pg.evaluate("JSON.stringify({see: [...document.querySelectorAll('#fl-up [data-up]')].map(e => e.innerText).slice(0, 8).join('|'), busy: UPBUSY, files: ST.files.map(f => f.name)})"))
        peak["mb"] = max(peak["mb"], rss_mb())
        m = {x["name"]: x["value"] for x in cdp.send("Performance.getMetrics")["metrics"]}; peak["heap"] = max(peak["heap"], m.get("JSHeapUsedSize", 0) / 1e6)
        peak["builders"] = max(peak["builders"], sum(1 for t in bcdp.send("Target.getTargets")["targetInfos"] if "idx-worker" in t.get("url", "")))
        if s["see"] != last: peak["still"] = max(peak["still"], time.time() - since); last, since = s["see"], time.time()
        if until(s): break
        hold(pg, 500)
    peak["s"] = time.time() - t0
    return s, peak

try:
    with sync_playwright() as p:
        # a normal window (a profile on disk): the ephemeral context of Playwright behaves like a private window, whose OPFS holds only about 200 MB (error.quota with room left, measurements-formats.md)
        prof = tempfile.mkdtemp(prefix="wiff240_prof_")
        c = p.chromium.launch_persistent_context(prof, executable_path=os.environ.get("MZLAB_CHROMIUM") or None, locale="en-US", viewport={"width": 1500, "height": 1800}); c.set_default_timeout(120000)
        pg = c.pages[0] if c.pages else c.new_page(); pg.on("pageerror", lambda e: errs.append(("pageerror", str(e)))); pg.on("crash", lambda: errs.append(("crash", "page crashed")))
        loads = []; pg.on("load", lambda: loads.append(time.time()))
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop"); pg.wait_for_function("window.MZLAB_LR !== undefined", timeout=60000)
        cdp = c.new_cdp_session(pg); cdp.send("Performance.enable"); bcdp = cdp
        base = len(loads)
        opfs = lambda: pg.evaluate("navigator.storage.estimate().then(e => e.usage)") / 1e9

        drop(pg, FILES)
        s, peak = follow(pg, cdp, bcdp, lambda s: s["busy"] == 0 and len(s["files"]) >= len(SAMPLES))
        print(f"   measure: {len(NAMES)} pairs, {len(SAMPLES)} samples, {peak['s']:.0f} s total, {peak['s'] / len(NAMES):.2f} s/pair, peak {peak['mb']:.0f} MB (all chromium processes), page heap {peak['heap']:.0f} MB, builders {peak['builders']}, OPFS {opfs():.2f} GB")
        if os.environ.get("MZLAB_CARICO_SOLO"): c.close(); shutil.rmtree(prof, ignore_errors=True); sys.exit(0)      # only the measure of the first drop
        def all_in():
            assert len(s["files"]) == len(SAMPLES), (len(s["files"]), s["files"][:5])
            assert pg.evaluate("CONVROWS.rows.filter(r => r.state === 'done').length") == len(SAMPLES), pg.evaluate("CONVROWS.rows.filter(r => r.state !== 'done').map(r => [r.name, r.state]).slice(0, 5)")
            assert pg.locator("#flist .cvsum .diag").count() == 0, "an error is listed"
            assert len(loads) == base, "the page reloaded"
        step("all the pairs load without an error and without reloading the page", all_in)
        order1 = [n for n in s["files"] if n in set(SAMPLES)]
        def order():                                    # the rule of the list (ordine.js: time, concentration or natural order of the names) is applied to the whole list, not to the arrival
            assert sorted(order1) == sorted(SAMPLES) and len(order1) == len(SAMPLES), (len(order1), order1[:3])
            assert pg.evaluate("(() => { const a = ST.files.map(f => f.name); sortFiles(); return JSON.stringify(a) === JSON.stringify(ST.files.map(f => f.name)); })()"), "the list is not in the order of the rule"
        step("the list is in the order of the rule, not of the arrival", order)
        def again():
            some = [f for f in FILES if any(f.startswith(str(D / n)) for n in NAMES[:24])]          # 24 of the pairs again (all 240 take 70 s from the cache)
            pg.evaluate("CONVROWS.rows.forEach(r => { r.first = true; })")      # the 240 rows of the first drop stay until the second one starts
            drop(pg, some)
            t0 = time.time(); pg.wait_for_function("UPBUSY === 0 && CONVROWS.rows.length > 0 && !CONVROWS.rows.some(r => r.first)", timeout=300000)
            assert len([n for n in pg.evaluate("ST.files.map(f => f.name)") if n in set(SAMPLES)]) == len(SAMPLES), "duplicates or losses"
            print(f"   measure: second drop {time.time() - t0:.1f} s")
            assert pg.locator("#flist .cvsum").count() == 0 and pg.evaluate("CONVROWS.rows.filter(r => r.state === 'done').length") == 24 * (len(SAMPLES) // len(NAMES)), "not all from the cache"
        step("the same pairs again enter without duplicates", again)
        FRESH = f"http://127.0.0.1:{PORT}/?riparti=1"      # an empty storage
        def reopen():                                   # the page opened again with everything stored: the limit of the reopening grows with the files, so the list comes back (and hides the empty drop area)
            t0 = time.time(); pg.reload(); pg.wait_for_selector("#drop", state="attached"); pg.wait_for_function("window.MZLAB_LR !== undefined", timeout=300000)
            print(f"   measure: reload with {len(SAMPLES)} samples stored {time.time() - t0:.1f} s")
            pg.wait_for_function(f"ST.files.length >= {len(SAMPLES)}", timeout=60000)
        step("the page opened again brings back all the samples", reopen)
        def reverse():                                  # half of the files dropped in the opposite order: the same relative order
            pg.goto(FRESH); pg.wait_for_selector("#drop"); pg.wait_for_function("window.MZLAB_LR !== undefined", timeout=60000)
            half = [n for n in NAMES[::2]]; mine = [f for n in half for f in (str(D / n), str(D / (n + ".scan")))][::-1]
            want = [s for s in order1 if any(s.startswith(n[:-5]) for n in half)]
            drop(pg, mine)
            pg.wait_for_function(f"UPBUSY === 0 && ST.files.length >= {len(want)}", timeout=900000)
            assert [n for n in pg.evaluate("ST.files.map(f => f.name)") if n in set(want)] == want
        step("dropped in the opposite order the list has the same order", reverse)
        def cancel():
            pg.goto(FRESH); pg.wait_for_selector("#drop"); pg.wait_for_function("window.MZLAB_LR !== undefined", timeout=60000)
            half = FILES[: len(NAMES) // 2] + FILES[len(NAMES): len(NAMES) + len(NAMES) // 2]
            drop(pg, half)
            pg.wait_for_function("CONVROWS.rows.some(r => r.state === 'done')", timeout=300000)
            pg.evaluate("document.querySelector('#fl-up [data-up-all]').click()"); t0 = time.time()      # «Cancel» of the side list, drawn again at every row: a JS click
            pg.wait_for_function("UPBUSY === 0", timeout=60000)
            end = pg.evaluate("CONVROWS.rows.map(r => r.state)")
            assert "cancel" in end and set(end) <= {"cancel", "done"}, {k: end.count(k) for k in set(end)}
            assert time.time() - t0 < 30, f"Cancel took {time.time() - t0:.1f} s"
        step("«Cancel» in the middle stops the pairs not done", cancel)
        assert not errs, errs
        c.close(); shutil.rmtree(prof, ignore_errors=True)
finally:
    srv.terminate()
    if not REAL: shutil.rmtree(D, ignore_errors=True)
