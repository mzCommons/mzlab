"""Tabui, «Compare with table» of the Feature table (TP_Mine/js/37_feature_diff.js `PIPEDIFF`, TP_Mine/js/37_feature_table.js): the table is mounted with a stub session (its `diff`, `rows` and
`view` stand in for the engine, which `tests/test_tablediff_wasm.py`, `crates/mzlab-feat/tests/tablediff.rs` and the app test prove): picking a `.mzfeat` sends its bytes to the session, one chip per
class shows its count, a chip keeps only the rows of this table in that class and a second click shows them all again, the gained rows are counted but their chip is off, the recipe values that
differ are named, × closes the comparison, and an error of the engine is shown. Run from the repo root: python3 tests_e2e/e2e_tabui_diff.py"""
# covers: TP_Mine/js/37_feature_diff.js, TP_Mine/lazy/feature-diff.js, docs/schemi/tablediff-1.json
import os, subprocess, sys, tempfile, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401,E402
from lib import open_mzfinder, one_load  # noqa: E402
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:700]))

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
STUB = """() => {
  window.__diffs = [];
  const ROWS = [[1, 301.1, 5.0], [2, 302.1, 6.0], [3, 303.1, 7.0], [4, 304.1, 8.0]];
  const C = (o) => Object.assign({ kept: 0, moved: 0, gained: 0, lost: 0, split: 0, merged: 0, regrouped: 0, blank_changed: 0 }, o);
  const DOC = { schema: "tablediff/1", a: { rows: 4, files: 1 }, b: { rows: 5, files: 1 }, same_files: true, counts: C({ kept: 2, lost: 1, split: 1, gained: 1 }),
    rows: { a: C({ kept: 2, lost: 1, split: 1 }), b: C({ kept: 2, split: 2, gained: 1 }) }, area_change: { pairs: 2, median_pct: -12.5 },
    recipe_diff: [{ name: "align.ion.ppm", a: "5.0", b: "8.0" }],
    groups: [{ class: "lost", a: [1], b: [] }, { class: "kept", a: [2], b: [1] }, { class: "split", a: [3], b: [2, 3] }, { class: "kept", a: [4], b: [4] }, { class: "gained", a: [], b: [5] }] };
  const session = {
    sha: "e2e-diff",
    view: async () => ({ counts: { kept: 4, rows: 4 } }), qc: async () => ({ discarded: [] }),
    rows: async () => [["id", "mz", "rt", "lo", "hi", "z", "a area", "a state"], ...ROWS.map(r => [r[0], r[1], r[2], r[2] - .1, r[2] + .1, 1, 1000, "DETECTED"])],
    tags: async () => JSON.stringify({ log: [], schema: "tags/1", tags: {} }),
    diff: async (bytes, params) => { window.__diffs.push([bytes.length, params]); if (bytes.length === 3) throw new Error("err.tablediff.files"); return JSON.stringify(DOC); },
    row: async () => ({ rt: 5.0, rt_lo: 4.9, rt_hi: 5.1, cells: [{ type: "sample", state: "detected", area: 1000, time: 0, apex_rt: 5.0 }], quality: null, ms2: null }),
    traces: async () => ({ xic: [], ms1: null, ms2: null }),
  };
  const host = document.createElement("div"); host.id = "df-host"; host.style.cssText = "position:fixed;z-index:2147483000;left:0;top:0;width:100%;max-width:1000px;height:100%;overflow:auto;background:var(--panel)"; document.body.appendChild(host);
  window.PIPET.mount(host, { session, names: ["a"], gate: { ok: true, table: true }, say: e => String(e && e.message || e), cs: null, ppm: () => 10, pol: () => 1, formula: "", levels: null, identsOf: () => [] });
}"""
rows = "[...document.querySelectorAll('#df-host #ft-t tbody tr.clk')].map(tr => tr.dataset.id).join()"
chips = "[...document.querySelectorAll('#df-host #ft-diff [data-dc]')].map(b => b.textContent.trim() + (b.disabled ? '(off)' : '')).join('|')"
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); c = b.new_context(viewport={"width": 1100, "height": 900}, reduced_motion="reduce"); pg = c.new_page()
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")
        one_load(pg); pg.goto(f"http://127.0.0.1:{PORT}/"); open_mzfinder(pg)
        pg.wait_for_function("window.PIPET && window.PIPEDIFF && window.TPRIGA", timeout=60000)
        pg.evaluate(STUB); pg.wait_for_selector("#df-host #ft-t tbody tr.clk", timeout=20000)
        def closed():
            assert pg.evaluate(rows) == "1,2,3,4"
            assert not pg.locator("#df-host #ft-diff").count(), "comparison UI waits for a file"
            assert not pg.evaluate("performance.getEntriesByType('resource').some(r => r.initiatorType==='script' && r.name.endsWith('/lazy/feature-diff.js'))")
            assert pg.locator("#df-host #ft-diffb").is_enabled()
        step("before a table is picked the bar of classes is hidden", closed)
        def picked():
            with pg.expect_file_chooser() as fc: pg.click("#df-host #ft-diffb")
            fc.value.set_files({"name": "other_run.mzfeat", "mimeType": "application/octet-stream", "buffer": b"MZFEAT"})
            pg.wait_for_selector("#df-host #ft-diff:not([hidden])")
            assert pg.evaluate("window.__diffs") == [[6, '{"list_kept":1}']], pg.evaluate("window.__diffs")
            assert pg.evaluate(chips) == "Lost 1|Gained 1(off)|Split 1|Kept 2", pg.evaluate(chips)
            text = pg.inner_text("#df-host #ft-diff")
            assert "vs other_run.mzfeat" in text and "area -12.5%" in text and "1 recipe value differs" in text, text
            assert "align.ion.ppm: 5.0 → 8.0" in pg.get_attribute("#df-host #ft-diff span[title*='align']", "title")
        step("a picked table gives one chip per class, the area change and the recipe values that differ", picked)
        def filt():
            pg.evaluate("window.markers = []; window.addEventListener('featmap', () => markers.push(FEATMAP.rows().map(r => r.id)))")
            pg.click("#df-host #ft-diff [data-dc='lost']"); lib.wait_for_js(pg, rows + " === '1'")
            assert pg.get_attribute("#df-host #ft-diff [data-dc='lost']", "aria-pressed") == "true"
            pg.click("#df-host #ft-diff [data-dc='kept']"); lib.wait_for_js(pg, rows + " === '2,4'")
            assert pg.get_attribute("#df-host #ft-diff [data-dc='lost']", "aria-pressed") == "false"
            pg.click("#df-host #ft-diff [data-dc='kept']"); lib.wait_for_js(pg, rows + " === '1,2,3,4'")
            assert pg.evaluate("markers") == [[1], [2, 4], [1, 2, 3, 4]]
        step("a chip keeps the rows of its class, another chip moves, a second click shows all", filt)
        def close():
            pg.click("#df-host #ft-diff [data-dc='split']"); lib.wait_for_js(pg, rows + " === '3'")
            pg.click("#df-host #ft-diff [data-dx]"); lib.wait_for_js(pg, rows + " === '1,2,3,4'")
            assert pg.locator("#df-host #ft-diff").is_hidden()
            assert pg.evaluate("markers.slice(-2)") == [[3], [1, 2, 3, 4]]
        step("× closes the comparison and shows every row again", close)
        def error():
            with pg.expect_file_chooser() as fc: pg.click("#df-host #ft-diffb")
            fc.value.set_files({"name": "x.mzfeat", "mimeType": "application/octet-stream", "buffer": b"BAD"})
            lib.wait_for_js(pg, "/err.tablediff.files/.test(document.querySelector('#df-host #ft-why').textContent)")
            assert pg.locator("#df-host #ft-diff").is_hidden() and pg.locator("#df-host #ft-diffb").is_enabled()
        step("an error of the engine is shown and the button works again", error)
        def detached():
            assert pg.evaluate("""async () => {
                const mod = await import(new URL('mzfinder/lazy/feature-diff.js', window.QTOOLS.ctx.base).href);
                const box = document.createElement('div'); box.innerHTML = '<div class="ft-bar"></div>';
                document.body.append(box);
                let calls = 0;
                const view = mod.mount(box, {session:{diff: () => { calls++; }}});
                const pending = view.compare({arrayBuffer: async () => new ArrayBuffer(8)});
                box.remove(); await pending;
                return calls === 0;
            }""")
        step("a closed table stops before dispatching its comparison", detached)
        b.close()
finally:
    srv.terminate()
step("no page error", lambda: (_ for _ in ()).throw(AssertionError(errs[:3])) if errs else None)
for s in steps: print("  ", s)
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
