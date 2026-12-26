"""The loading of a SCIEX .wiff + .wiff.scan of realistic size in the browser (synthetic, tools/wiff_grande.py; no laboratory data), on the built site with the Rust engine:
the bar goes forward only and ends; each sample has its row with the phase, the scans done and the time, and the page never stays still for more than 5 s; at the end each sample keeps
«Loaded ✓ (n scans, t s)» and the totals by kind; a truncated .wiff.scan says how many scans are missing; «Cancel» stops the files still running and they do not enter the list; a damaged pair leaves an error with «Details» and «Copy diagnosis», whose text carries the
trace of the loading and no file name. Needs the site and the .wasm (python tools/build_site.py + wasm, see e2e_wiff.py). Run from the repo root: python3 tests_e2e/e2e_wiff_carico.py"""
# covers: mzlab/web/upload-rows.js
import json, os, re, shutil, subprocess, sys, tempfile, time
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
D = Path(tempfile.mkdtemp(prefix="wiff_carico_"))
for name, samples, scans, points in (("lotto", 4, 700, 1500), ("ferma", 4, 900, 1500), ("molti", 48, 40, 300), ("corto", 1, 200, 300)):
    subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_grande.py"), str(D), "--name", name, "--samples", str(samples), "--scans", str(scans), "--points", str(points)], check=True, capture_output=True)
