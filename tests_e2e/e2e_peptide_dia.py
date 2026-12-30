"""The «DIA peptides» window (dialog #refdlg, mzlab/web/peptide-dia.js) on the two invented runs of tests/data/pepdia, light and dark, desktop and tablet:
- it opens from Search, with every open run ticked, and the button is disabled, with the reason, until a library or a FASTA file is chosen and a run is ticked;
- the fields of the digestion are there only with a FASTA file; the extraction lists the precursors with a quantity for each run, half in the second for those of INV01;
- a quantity opens the MS2 scan at the top of the peak; a closed window keeps the result; the text filters;
- the files are the bytes of `mzlab-cli quant dia`;
- a setting that cannot be read says why, and the next extraction works; one run alone can be asked;
- the window never scrolls sideways: a wide table scrolls in its own region, which the keyboard reaches."""
# covers: mzlab/web/peptide-dia.js, mzlab/web/peptide-search.js, mzlab/web/rust-pepsearch.js, mzlab/web/pepsearch-worker.js, mzlab/web/tables.js, mzlab/web/barra.js
import json, subprocess, sys, os, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import load
from cli_cmd import cli_command
steps = Steps()
DATA = os.path.join(ROOT, "tests/data/pepdia"); RUNS = [os.path.join(DATA, f"run_{n}.mzML") for n in "ab"]; LIBRARY, FASTA = (os.path.join(DATA, f) for f in ("library.tsv", "proteins.fasta"))
ROWS = "document.querySelectorAll('#pdia-table tbody tr').length"
IDLE = "document.querySelector('#pdia-stop').hidden"
GO = "[document.querySelector('#pdia-go').disabled, document.querySelector('#pdia-go').title]"
def open_window(pg):
    pg.keyboard.press("Control+k"); pg.wait_for_selector("#pal-in:focus"); pg.fill("#pal-in", "swath")
    pg.locator("#pal-l .pal-t").get_by_text("DIA peptides", exact=True).click(); wait_for_js(pg, "document.querySelector('#refdlg').open && document.querySelector('#pdia-go')")
def extract(pg):
    pg.click("#pdia-go"); wait_for_js(pg, IDLE + f" && ({ROWS} > 0 || document.querySelector('#pdia-msg').textContent)", 180000)
def first_time(pg):
    open_window(pg); s = pg.evaluate(f"[...{GO}, document.querySelector('#pdia-say').textContent, document.querySelector('#pdia-n').textContent]")
    assert s == [True, "Choose a library or a FASTA file", "Choose a library or a FASTA file", "2 of 2"], s
    pg.set_input_files("#pdia-file", FASTA); wait_for_js(pg, "!document.querySelector('#pdia-go').disabled"); assert pg.is_visible('#refbody [data-s="enzyme"]')
    pg.set_input_files("#pdia-file", LIBRARY); wait_for_js(pg, "document.querySelector('#pdia-name').textContent === 'library.tsv'"); assert not pg.is_visible('#refbody [data-s="enzyme"]')
    for box in pg.locator("#pdia-runs input").all(): box.uncheck()
    assert pg.evaluate(GO) == [True, "Open and tick the runs first"]
    for box in pg.locator("#pdia-runs input").all(): box.check()
