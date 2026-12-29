"""The «Peptide search» window (dialog #refdlg, mzlab/web/peptide-search.js) on the invented run and proteins of tests/data/pepsearch, light and dark, desktop and tablet:
- it opens from Search and Search is disabled, with the reason, until the proteins are chosen;
- the search lists the 120 peptides that are in the run; the text filters both tables; a closed window keeps the result;
- CSV and JSON are the bytes of `mzlab-cli search peptides`;
- a rule that cannot be read says why, and the next search works;
- «Look for: N-glycopeptides» on tests/data/glycopepsearch: glycan and site with their confidence, a list from a file, CSV = the command; its settings are its own;
- a scan number shows the scan; the window never scrolls sideways: a wide table scrolls in its own region, which the keyboard reaches."""
# covers: mzlab/web/peptide-search.js, mzlab/web/rust-pepsearch.js, mzlab/web/pepsearch-worker.js, mzlab/web/tables.js, mzlab/web/barra.js
import json, subprocess, sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import load
from cli_cmd import cli_command
steps = Steps()
DATA = os.path.join(ROOT, "tests/data/pepsearch"); FASTA = os.path.join(DATA, "proteins.fasta")
ROWS = "document.querySelectorAll('#psea-table tbody tr').length"
IDLE = "document.querySelector('#psea-stop').hidden"
def open_window(pg):
    pg.keyboard.press("Control+k"); pg.wait_for_selector("#pal-in:focus"); pg.fill("#pal-in", "peptide search")
    pg.locator("#pal-l .pal-t").get_by_text("Peptide search", exact=True).click(); wait_for_js(pg, "document.querySelector('#refdlg').open && document.querySelector('#psea-go')")
def search(pg):
    pg.click("#psea-go"); wait_for_js(pg, IDLE + f" && ({ROWS} > 0 || document.querySelector('#psea-msg').textContent)", 120000)
def first_time(pg):
    open_window(pg); s = pg.evaluate("[document.querySelector('#psea-go').disabled, document.querySelector('#psea-go').title, document.querySelector('#psea-say').textContent]")
    assert s == [True, "Choose the proteins", "Choose the proteins"], s
    pg.set_input_files("#psea-file", FASTA); wait_for_js(pg, "!document.querySelector('#psea-go').disabled")
    assert pg.inner_text("#psea-name") == "proteins.fasta"
def finds(pg):
    search(pg); assert pg.evaluate(ROWS) == 120, pg.inner_text("#refbody")[:600]
    facts = pg.inner_text("#psea-facts"); assert "120 of 128 spectra and 120 peptides" in facts and "INV99" in facts, facts
    assert pg.evaluate("document.activeElement.id") == "psea-go"
    pg.click('#psea-out [data-t="spectra"]'); assert pg.evaluate("[document.activeElement.dataset.t, document.activeElement.getAttribute('aria-pressed')]") == ["spectra", "true"]
    assert pg.evaluate(ROWS) == 120
    pg.fill("#psea-find", "oxidation"); wait_for_js(pg, f"{ROWS} > 0 && {ROWS} < 120")
    assert all("[Oxidation]" in t for t in pg.locator("#psea-table tbody th").all_inner_texts())
    pg.fill("#psea-find", "nothing like it"); wait_for_js(pg, "document.querySelector('#psea-rows').textContent === 'No row has this text'"); pg.fill("#psea-find", ""); wait_for_js(pg, f"{ROWS} === 120")
def run_cli(*args): return subprocess.run([*cli_command(), *args], cwd=ROOT, capture_output=True, encoding="utf-8", check=True).stdout
def closed_and_open(pg):
    pg.click("#refx"); open_window(pg); assert pg.evaluate(ROWS) == 120 and pg.inner_text("#psea-name") == "proteins.fasta"
def saved(pg):
    base = ["search", "peptides", os.path.join(DATA, "run.mzML"), "--fasta", FASTA]
    for table in ("peptides", "spectra"):
        pg.click(f'#psea-out [data-t="{table}"]')
        with pg.expect_download() as d: pg.click("#psea-csv")
        assert d.value.suggested_filename == f"run.mzML-{table}.csv", d.value.suggested_filename
        assert open(d.value.path(), encoding="utf-8").read() == run_cli(*base, "--format", "csv", "--set", f"table={table}")
    with pg.expect_download() as d: pg.click("#psea-json")
    assert json.load(open(d.value.path(), encoding="utf-8")) == json.loads(run_cli(*base))
def refusal(pg):
    pg.fill('#refbody [data-s="variable"]', "Nosuch@M"); search(pg)
    s = pg.evaluate("[document.querySelector('#psea-msg').textContent, document.querySelector('#psea-out').textContent]"); assert "Nosuch" in s[0] and s[1] == "", s
    pg.fill('#refbody [data-s="variable"]', ""); search(pg); assert not pg.inner_text("#psea-msg") and 0 < pg.evaluate(ROWS) < 120
    pg.fill('#refbody [data-s="variable"]', "Oxidation@M; Acetyl@protein:N-term"); search(pg); assert pg.evaluate(ROWS) == 120
