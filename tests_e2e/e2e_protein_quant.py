"""The «Proteins» window (dialog #refdlg, mzlab/web/protein-quant.js) on the invented runs of tests/data/proteins, light and dark, desktop and tablet:
- it opens from Search, with every open run ticked, and the button is disabled, with the reason, until the proteins are chosen and a run is ticked;
- the study lists the 16 groups; the run that lacks a protein says so and has no zero; the text filters; a closed window keeps the result;
- CSV, JSON, mzIdentML and mzTab are the bytes of `mzlab-cli quant proteins`;
- a rule that cannot be read says why, and the next study works; one run alone can be asked;
- with the TMT run of the same folder: names, a blank and a CSV of the design go to the engine, the amounts of the channels come out, and the CSV is that of the command;
- the window never scrolls sideways: a wide table scrolls in its own region, which the keyboard reaches."""
# covers: mzlab/web/protein-quant.js, mzlab/web/protein-label.js, mzlab/web/peptide-search.js, mzlab/web/rust-pepsearch.js, mzlab/web/pepsearch-worker.js, mzlab/web/tables.js, mzlab/web/barra.js
import json, subprocess, sys, os, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import load
from cli_cmd import cli_command
steps = Steps()
RUNS = [os.path.join(ROOT, f"tests/data/proteins/{n}.mzML") for n in "ab"]; TMT = os.path.join(ROOT, "tests/data/proteins/tmt.mzML"); FASTA = os.path.join(ROOT, "tests/data/pepsearch/proteins.fasta")
ROWS = "document.querySelectorAll('#prot-table tbody tr').length"
IDLE = "document.querySelector('#prot-stop').hidden"
def open_window(pg):
    pg.keyboard.press("Control+k"); pg.wait_for_selector("#pal-in:focus"); pg.fill("#pal-in", "label-free")
    pg.locator("#pal-l .pal-t").get_by_text("Protein amounts", exact=True).click(); wait_for_js(pg, "document.querySelector('#refdlg').open && document.querySelector('#prot-go')")
def study(pg):
    pg.click("#prot-go"); wait_for_js(pg, IDLE + f" && ({ROWS} > 0 || document.querySelector('#prot-msg').textContent)", 120000)
def first_time(pg):
    open_window(pg); s = pg.evaluate("[document.querySelector('#prot-go').disabled, document.querySelector('#prot-go').title, document.querySelector('#prot-say').textContent, document.querySelector('#prot-n').textContent]")
    assert s == [True, "Choose the proteins", "Choose the proteins", "2 of 2"], s
    pg.set_input_files("#prot-file", FASTA); wait_for_js(pg, "!document.querySelector('#prot-go').disabled")
    for box in pg.locator("#prot-runs input").all(): box.uncheck()
    assert pg.evaluate("[document.querySelector('#prot-go').disabled, document.querySelector('#prot-go').title]") == [True, "Open and tick the runs first"]
    for box in pg.locator("#prot-runs input").all(): box.check()
    pg.evaluate("document.querySelector('#psea-more').open = true"); pg.fill('#refbody [data-s="q"]', "5"); pg.fill('#refbody [data-s="protq"]', "10")
def finds(pg):
    study(pg); assert pg.evaluate(ROWS) == 16, pg.inner_text("#refbody")[:600]
    facts = pg.inner_text("#prot-facts"); assert "16 protein groups within 10% false ones, from 80 peptides" in facts and "INV99" in facts, facts
    assert pg.evaluate("document.activeElement.id") == "prot-go"
    pg.fill("#prot-find", "INV05"); wait_for_js(pg, f"{ROWS} === 1")
    row = pg.locator("#prot-table tbody td").all_inner_texts(); assert row[-1] == "none" and float(row[-2]) > 0, row
    pg.fill("#prot-find", "INV03"); wait_for_js(pg, "document.querySelector('#prot-table tbody').textContent.includes('INV03')")
    row = pg.locator("#prot-table tbody td").all_inner_texts(); assert abs(float(row[-1]) / float(row[-2]) - 4) < 0.1, row
    pg.fill("#prot-find", "nothing like it"); wait_for_js(pg, "document.querySelector('#prot-rows').textContent === 'No row has this text'"); pg.fill("#prot-find", ""); wait_for_js(pg, f"{ROWS} === 16")
    pg.click('#prot-out [data-t="ions"]'); assert pg.evaluate("[document.activeElement.dataset.t, document.activeElement.getAttribute('aria-pressed')]") == ["ions", "true"]
    assert pg.evaluate(ROWS) == 80; pg.click('#prot-out [data-t="runs"]'); assert pg.locator("#prot-table tbody th").all_inner_texts() == ["a.mzML", "b.mzML"]