def finds(pg):
    pg.fill('#refbody [data-s="protq"]', "5"); extract(pg); n = pg.evaluate(ROWS); assert 216 <= n <= 260, pg.inner_text("#refbody")[:600]
    assert f"{n} precursors of {n} peptides within 1% false ones, out of 400. " in pg.inner_text("#pdia-facts"), pg.inner_text("#pdia-facts")
    assert pg.evaluate("document.activeElement.id") == "pdia-go"
    pg.fill("#pdia-find", "INV01"); wait_for_js(pg, f"{ROWS} < 20")
    ratios = pg.evaluate("[...document.querySelectorAll('#pdia-table tbody tr')].map(r => [...r.querySelectorAll('[data-scan]')].map(b => +b.textContent)).filter(v => v.length === 2).map(v => v[1] / v[0]).sort((a, b) => a - b)")
    assert len(ratios) > 2 and abs(ratios[len(ratios) // 2] - 0.5) < 0.1, ratios
    pg.fill("#pdia-find", "nothing like it"); wait_for_js(pg, "document.querySelector('#pdia-rows').textContent === 'No row has this text'"); pg.fill("#pdia-find", ""); wait_for_js(pg, f"{ROWS} === {n}")
    pg.click('#pdia-out [data-t="proteins"]'); assert pg.evaluate(ROWS) >= 20
    pg.click('#pdia-out [data-t="runs"]'); assert pg.evaluate("[document.activeElement.dataset.t, document.activeElement.getAttribute('aria-pressed')]") == ["runs", "true"]
    assert pg.locator("#pdia-table tbody th").all_inner_texts() == ["run_a.mzML", "run_b.mzML"]; pg.click('#pdia-out [data-t="precursors"]')
def scan(pg):
    b = pg.locator("#pdia-table [data-scan]").first; n = int(b.get_attribute("data-scan")); b.click(); assert not pg.evaluate("document.querySelector('#refdlg').open")
    # four scans a turn: the time says the scan
    wait_for_js(pg, f"E.panels.some(p => p.type === 'spec' && p.level === 2 && p._scan && Math.abs(p._scan.rt - {(n - 1) * 0.025}) < 0.002)", 20000)
    open_window(pg); assert pg.evaluate(ROWS) > 200 and pg.inner_text("#pdia-name") == "library.tsv"
def read(path): return open(path, encoding="utf-8", newline="").read()
def saved(pg):
    with tempfile.TemporaryDirectory() as d:
        base = [*cli_command(), "quant", "dia", *RUNS, "--library", LIBRARY, "--set", "protq=0.05"]
        def want(name, *a):
            subprocess.run([*base, *a, "--out", os.path.join(d, name)], cwd=ROOT, capture_output=True, check=True); return read(os.path.join(d, name))
        def got(button, name):
            with pg.expect_download() as d: pg.click(f'#pdia-out [data-save="{button}"]')
            assert d.value.suggested_filename == name, d.value.suggested_filename
            return read(d.value.path())
        for button, table in (("csv", "precursors"), ("csv", "proteins"), ("areas", "runs"), ("library", "library")):
            pg.click(f'#pdia-out [data-t="{"proteins" if table == "proteins" else "precursors"}"]'); assert got(button, f"peptides-dia-{table}.csv") == want(table, "--format", "csv", "--set", f"table={table}"), table
        assert json.loads(got("json", "peptides-dia.json"))["precursors"] == json.loads(want("json"))["precursors"]
def refusal(pg):
    pg.fill('#refbody [data-s="frag"]', "wide"); extract(pg)
    s = pg.evaluate("[document.querySelector('#pdia-msg').textContent, document.querySelector('#pdia-out').textContent]"); assert "frag" in s[0] and s[1] == "", s
    pg.fill('#refbody [data-s="frag"]', "20"); pg.locator("#pdia-runs input").nth(1).uncheck(); extract(pg)
    assert not pg.inner_text("#pdia-msg") and pg.evaluate("[...document.querySelectorAll('#pdia-table thead th')].filter(h => /[.]mzML/.test(h.textContent)).length") == 1
def fasta(pg):
    pg.set_input_files("#pdia-file", FASTA); wait_for_js(pg, "document.querySelector('#pdia-name').textContent === 'proteins.fasta'"); pg.fill('#refbody [data-s="variable"]', "")
    pg.locator("#pdia-runs input").nth(1).check(); extract(pg); assert pg.evaluate(ROWS) >= 200, pg.inner_text("#refbody")[:400]
def fits(pg, w, h, th):
    pg.set_viewport_size({"width": w, "height": h}); pg.evaluate(f"document.documentElement.setAttribute('data-theme','{th}')")
    if os.environ.get("SHOTS"): pg.screenshot(path=f"{os.environ['SHOTS']}/pdia-{w}-{th}.png")
    s = pg.evaluate("(()=>{const d=document.querySelector('#refdlg'),b=document.querySelector('#refbody'),r=document.querySelector('#pdia-scroll');return [d.scrollWidth-d.clientWidth,b.scrollWidth-b.clientWidth,r.scrollHeight>r.clientHeight,r.tabIndex,d.getBoundingClientRect().right<=innerWidth]})()")
    assert s[0] <= 1 and s[1] <= 1 and s[2:] == [True, 0, True], (w, h, s)
r = Run(port=9308, wd="/tmp/wd_peptide_dia")
try:
    with sync_playwright() as p:
        pg = r.page(p, device_scale_factor=1); ready(pg); load(pg, RUNS, 4000, 2); ready(pg)
        steps("opens from Search, asks for the list and a run, shows the digestion with a FASTA file only", lambda: first_time(pg))
        steps("finds the precursors and the known amounts, three tables, filter", lambda: finds(pg))
        steps("a quantity opens its scan, a closed window keeps the result", lambda: scan(pg))
        steps("the files: the bytes of the command", lambda: saved(pg))
        steps("a setting that is not read, one run alone", lambda: refusal(pg))
        steps("a FASTA file instead of the library", lambda: fasta(pg))
        for w, h, th in ((1440, 900, "light"), (1280, 800, "dark"), (1024, 768, "light"), (768, 1024, "dark")): steps(f"fits {w}x{h} {th}", lambda w=w, h=h, th=th: fits(pg, w, h, th))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any("FAIL" in s for _, s in steps) else 0)
