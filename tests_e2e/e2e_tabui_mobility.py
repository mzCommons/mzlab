"""Tabui, ion mobility and CCS of the rows of the Feature table (TP_Mine/js/37_feature_mobility.js `PIPEMOB`, TP_Mine/js/37_feature_table.js): the table is mounted with a stub session and a stub
`api/mobility` (the engine is proved by `crates/mzlab-feat/tests/row_mobility.rs`, `tests/test_feat_slots_wasm.py` and the CLI tests): the button is grey with its reason until a file with mobility is open in
Data, then it asks in parts, sends the charge typed, shows the columns, says what is missing and puts the document in the spec. Run from the repo root: python3 tests_e2e/e2e_tabui_mobility.py"""
# covers: TP_Mine/js/37_feature_mobility.js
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
STUB = """() => {
  window.__specs = []; window.__req = []; window.__q = [];
  const ROWS = [[1, 301.1, 5.0, 1], [2, 302.1, 6.0, 0], [3, 303.1, 7.0, 1]];
  const session = {
    sha: "e2e-mob",
    view: async () => ({ counts: { kept: 3, rows: 3 } }), qc: async () => ({ discarded: [] }),
    rows: async spec => {
      window.__specs.push(spec); const m = JSON.parse(spec).mobility, cell = id => { const r = m.rows[id]; return r ? [r.mob, r.width, r.ccs] : [null, null, null]; };
      return [["id", "mz", "rt", "lo", "hi", "z", "a area", "a state", ...(m ? ["mobility_k0", "mobility_width", "ccs"] : [])],
        ...ROWS.map(r => [r[0], r[1], r[2], r[2] - .1, r[2] + .1, r[3], 1000, "DETECTED", ...(m ? cell(r[0]) : [])])];
    },
    mobility: async req => {
      const q = JSON.parse(req); window.__req.push(q);
      if (q.op === "ask") return JSON.stringify({ files: [{ file: 0, name: "a.mzML", ions: ROWS.map(r => [r[0], r[1], r[2] - .1, r[2] + .1, r[3] || q.z]) }, { file: 1, name: "b.mzML", ions: [[9, 400, 1, 2, 1]] }] });
      if (q.op === "parts") return JSON.stringify({ files: [{ file: 0, name: "a.mzML", ions: [[32, 301.1, 4.9, 5.1, 1], [33, 301.1, 4.9, 5.1, 1, null, 1.2], [34, 301.1, 4.9, 5.1, 1, 1.2, null]] }] });
      if (q.op === "split") return JSON.stringify({ mobility: { schema: "row-mobility/1", unit: "k0", files: ["a.mzML", "b.mzML"], missing: {}, rows: { 1: { mob: 1.1, width: .02, ccs: 201, z: 1, file: 0 } }, empty: 2, split: window.__one ? {} : { 1: [1, 2] }, whole: [3] }, table: window.__one ? null : btoa("MZFEAT01") });
      const rows = {}; for (const a of q.answers) for (const r of a.answer ? JSON.parse(a.answer).rows : []) rows[r[0]] = { mob: r[1], width: r[2], ccs: r[3], z: r[3] ? 1 : 0, file: 0, ...(r[3] ? {} : { why: "charge" }) };
      return JSON.stringify({ schema: "row-mobility/1", unit: "k0", files: ["a.mzML", "b.mzML"], missing: { 1: "err.cli.file" }, rows, empty: 1 });
    },
    row: async () => ({ rt: 5.0, rt_lo: 4.9, rt_hi: 5.1, cells: [{ type: "sample", state: "detected", area: 1000, time: 0, apex_rt: 5.0 }], quality: null, ms2: null }),
    traces: async () => ({ xic: [], ms1: null, ms2: null }),
  };
  const real = window.fetch;
  window.fetch = (u, o) => {
    if (!String(u).startsWith("api/mobility?")) return real(u, o);
    const q = new URLSearchParams(String(u).split("?")[1]); window.__q.push(q.get("k")); window.__more = [q.get("tops"), q.get("area")];
    return Promise.resolve(new Response(JSON.stringify({ schema: "mobility-rows/1", unit: "k0", rows: JSON.parse(q.get("ions")).map(i => [i[0], 1 + i[0] / 10, 0.02, i[4] ? 200 + i[0] : null]) })));
  };
  const host = document.createElement("div"); host.id = "tg-host"; host.style.cssText = "position:fixed;z-index:2147483000;left:0;top:0;width:100%;max-width:1000px;height:100%;overflow:auto;background:var(--panel)"; document.body.appendChild(host);
  window.__mount = (more, box = host) => window.PIPET.mount(box, { session, names: ["a", "b"], ...more, gate: { ok: true, table: true }, say: e => String(e && e.message || e), cs: null, ppm: () => 10, pol: () => 1, formula: "", levels: null, identsOf: () => [] });
  window.__mount({ reopen: (bytes, doc) => { window.__new = [new TextDecoder().decode(bytes), doc]; } });
}"""
B = "#tg-host #ft-mobb"
spec = "JSON.parse(window.__specs[window.__specs.length - 1])"
column = """name => { const i = [...document.querySelectorAll('#tg-host #ft-t thead th')].findIndex(t => t.textContent.trim().startsWith(name)); return i < 0 ? null : [...document.querySelectorAll('#tg-host #ft-t tbody tr.clk')].map(tr => tr.children[i].textContent.trim()); }"""
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); c = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce"); pg = c.new_page()
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")
        one_load(pg); pg.goto(f"http://127.0.0.1:{PORT}/"); open_mzfinder(pg)
        pg.wait_for_function("window.PIPET && window.PIPEMOB && window.TPRIGA", timeout=60000)
        pg.evaluate(STUB); pg.wait_for_selector("#tg-host #ft-t tbody tr.clk", timeout=20000)
        def grey():
            assert pg.get_attribute(B, "aria-disabled") == "true" and "Open in Data" in pg.get_attribute(B, "title"), pg.get_attribute(B, "title")
            pg.click(B, force=True); assert "Open in Data" in pg.inner_text("#tg-host #ft-mobs"), "a press says the reason too"
            assert not pg.evaluate("window.__req.length") and "mobility" not in pg.evaluate(spec)
        step("without a file with mobility in Data the button is grey and says why", grey)
        def read():
            pg.evaluate("E.files.push({ k: 7, file: 'A.mzML', ims: { unit: 'k0' } })")
            pg.mouse.move(1200, 850); pg.hover(B); assert pg.get_attribute(B, "aria-disabled") == "false"
            pg.click(B); lib.wait_for_js(pg, "'mobility' in " + spec)
            lib.wait_for_js(pg, "(" + column + ")('CCS') !== null")
            assert pg.evaluate("window.__q") == ["7"], "the slot of the file by its name"
            assert pg.evaluate(column, "CCS") == ["201.0", "–", "203.0"], pg.evaluate(column, "CCS")
            assert pg.evaluate(column, "Mobility") == ["1.1000", "1.2000", "1.3000"]
            t = pg.inner_text("#tg-host #ft-mobs")
            assert "3 rows with a mobility, 1 without" in t and "1 have no charge" in t and "b.mzML: not open in Data" in t, t
            assert "No charge" in pg.get_attribute("#tg-host #ft-t tbody tr[data-id='2'] span[title^='No charge']", "title")
        step("the columns come from the engine, a row without charge says why, a file not open is named", read)
        def charge():
            pg.fill("#tg-host #ft-mobz", "1.5"); pg.click(B); assert "whole number" in pg.inner_text("#tg-host #ft-mobs")
            pg.fill("#tg-host #ft-mobz", "1"); pg.focus(B); pg.keyboard.press("Enter")
            lib.wait_for_js(pg, "((" + column + ")('CCS') || [])[1] === '202.0'")
            assert pg.evaluate("window.__req[window.__req.length - 1].z") == 1
        step("the charge typed is for the rows that have none", charge)
        def isomers():
            I = "#tg-host #ft-mobi"
            assert pg.locator("#tg-host #ft-mobu").is_hidden() and pg.locator("#tg-host #ft-mobd").is_hidden(), "nothing to undo yet"
            pg.evaluate("void (window.__one = true)"); pg.click(I); lib.wait_for_js(pg, "/no ion has two/.test(document.querySelector('#tg-host #ft-mobs').textContent)")
            assert pg.evaluate("window.__new") is None and pg.locator(I).is_enabled(), "one top everywhere: the table stays"
            pg.evaluate("void (window.__one = false, window.__req = [])"); pg.focus(I); pg.keyboard.press("Enter"); lib.wait_for_js(pg, "!!window.__new")
            assert pg.evaluate("window.__req.map(r => r.op)") == ["ask", "parts", "split"] and pg.evaluate("window.__more") == [None, "1"]
            r = pg.evaluate("window.__req[2]"); assert r["parts"][0]["file"] == 0 and r["answers"][1]["error"] == "err.cli.file", r
            assert pg.evaluate("window.__new[0]") == "MZFEAT01", "the bytes of the engine"
            # the new table: its document is there from the start, with the two buttons
            pg.evaluate("window.__did = []; document.querySelector('#tg-host').replaceChildren(); window.__mount({ split: { doc: window.__new[1], undo: () => window.__did.push('undo'), save: () => window.__did.push('save') } })")
            lib.wait_for_js(pg, "(" + column + ")('CCS') !== null")
            t = pg.inner_text("#tg-host #ft-mobs"); assert "1 split into 2" in t and "1 with isomers left whole" in t, t
            assert "mobility" in pg.evaluate(spec) and pg.locator(I).is_hidden()
            pg.click("#tg-host #ft-mobd"); pg.click("#tg-host #ft-mobu"); assert pg.evaluate("window.__did") == ["save", "undo"]
        step("«Split isomers» reads twice and hands over the new table; the new table opens with its mobility, Undo and Save", isomers)
        def stopped():
            pg.evaluate("void (window.fetch = () => new Promise(() => {}))"); pg.click(B); pg.wait_for_selector("#tg-host #ft-mobx:not([hidden])")
            pg.click("#tg-host #ft-mobx"); assert pg.inner_text("#tg-host #ft-mobs") == "Stopped" and pg.locator(B).is_enabled() and pg.locator("#tg-host #ft-mobx").is_hidden()
        step("Stop gives the button back", stopped)
        shot = os.environ.get("MZLAB_SHOT")
        if shot: pg.evaluate("document.querySelectorAll('#pipe').forEach(x => x.id = ''); const g = document.querySelector('#tg-host'); g.id = 'pipe'; g.style.zIndex = 99; g.style.maxWidth = 'none'; g.querySelector('#ft-mobs').textContent = '3 rows with a mobility, 1 without; b.mzML: not open in Data'"); pg.screenshot(path=shot)
        b.close()
finally:
    srv.terminate()
step("no page error", lambda: (_ for _ in ()).throw(AssertionError(errs[:3])) if errs else None)
for s in steps: print("  ", s)
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
