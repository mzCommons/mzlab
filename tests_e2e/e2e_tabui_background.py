"""Tabui, known background ions in the Feature table (TP_Mine/js/37_feature_bg.js `PIPEBG`, FLOW.bgTag is stubbed here: the verdict is the `background/1` text of table.background): the column
«Background» with the level and the reason in the tooltip, the tab in the open row, the chip «Known background ions» that hides the likely and spectrum rows and keeps the possible ones, the count
that stays under the table, the chip grey with its reason until the verdict is read, keyboard and touch use, no horizontal overflow at desktop and tablet sizes, no page error.
Run from the repo root: python3 tests_e2e/e2e_tabui_background.py"""
# covers: TP_Mine/js/37_feature_bg.js
import os, subprocess, sys, tempfile, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401,E402
from lib import open_mzfinder, one_load, Steps  # noqa: E402
step = steps = Steps()

tmp = Path(tempfile.mkdtemp()); site = tmp / "site"
reuse = os.environ.get("MZLAB_PIPE_SITE")
if reuse: site = Path(reuse)
else: subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(100):
    try: urllib.request.urlopen(f"http://127.0.0.1:{PORT}/", timeout=1).read(); break
    except Exception: __import__("threading").Event().wait(0.1)
errs = []
# 5,000 invented rows; ids ending in 2 are possible, in 5 likely, in 8 spectrum matches (invented levels, no real data): 500 of each, 1,000 hidden by the chip
STUB = """() => {
  const N = 5000, sheet = [["id"]];
  for (let i = 1; i <= N; i++) sheet.push([i, 100 + i * 0.1, 1 + (i % 600) / 100, 0.9, 1.1, 1, 1000 + i, "DETECTED"]);
  const session = {
    view: async () => ({ counts: { kept: N, rows: N } }), qc: async () => ({ discarded: [] }), rows: async () => sheet,
    row: async () => ({ rt: 5.0, rt_lo: 4.9, rt_hi: 5.1, cells: [{ type: "sample", state: "detected", area: 1000, time: 0, apex_rt: 5.0 }], quality: null, ms2: null }),
    traces: async () => ({ xic: [], ms1: null, ms2: null }),
  };
  const rows = new Map(), subs = [];
  for (let i = 1; i <= N; i++) if ([2, 5, 8].includes(i % 10)) rows.set(i, { id: i, bg_class: "plasticiser", bg_ion: "invented ion [M+H]+", bg_list: "environment", bg_ppm: 1.2, bg_da: 0.0004, bg_reason: "blank fold 0.5 under 3, and a series of 4 members in the table",
    bg_level: i % 10 === 2 ? "mass" : i % 10 === 5 ? "mass+blank" : "mass+spectrum" });
  const bg = { st: "busy", why: "", state() { return this.st; }, entry: id => rows.get(id) || null, listen: f => subs.push(f) };
  bg.why = () => window.__bgwhy || "";
  window.__bg = { set(st) { bg.st = st; subs.forEach(f => f()); } };
  document.getElementById("avvio-errore")?.remove();      // the start-up notice of a site built without its .wasm files
  const host = document.createElement("div"); host.id = "ex-host"; host.style.cssText = "position:fixed;left:0;top:0;width:100%;height:100%;overflow:auto;background:var(--panel)"; document.body.appendChild(host);
  const gt = (k, p) => I18N.t(k, p);
  const h = PIPEBG.hooks(bg, gt);
  window.__mounted = window.PIPET.mount(host, { session, names: ["a"], gate: { ok: true, table: true }, say: e => String(e && e.message || e), cs: null, ppm: () => 10, pol: () => 1, formula: "", levels: null, identsOf: () => [], gt, bg, ...h });
}"""
SIZES = [("desktop 1280", 1280, 800, False), ("desktop 1440", 1440, 900, False), ("tablet landscape", 1180, 820, True), ("tablet portrait", 820, 1180, True)]
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        def fresh(w, h, touch):
            c = b.new_context(viewport={"width": w, "height": h}, reduced_motion="reduce", has_touch=touch, is_mobile=touch); pg = c.new_page()
            pg.on("pageerror", lambda e: errs.append(str(e))); pg.on("console", lambda m: errs.append(m.text) if m.type == "error" and not any(k in m.text for k in ("404", "engine start failed")) else None)      # the light test site holds no .wasm: its 404s and the engine start are not this table
            pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")
            one_load(pg); pg.goto(f"http://127.0.0.1:{PORT}/"); open_mzfinder(pg)
            pg.wait_for_function("window.PIPET && window.PIPEBG && window.TPRIGA", timeout=60000)
            pg.evaluate(STUB); pg.wait_for_selector("#ex-host #ft-t tbody tr", timeout=20000)
            return pg
        pg = fresh(1280, 800, False)
        chip = "#ex-host [data-kbg]"
        def grey():
            assert pg.get_attribute(chip, "aria-disabled") == "true" and pg.get_attribute(chip, "aria-pressed") == "false"
            assert "Checking" in pg.get_attribute(chip, "title"), pg.get_attribute(chip, "title")
            assert pg.evaluate("document.querySelector('#ex-host #ft-n').textContent.startsWith('5,000 of 5,000')")
        step("until the verdict is read the chip is grey with its reason and every row shows", grey)
        def off():
            pg.evaluate("() => { window.__bgwhy = 'the lists could not be read'; window.__bg.set('off'); }")
            assert pg.get_attribute(chip, "aria-disabled") == "true" and "the lists could not be read" in pg.get_attribute(chip, "title")
        step("a refusal of the engine greys the chip with the reason and hides nothing", off)
        def ready():
            pg.evaluate("() => window.__bg.set('ready')")
            lib.wait_for_js(pg, "document.querySelector('#ex-host [data-kbg]').getAttribute('aria-pressed') === 'true'")
            n = pg.evaluate("document.querySelector('#ex-host #ft-n').textContent")
            assert n.startswith("4,000 of 5,000") and "1,000 hidden as known background ions" in n, n
            assert pg.evaluate("window.FEATMAP.bg.ready === true")
        step("with the verdict the chip hides likely and spectrum rows, keeps the possible ones and says how many", ready)
        def column():
            heads = pg.evaluate("[...document.querySelectorAll('#ex-host #ft-t thead th')].map(t => t.textContent.trim())")
            assert any(h.startswith("Background") for h in heads), heads
            cells = pg.evaluate("[...document.querySelectorAll('#ex-host .ft-bg')].map(s => [s.textContent, s.title])")
            assert cells and all(c[0] == "possible" for c in cells), cells[:3]
            assert all(len(line) <= 60 for line in cells[0][1].split("\n")), cells[0][1]
            assert "plasticiser" in cells[0][1] and "environment" in cells[0][1] and "blank fold" in cells[0][1], cells[0][1]
        step("the column shows only possible rows now, with class, list and reason in the tooltip (lines of at most 60 characters)", column)
        def way_back():
            pg.click(chip)
            lib.wait_for_js(pg, "document.querySelector('#ex-host #ft-n').textContent.startsWith('5,000 of 5,000') && /shown that are known background/.test(document.querySelector('#ex-host #ft-n').textContent)")
            labels = pg.evaluate("[...new Set([...document.querySelectorAll('#ex-host .ft-bg')].map(s => s.textContent))].sort()")
            assert labels == ["likely", "possible", "spectrum matches"], labels
            pg.click(chip); lib.wait_for_js(pg, "/hidden as known background ions/.test(document.querySelector('#ex-host #ft-n').textContent)")
        step("the chip is the way back: off shows every row and the three labels, on hides them again", way_back)
        def export():
            def saved(kind):
                with pg.expect_download() as d: pg.evaluate(f"document.querySelector('#ex-host [data-x={kind}]').click()")
                return Path(d.value.path()).read_bytes()
            head = lambda: saved("csv").decode("utf-8-sig").split("\n")[0].strip()
            assert head() == "# filters: 1,000 hidden as known background ions", head()
            assert b"xl/worksheets/sheet2.xml" in saved("xlsx"), "the Excel file has the sheet Filters"
            pg.click(chip); lib.wait_for_js(pg, "document.querySelector('#ex-host [data-kbg]').getAttribute('aria-pressed') === 'false'"); assert head() == "# filters: none", head()
            pg.click(chip); lib.wait_for_js(pg, "document.querySelector('#ex-host [data-kbg]').getAttribute('aria-pressed') === 'true'")
        step("the export says how many rows the chip left out", export)
        def keyboard():
            pg.focus(chip); assert pg.evaluate("document.activeElement.dataset.kbg") == "1"
            pg.keyboard.press("Enter"); lib.wait_for_js(pg, "document.querySelector('#ex-host [data-kbg]').getAttribute('aria-pressed') === 'false'")
            pg.keyboard.press("Space"); lib.wait_for_js(pg, "document.querySelector('#ex-host [data-kbg]').getAttribute('aria-pressed') === 'true'")
        step("the keyboard reaches the chip and Enter and Space switch it", keyboard)
        def tab():
            pg.evaluate("() => window.FEATMAP.open(2)"); pg.wait_for_selector("#ex-host .tpt-tabs", timeout=20000)
            tabs = pg.evaluate("[...document.querySelectorAll('#ex-host .tpt-tabs button')].map(t => t.textContent.trim())")
            assert "Background" in tabs, tabs
            pg.click("#ex-host .tpt-tabs button[data-tab=bg]")
            lib.wait_for_js(pg, "/Level: possible/.test(document.querySelector('#ex-host .tpt-body').textContent) && /Reason: blank fold/.test(document.querySelector('#ex-host .tpt-body').textContent)")
        step("the open row has a tab Background with the level, the ion, the list, the error and the reason", tab)
        pg.context.close()
        for name, w, h, touch in SIZES:
            pg = fresh(w, h, touch); pg.evaluate("() => window.__bg.set('ready')")
            lib.wait_for_js(pg, "document.querySelector('#ex-host [data-kbg]').getAttribute('aria-pressed') === 'true'")
            def fit(name=name, w=w, touch=touch, pg=pg):
                box = pg.evaluate("(() => { const r = document.querySelector('#ex-host [data-kbg]').getBoundingClientRect(); return [r.width, r.height, r.right]; })()")
                assert box[2] <= w, (name, box)
                sc = pg.evaluate("[document.documentElement.scrollWidth, innerWidth, document.querySelector('#ex-host').scrollWidth, document.querySelector('#ex-host').clientWidth]")
                assert sc[0] <= sc[1] and sc[2] <= sc[3], (name, sc)
                assert box[1] >= (44 if touch else 24), (name, "touch target", box)
            step(f"{name}: the chip fits, nothing overflows sideways, the target is large enough", fit)
            pg.screenshot(path=str(tmp / f"{name.replace(' ', '-')}.png"))
            pg.context.close()
        step("no page error and no console error", lambda: (_ for _ in ()).throw(AssertionError(errs[:3])) if errs else None)
        b.close()
finally:
    srv.terminate()
bad = [s for s in steps if s[1] != "ok"]
for n, r in steps: print(("  ok " if r == "ok" else "  FAIL "), n, "" if r == "ok" else r)
print("screenshots:", tmp)
sys.exit(1 if bad else 0)
