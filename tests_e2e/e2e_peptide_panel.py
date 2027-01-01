"""The «Peptide panel» window (dialog #refdlg, mzlab/web/peptide-panel.js) on the invented runs of tests/data/peptide_panel, light and dark, desktop and tablet:
- without files or a list Measure is grey and says why;
- the ratios and amounts of SRM and PRM runs are those of the engine, the calibration changes them, and a cell opens its ions with the focus kept;
- a choice clears the old result; a list that cannot be read says why; a run can be left out;
- the CSV has a row for each ion of each run;
- the window never scrolls sideways: a wide table scrolls in its own region, which the keyboard reaches."""
# covers: mzlab/web/peptide-panel.js, mzlab/web/rust-peptide-panel.js, mzlab/web/tables.js, mzlab/web/barra.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import load
steps = Steps()
DATA = os.path.join(ROOT, "tests/data/peptide_panel")
at = lambda n: os.path.join(DATA, n)
def open_window(pg):
    pg.keyboard.press("Control+k"); pg.wait_for_selector("#pal-in:focus"); pg.fill("#pal-in", "peptide panel")
    pg.locator("#pal-l .pal-t").get_by_text("Peptide panel", exact=True).click(); pg.wait_for_selector("#ppan-go")
def measure(pg):
    pg.click("#ppan-go"); wait_for_js(pg, "document.querySelector('#ppan-table') || document.querySelector('#ppan-msg').style.color")
def grey(pg):
    open_window(pg); s = pg.evaluate("[document.querySelector('#ppan-go').disabled, document.querySelector('#ppan-go').title, document.querySelector('#ppan-csv').disabled]")
    assert s == [True, "Open the SRM or PRM runs first", True], s
    pg.keyboard.press("Escape")
def ratios(pg):
    load(pg, [at(n) for n in ("level-10.mzML", "level-40.mzML", "sample.mzML", "prm.mzML")], 4000, 4); ready(pg); open_window(pg)
    assert pg.evaluate("document.querySelector('#ppan-go').title") == "Choose the peptide list first"
    pg.set_input_files("#ppan-list-file", at("list.csv")); wait_for_js(pg, "!document.querySelector('#ppan-go').disabled"); measure(pg)
    got = pg.evaluate("[...document.querySelectorAll('#ppan-table tbody button')].map(b=>parseFloat(b.textContent.replace('!','')))")
    assert len(got) == 4 and all(abs(g / w - 1) < .03 for g, w in zip(got, (25, 100, 50, 50))), got
    pg.select_option("#ppan-what", "ratio"); one = pg.evaluate("parseFloat(document.querySelector('[data-cell=\"2,0,0\"]').textContent.replace('!',''))"); assert abs(one - 1) < .03, one
    pg.click("[data-cell='2,0,0']"); assert pg.evaluate("document.activeElement.dataset.cell") == "2,0,0"
    assert pg.locator("#ppan-ions tbody tr").count() == 6 and "sample.mzML" in pg.inner_text("#ppan-detail h4")
def calibration(pg):
    pg.select_option("#ppan-what", "amount")
    pg.set_input_files("#ppan-levels-file", at("standards.csv")); wait_for_js(pg, "!document.querySelector('#ppan-table')"); measure(pg)
    got = pg.evaluate("parseFloat(document.querySelector('[data-cell=\"2,0,0\"]').textContent.replace('!',''))"); assert abs(got / 20 - 1) < .05, got