def closed_and_open(pg):
    pg.click("#refx"); open_window(pg); assert pg.evaluate(ROWS) == 2 and pg.inner_text("#prot-name") == "proteins.fasta"
def read(path): return open(path, encoding="utf-8", newline="").read()
def saved(pg):
    with tempfile.TemporaryDirectory() as d:
        base = ["quant", "proteins", *RUNS, "--fasta", FASTA, "--set", "q=0.05", "--set", "protq=0.1"]; out = {e: os.path.join(d, e) for e in ("mzid", "mztab", "json", "proteins", "ions")}
        run = lambda *a: subprocess.run([*cli_command(), *base, *a], cwd=ROOT, capture_output=True, check=True)
        run("--mzid", out["mzid"], "--mztab", out["mztab"], "--out", out["json"])
        for table in ("proteins", "ions"): run("--format", "csv", "--set", f"table={table}", "--out", out[table])
        def got(button, name):
            with pg.expect_download() as d: pg.click(f'#prot-out [data-save="{button}"]')
            assert d.value.suggested_filename == name, d.value.suggested_filename
            return read(d.value.path())
        for table in ("proteins", "ions"):
            pg.click(f'#prot-out [data-t="{table}"]'); assert got("csv", f"{table}.csv") == read(out[table]), table
        ours, theirs = (json.loads(t) for t in (got("json", "proteins.json"), read(out["json"]))); assert ours["proteins"] == theirs["proteins"] and ours["ions"] == theirs["ions"], "json"
        assert got("mzid", "proteins.mzid") == read(out["mzid"]) and got("mztab", "proteins.mzTab") == read(out["mztab"])
def refusal(pg):
    pg.evaluate("document.querySelector('#psea-more').open = true"); pg.fill('#refbody [data-s="variable"]', "Nosuch@M"); study(pg)
    s = pg.evaluate("[document.querySelector('#prot-msg').textContent, document.querySelector('#prot-out').textContent]"); assert "Nosuch" in s[0] and s[1] == "", s
    pg.fill('#refbody [data-s="variable"]', "Oxidation@M"); pg.locator("#prot-runs input").nth(1).uncheck(); pg.click("#prot-level"); study(pg)
    assert not pg.inner_text("#prot-msg") and pg.evaluate("[...document.querySelectorAll('#prot-table thead th')].filter(h => /[.]mzML/.test(h.textContent)).length") == 1
    pg.locator("#prot-runs input").nth(1).check(); pg.click("#prot-level"); pg.click('#prot-out [data-t="ions"]'); study(pg); assert pg.evaluate(ROWS) == 80