(D / "rotto.wiff").write_bytes(b"\x00not a compound file\x01" * 4000)      # a .wiff that is not an OLE container: the pair cannot be opened
(D / "rotto.wiff.scan").write_bytes((D / "lotto.wiff.scan").read_bytes())
cut = D / "corto.wiff.scan"; cut.write_bytes(cut.read_bytes()[: cut.stat().st_size // 2])      # a copy of the pair that stopped halfway: the .wiff lists scans the .wiff.scan does not have
srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(ROOT / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
import urllib.request
for _ in range(50):
    try: urllib.request.urlopen(f"http://127.0.0.1:{PORT}/", timeout=1); break
    except Exception: __import__("threading").Event().wait(0.2)      # the server is starting
# what the student sees of the loading: the rows of the side list, the list of the ended ones; the bar of PROGRESSO; the rows of CONVROWS
LOOK = """JSON.stringify({see: [...document.querySelectorAll('#fl-up [data-up], #flist [data-cvrow], #up .loadbar')].map(e => e.innerText + ' ' + e.title).join('|'), pc: PROGRESSO.state().pc, busy: UPBUSY,
  rows: CONVROWS.rows.map(r => [r.name, r.state]), trace: CONVROWS.rows.map(r => (r.tr || []).map(x => x.split(' ')[2])), files: ST.files.map(f => f.name)})"""

def follow(pg, until, limit=300):
    """polls the page every 250 ms until `until(state)`; gives the states and the longest time the visible text stayed the same"""
    seen, last, since, still, t0 = [], None, time.time(), 0.0, time.time()
    while time.time() - t0 < limit:
        s = json.loads(pg.evaluate(LOOK)); seen.append(s)
        if s["see"] != last: still = max(still, time.time() - since); last, since = s["see"], time.time()
        if until(s): break
        hold(pg, 250)                                   # the polling measures time itself: how long the text stays the same
    return seen, still

try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
        c = b.new_context(locale="en-US", viewport={"width": 1500, "height": 1800}, permissions=["clipboard-read", "clipboard-write"]); c.set_default_timeout(120000)
        pg = c.new_page(); pg.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop"); pg.wait_for_function("window.MZLAB_LR !== undefined", timeout=60000)

        pg.set_input_files("#pick", [str(D / "lotto.wiff"), str(D / "lotto.wiff.scan")])
        states, still = follow(pg, lambda s: s["busy"] == 0 and len(s["files"]) == 4)
        def bar():
            pcs = [s["pc"] for s in states if s["busy"]]
            assert pcs and all(a <= b for a, b in zip(pcs, pcs[1:])), pcs
            assert states[-1]["busy"] == 0 and sorted(states[-1]["files"]) == [f"lotto_s{i}.mzML" for i in range(1, 5)], states[-1]
        step("the bar only goes forward and the loading ends with the 4 samples in the list", bar)
        def rows():
            # the phases a row went through come from its own trace: a phase of a few ms falls between two polls of 250 ms on a fast engine
            phases = {st for s in states for _, st in s["rows"]} | {st for tr in states[-1]["trace"] for st in tr}
            assert {"nread"} <= phases and all(st == "done" for _, st in states[-1]["rows"]), (phases, states[-1]["rows"])
            assert any("Reading" in s["see"] for s in states) and any("700 scans" in s["see"] for s in states), "the row shows the reading and ends with the scans of its sample"
        step("each sample has its row with its phases and the scans done", rows)
        def alive(): assert still <= 5, f"the loading was still for {still:.1f} s"
        step("the visible text never stays the same for more than 5 s", alive)
        def loaded():
            assert pg.locator("#flist .cvsum").count() == 0, "a loading that went well shows no summary box"
            # the bar ends before the samples are opened one by one (OPENNOW): a row read but not open yet keeps its row until it opens, so the end state is awaited, not sampled
            pg.wait_for_function("OPENNOW.busy() === 0 && document.querySelectorAll('#fl-up [aria-busy=true]').length === 0", timeout=30000)
            assert pg.locator("#fl-up [aria-busy=true]").count() == 0, "a busy marker is left in the side list after the loading ended"
            done = pg.evaluate("CONVROWS.rows.filter(r => r.state === 'done').length")
            assert done == 4, f"{done} of 4 rows are done: {pg.evaluate('JSON.stringify(CONVROWS.rows.map(r => [r.name, r.state]))')}"
            pg.evaluate("CONVROWS.clearDone()")
        step("a loading that went well leaves no box of the loading", loaded)
        def again():                                    # the same pair again: its samples come from the browser storage, nothing is copied or indexed again and the list has no duplicates
            t0 = pg.evaluate("Date.now()")
            pg.set_input_files("#pick", [str(D / "lotto.wiff"), str(D / "lotto.wiff.scan")])
            pg.wait_for_function("UPBUSY === 0 && CONVROWS.rows.length === 4", timeout=60000)
            assert pg.locator("#flist .cvsum").count() == 0
            assert pg.evaluate("CONVROWS.rows.filter(r => r.state === 'done').length") == 4
            assert sorted(n for n in pg.evaluate("ST.files.map(f => f.name)") if n.startswith("lotto")) == [f"lotto_s{i}.mzML" for i in range(1, 5)]
            assert pg.evaluate("Date.now()") - t0 < 10000
            assert pg.evaluate("CONVROWS.rows.every(r => r.cached)"), "the samples are not marked as loaded from cache"
            pg.evaluate("CONVROWS.clearDone()")
        step("the same pair again is «Loaded from cache»: no copy, no new index, no duplicate", again)

        def many():                                     # one .wiff with 48 samples: each builder opens only its own sample (wiff::lettore::apri_solo), none waits on the others
            pg.set_input_files("#pick", [str(D / "molti.wiff"), str(D / "molti.wiff.scan")])
            seen, still = follow(pg, lambda s: s["busy"] == 0 and sum(n.startswith("molti_s") for n in s["files"]) == 48)
            assert sum(n.startswith("molti_s") for n in seen[-1]["files"]) == 48, seen[-1]
            assert still <= 5, f"the loading was still for {still:.1f} s"
            assert pg.locator("#flist .cvsum").count() == 0, "a loading that went well shows no summary box"
            items = pg.evaluate("CONVROWS.rows.map(r => r.state + '|' + CONVROWS.label(r))")
            assert len(items) == 48 and all(t.startswith("done|") and "Loaded ✓ (40 scans," in t for t in items), items[:3]
            pg.evaluate("CONVROWS.clearDone()")
        step("a container of 48 samples loads them all, never still for more than 5 s", many)
        def truncated():                                # a truncated .wiff.scan: the sample loads with the scans it has, and its row and the totals say how many are missing
            pg.set_input_files("#pick", [str(D / "corto.wiff"), str(D / "corto.wiff.scan")])
            pg.wait_for_function("UPBUSY === 0 && CONVROWS.rows.some(r => r.name.startsWith('corto'))", timeout=120000)
            li = pg.locator("#flist .cvsum li[data-cvmiss]")
            assert li.count() == 1, pg.inner_text("#flist .cvsum")
            n, t = int(li.get_attribute("data-cvmiss")), li.inner_text()
            assert li.count() == 1 and pg.locator("#flist .cvsum li").count() == 1, "only the file with a warning is listed"
            assert 0 < n < 200 and (m := re.search(r"partial read: the file declares ([\d,]+) scans, ([\d,]+) found \(\d+ lacking\), the file ends before the rest", t)) and int(m[1].replace(",", "")) - int(m[2].replace(",", "")) == n and "Loaded ✓" in t, t
            assert "1 with a partial read" in pg.inner_text("#flist .cvsum [data-cvtot]")
            pg.evaluate("document.querySelector('#flist .cvsum [data-cvact=close]')?.click()")      # the table may stand behind the first file shown
        step("a truncated .wiff.scan loads what it has and says how many scans are missing", truncated)

        def cancel():
            pg.set_input_files("#pick", [str(D / "ferma.wiff"), str(D / "ferma.wiff.scan")])
            pg.wait_for_function("CONVROWS.rows.some(r => r.state === 'nread')", timeout=120000)
            pg.evaluate("document.querySelector('#fl-up [data-up-all]').click()"); t0 = time.time()      # «Cancel» of the side list
            pg.wait_for_function("UPBUSY === 0", timeout=30000)
            assert time.time() - t0 < 15, f"Cancel took {time.time() - t0:.1f} s"
            end = dict(pg.evaluate("CONVROWS.rows.map(r => [r.name, r.state])"))
            assert any(v == "cancel" for v in end.values()) and all(v in ("cancel", "done") for v in end.values()), end
            files = pg.evaluate("ST.files.map(f => f.name)")
            assert not any(n in files for n, v in end.items() if v == "cancel"), (end, files)
            assert "Cancelled" in pg.inner_text("#flist .cvsum")
        step("«Cancel» stops the samples running: they end as Cancelled and do not enter the list", cancel)

        def broken():
            pg.evaluate("document.querySelector('#flist .cvsum [data-cvact=close]')?.click()")      # the table may stand behind the first file shown
            pg.set_input_files("#pick", [str(D / "rotto.wiff"), str(D / "rotto.wiff.scan")])
            box = "#fl-up .fl.up.err"      # the error stays as a row of the side list, with «Details» and «Copy diagnosis»
            pg.wait_for_selector(f"{box} .diag [data-a=diagdet]", timeout=120000)      # not UPBUSY, which is still 0 before the page takes the files
            pg.wait_for_function("UPBUSY === 0", timeout=120000)
            assert pg.locator(f"{box} .diag [data-a=diagdet]").count() == 1, pg.inner_text("#flst")[-800:]
            pg.locator(f"{box} [data-a=diagdet]").first.click()
            pg.locator(f"{box} [data-a=diagcopy]").first.click()
            pg.wait_for_function("async () => (await navigator.clipboard.readText()).includes('phase:')")      # the button may be drawn again (the list of the files changes): the clipboard is the proof
            txt = pg.evaluate("navigator.clipboard.readText()")
            assert "phase:" in txt and "rotto" not in txt and str(D) not in txt, txt
            assert "loading:" in txt and ".wiff.scan" in txt and "phases:" in txt, txt
        step("a damaged pair leaves the error with «Details» and «Copy diagnosis» (trace of the loading, no file name)", broken)
        def side_row():                                 # while the samples are read: a progress row in the side list with the phase, and its × stops the loading
            pg.evaluate("document.querySelector('#flist .cvsum [data-cvact=close]')?.click()")      # the table may stand behind the first file shown
            pg.set_input_files("#pick", [str(D / "ferma.wiff"), str(D / "ferma.wiff.scan")])
            pg.wait_for_function("UPBUSY > 0")
            pg.wait_for_selector("#flst .fl.up:not(.err) [data-up-x]", timeout=10000)
            t1 = pg.inner_text("#flst .fl.up:not(.err) [data-uptxt]")
            assert t1.strip() and "Indexing 0%" not in t1, t1
            # the pair has one row per sample and each × stops its own file (upload-rows.js): press them all in one go, so a sample read meanwhile cannot slip through
            pg.evaluate("document.querySelectorAll('#flst .fl.up:not(.err) [data-up-x]').forEach(b => b.click())")
            pg.wait_for_function("UPBUSY === 0", timeout=30000)
            assert pg.locator("#ldact").is_hidden()
            assert pg.evaluate("!E.files.some(f => !f.gone && f.file.startsWith('ferma'))"), "a cancelled file is not opened"
        step("a progress row in the side list shows the phase, and its × stops the loading", side_row)
        assert not errs, errs
        b.close()
finally:
    srv.terminate(); shutil.rmtree(D, ignore_errors=True)