def failed_csv(pg):
    downloads = []
    def record(download): downloads.append(download)
    pg.on("download", record)
    pg.evaluate("""() => {
        window.originalPanelFetch = window.fetch;
        window.fetch = (url, opts) => url === "api/peptide_panel" ?
            Promise.resolve(new Response(panelReply.body, {status: panelReply.status, headers: {"Content-Type": panelReply.type}})) :
            originalPanelFetch(url, opts);
    }""")
    try:
        for status, mime, body in [(200, "text/html", "<html>Unavailable</html>"), (206, "text/csv", "file,peptide,charge,ion,quantifier\nsample,")]:
            pg.evaluate("r => { window.panelReply = r; }", {"status": status, "type": mime, "body": body})
            pg.locator("#ppan-csv").evaluate("b => b.onclick()")
            assert "CSV" in pg.inner_text("#ppan-msg") and not downloads
            assert pg.is_visible("#ppan-table") and pg.is_enabled("#ppan-csv")
    finally:
        pg.evaluate("() => { window.fetch = originalPanelFetch; delete window.originalPanelFetch; delete window.panelReply; }")
        pg.remove_listener("download", record)

def csv(pg):
    with pg.expect_download() as d: pg.click("#ppan-csv")
    assert not pg.inner_text("#ppan-msg")
    rows = open(d.value.path(), encoding="utf-8").read().splitlines(); assert d.value.suggested_filename == "peptide-panel.csv" and len(rows) == 1 + 4 * 6 and rows[0].startswith("file,peptide,"), rows[:2]
def refusal(pg):
    pg.set_input_files("#ppan-list-file", {"name": "bad.csv", "mimeType": "text/csv", "buffer": b"peptide,charge,ion\nSAGK,1,q9\n"}); measure(pg)
    s = pg.evaluate("[document.querySelector('#ppan-msg').textContent, document.querySelector('#ppan-out').textContent]"); assert "Row 2" in s[0] and s[1] == "", s
    pg.set_input_files("#ppan-list-file", at("list.csv")); wait_for_js(pg, "!document.querySelector('#ppan-msg').textContent")
def one_run(pg):
    pg.click("#ppan-n"); pg.uncheck("[data-run='prm.mzML']"); assert pg.inner_text("#ppan-n") == "Runs: 3 of 4"; measure(pg)
    assert pg.locator("#ppan-table thead th").count() == 4; pg.check("[data-run='prm.mzML']"); pg.click("#ppan-n")
def fits(pg, w, h, th):
    pg.set_viewport_size({"width": w, "height": h}); pg.evaluate(f"document.documentElement.setAttribute('data-theme','{th}')")
    if not pg.locator("#ppan-table").count(): measure(pg)
    pg.click("[data-cell='0,0,0']")
    s = pg.evaluate("(()=>{const d=document.querySelector('#refdlg'),b=document.querySelector('#refbody'),r=document.querySelector('#ppan-scroll');return [d.scrollWidth-d.clientWidth,b.scrollWidth-b.clientWidth,r.tabIndex,d.getBoundingClientRect().right<=innerWidth]})()")
    assert s[0] <= 1 and s[1] <= 1 and s[2:] == [0, True], (w, h, s)
    if os.environ.get("SHOTS"): pg.screenshot(path=f"{os.environ['SHOTS']}/ppan-{w}-{th}.png")
r = Run(port=8986, wd="/tmp/wd_peptide_panel")
try:
    with sync_playwright() as p:
        pg = r.page(p, device_scale_factor=1); ready(pg)
        steps("no file: grey, with the reason", lambda: grey(pg))
        steps("amounts and ratios of SRM and PRM runs, a cell opens its ions", lambda: ratios(pg))
        steps("calibration", lambda: calibration(pg))
        steps("HTML and partial responses do not download as CSV", lambda: failed_csv(pg))
        steps("CSV", lambda: csv(pg))
        steps("a list that is not read", lambda: refusal(pg))
        steps("a run left out", lambda: one_run(pg))
        for w, h, th in ((1440, 900, "light"), (1280, 800, "dark"), (1024, 768, "light"), (768, 1024, "dark")):
            steps(f"{w}x{h} {th}: the window does not scroll sideways", lambda w=w, h=h, th=th: fits(pg, w, h, th))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any("FAIL" in s for _, s in steps) else 0)