def labelled(pg):
    pg.click("#refx"); load(pg, [TMT], 4000, 3); ready(pg); open_window(pg)
    for box in pg.locator("#prot-runs input").all(): box.uncheck()
    pg.locator("#prot-runs label", has_text="tmt.mzML").locator("input").check()
    pg.select_option('#refbody [data-s="label"]', "tmt6"); names = pg.locator("#prot-mix input[data-c]"); assert names.count() == 6
    assert pg.evaluate("[...document.querySelectorAll('#prot-mix [data-r] option:checked')].map(o => o.value).join()") == ",".join(["sample"] * 6)
    for i, n in enumerate(("base", "two", "four", "same", "half, low")): names.nth(i).fill(n)
    pg.locator("#prot-mix [data-r]").nth(5).select_option("blank"); pg.evaluate("document.querySelector('#psea-more').open = true"); pg.click("#prot-level"); study(pg); assert not pg.inner_text("#prot-msg"), pg.inner_text("#prot-msg")
    pg.click('#prot-out [data-t="proteins"]'); pg.fill("#prot-find", "INV03"); wait_for_js(pg, f"{ROWS} === 1")
    row = [float(v.replace(",", "")) for v in pg.locator("#prot-table tbody td").all_inner_texts()[-6:-1]]; assert [round(v / row[0], 2) for v in row] == [1, 2, 4, 1, 0.5], row
    pg.fill("#prot-find", ""); wait_for_js(pg, f"{ROWS} === 16"); pg.click('#prot-out [data-t="samples"]'); assert pg.evaluate(ROWS) == 6 and "half, low" in pg.inner_text("#prot-table")
    with tempfile.TemporaryDirectory() as d:
        design, out = os.path.join(d, "design.csv"), os.path.join(d, "out.csv")
        with open(design, "w", encoding="utf-8") as f: f.write('channel,sample,role\n126,base,\n127,two,\n128,four,\n129,same,\n130,"half, low",\n131,131,blank\n')
        subprocess.run([*cli_command(), "quant", "proteins", TMT, "--fasta", FASTA, "--set", "q=0.05", "--set", "protq=0.1", "--set", "normalize=none", "--label", "tmt6", "--design", design, "--format", "csv", "--out", out], cwd=ROOT, capture_output=True, check=True)
        pg.click('#prot-out [data-t="proteins"]')
        with pg.expect_download() as got: pg.click('#prot-out [data-save="csv"]')
        assert read(got.value.path()) == read(out)
        pg.set_input_files('#prot-mix [data-file="design"]', design); wait_for_js(pg, "document.querySelector('#prot-mix').textContent.includes('design.csv')"); assert names.count() == 0
        pg.click('#prot-mix [data-drop="design"]'); assert names.count() == 6 and names.nth(1).input_value() == "two"
def fits(pg, w, h, th):
    pg.set_viewport_size({"width": w, "height": h}); pg.evaluate(f"document.documentElement.setAttribute('data-theme','{th}')")
    if os.environ.get("SHOTS"): pg.click('#prot-out [data-t="proteins"]'); pg.screenshot(path=f"{os.environ['SHOTS']}/prot-{w}-{th}.png")
    pg.click('#prot-out [data-t="ions"]')
    s = pg.evaluate("(()=>{const d=document.querySelector('#refdlg'),b=document.querySelector('#refbody'),r=document.querySelector('#prot-scroll');return [d.scrollWidth-d.clientWidth,b.scrollWidth-b.clientWidth,r.scrollHeight>r.clientHeight,r.tabIndex,d.getBoundingClientRect().right<=innerWidth]})()")
    if os.environ.get("SHOTS"): pg.screenshot(path=f"{os.environ['SHOTS']}/prot-ions-{w}-{th}.png")
    assert s[0] <= 1 and s[1] <= 1 and s[2:] == [True, 0, True], (w, h, s)
r = Run(port=9307, wd="/tmp/wd_protein_quant")
try:
    with sync_playwright() as p:
        pg = r.page(p, device_scale_factor=1); ready(pg); load(pg, RUNS, 4000, 2); ready(pg)
        steps("opens from Search, asks for the proteins and a run", lambda: first_time(pg))
        steps("finds the groups and the known amounts, three tables, filter", lambda: finds(pg))
        steps("a closed window keeps the result", lambda: closed_and_open(pg))
        steps("CSV, JSON, mzIdentML and mzTab: the bytes of the command", lambda: saved(pg))
        steps("a rule that is not read, one run alone", lambda: refusal(pg))
        for w, h, th in ((1440, 900, "light"), (1280, 800, "dark"), (1024, 768, "light"), (768, 1024, "dark")):
            steps(f"{w}x{h} {th}: only the table scrolls", lambda w=w, h=h, th=th: fits(pg, w, h, th))
        steps("TMT: the channels, the known amounts, the table of the command, a design from a file", lambda: labelled(pg))
        for w, h, th in ((1440, 900, "light"), (768, 1024, "dark")):
            steps(f"{w}x{h} {th}, with a label: only the table scrolls", lambda w=w, h=h, th=th: fits(pg, w, h, th))
        def quiet(): assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
        steps("no error of the page", quiet)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any("FAIL" in s for _, s in steps) else 0)