def fits(pg, w, h, th, what="psea"):
    pg.set_viewport_size({"width": w, "height": h}); pg.evaluate(f"document.documentElement.setAttribute('data-theme','{th}')")
    pg.click('#psea-out [data-t="spectra"]'); pg.evaluate("document.querySelector('#psea-more').open = true")
    s = pg.evaluate("(()=>{const d=document.querySelector('#refdlg'),b=document.querySelector('#refbody'),r=document.querySelector('#psea-scroll');return [d.scrollWidth-d.clientWidth,b.scrollWidth-b.clientWidth,r.scrollHeight>r.clientHeight,r.tabIndex,d.getBoundingClientRect().right<=innerWidth]})()")
    if os.environ.get("SHOTS"): pg.screenshot(path=f"{os.environ['SHOTS']}/{what}-{w}-{th}.png")
    assert s[0] <= 1 and s[1] <= 1 and s[2:] == [True, 0, True], (w, h, s)
def glycopeptides(pg):
    """The run, with a list of compositions: the sites given by the rule, by the ions, and left open."""
    glyco = os.path.join(ROOT, "tests/data/glycopepsearch"); run, fasta = (os.path.join(glyco, n) for n in ("run.mzML", "proteins.fasta"))
    load(pg, [run], 4000, 1); ready(pg); open_window(pg)
    assert not pg.is_visible("#psea-glycans")
    pg.select_option("#psea-kind", "glycopeptides"); assert pg.is_visible("#psea-glycans") and pg.input_value('#refbody [data-s="length"]') == "6-40"
    pg.set_input_files("#psea-file", fasta); search(pg)
    facts = pg.inner_text("#psea-facts"); assert "glycopeptides within 1% false peptides and 1% false glycans" in facts, (facts, pg.inner_text("#psea-msg"))
    assert pg.locator('#psea-out [data-t]').all_inner_texts() == ["N-glycopeptides", "Spectra"]
    want = json.loads(run_cli("search", "glycopeptides", run, "--fasta", fasta)); assert pg.evaluate(ROWS) == len(want["glycopeptides"]) > 100
    pg.click('#psea-out [data-t="spectra"]'); cells = pg.locator("#psea-table tbody tr td:nth-child(3)").all_inner_texts()
    for word, state in (("by rule", "rule"), (" ions", "ions"), ("open", "open")):
        assert sum(word in c for c in cells) == sum(m["site"]["confidence"] == state for m in want["matches"]) > 5, word
    assert any(" or " in c for c in cells)
    with pg.expect_download() as d: pg.click("#psea-csv")
    assert d.value.suggested_filename == "run.mzML-glycopeptide-spectra.csv"
    assert open(d.value.path(), encoding="utf-8").read() == run_cli("search", "glycopeptides", run, "--fasta", fasta, "--format", "csv")
    with pg.expect_file_chooser() as c: pg.select_option("#psea-glycans", "file")
    c.value.set_files({"name": "mine.txt", "mimeType": "text/plain", "buffer": b"Hex5HexNAc2\nNope3"}); assert pg.inner_text("#psea-list") == "mine.txt"
    search(pg); assert "Nope3" in pg.inner_text("#psea-msg"), pg.inner_text("#psea-msg")
    with pg.expect_file_chooser() as c: pg.select_option("#psea-glycans", "file")
    assert pg.input_value("#psea-glycans") == "file"
    pg.select_option("#psea-glycans", "human"); search(pg); assert pg.evaluate(ROWS) == len(want["matches"])
def shows_the_scan(pg):
    pg.set_viewport_size({"width": 1440, "height": 900}); before = pg.evaluate("E.panels.length")
    n = pg.locator("#psea-table [data-scan]").nth(40).inner_text(); pg.locator("#psea-table [data-scan]").nth(40).click()
    wait_for_js(pg, "!document.querySelector('#refdlg').open"); wait_for_js(pg, f"E.panels.length > {before}")
    s = pg.evaluate("(()=>{const p=E.panels.at(-1);return [E.panels.length,p.type,p.level,p.prec]})()"); assert s[:3] == [before + 1, "spec", 2], (s, before, n)
    if os.environ.get("SHOTS"): pg.screenshot(path=f"{os.environ['SHOTS']}/psea-scan.png")
r = Run(port=8984, wd="/tmp/wd_peptide_search")
try:
    with sync_playwright() as p:
        pg = r.page(p, device_scale_factor=1); ready(pg); load(pg, [os.path.join(DATA, "run.mzML")], 4000, 1); ready(pg)
        steps("opens from Search, asks for the proteins", lambda: first_time(pg))
        steps("finds the peptides of the run, both tables, filter", lambda: finds(pg))
        steps("a closed window keeps the result", lambda: closed_and_open(pg))
        steps("CSV and JSON: the bytes of the command", lambda: saved(pg))
        steps("a rule that is not read", lambda: refusal(pg))
        for w, h, th in ((1440, 900, "light"), (1280, 800, "dark"), (1024, 768, "light"), (768, 1024, "dark")):
            steps(f"{w}x{h} {th}: only the table scrolls", lambda w=w, h=h, th=th: fits(pg, w, h, th))
        steps("a scan number shows the scan", lambda: shows_the_scan(pg))
        pg = r.page(p, device_scale_factor=1); ready(pg)
        steps("N-glycopeptides: glycan, site and their confidence", lambda: glycopeptides(pg))
        for w, h, th in ((1440, 900, "light"), (1280, 800, "dark"), (1024, 768, "light"), (768, 1024, "dark")):
            steps(f"N-glycopeptides {w}x{h} {th}: only the table scrolls", lambda w=w, h=h, th=th: fits(pg, w, h, th, "glyco"))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any("FAIL" in s for _, s in steps) else 0)
