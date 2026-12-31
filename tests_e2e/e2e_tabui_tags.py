"""Tabui, user tags on the rows of the Feature table (TP_Mine/js/37_feature_tags.js `PIPETAG`, TP_Mine/js/37_feature_table.js): the table is mounted with a stub session (its `tags`, `rows` and `view` stand in for
the engine, which `tests/test_feat_slots_wasm.py` and `crates/mzlab-feat/tests/tags_view.rs` prove): a right-click on a row opens the menu, a new tag is sent to the session and the Tags column and the
filter «With / Without tag» appear, the rule `tag` and the `tags` key ride in the spec, Remove and Undo work, the button «Tag open row…» does the same from the keyboard, Escape closes the menu, and a table
without tags has no filter and no tag in its spec. Run from the repo root: python3 tests_e2e/e2e_tabui_tags.py"""
# covers: TP_Mine/js/37_feature_tags.js
import json, os, subprocess, sys, tempfile, urllib.request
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
  window.__specs = []; window.__ops = [];
  const ROWS = [[1, 301.1, 5.0], [2, 302.1, 6.0], [3, 303.1, 7.0]];
  const read = t => { try { return JSON.parse(t); } catch (_) { return { tags: {}, log: [] }; } };
  const session = {
    sha: "e2e-tags",
    view: async () => ({ counts: { kept: 3, rows: 3 } }), qc: async () => ({ discarded: [] }),
    rows: async spec => {
      window.__specs.push(spec); const s = JSON.parse(spec), tags = s.tags || {}, rule = (s.filter || []).find(r => r.rule === "tag");
      const keep = ROWS.filter(r => !rule || (((tags[r[0]] || []).includes(rule.word)) === rule.has));
      const head = ["id", "mz", "rt", "lo", "hi", "z", "a area", "a state", ...(Object.keys(tags).length ? ["tags"] : [])];
      return [head, ...keep.map(r => [r[0], r[1], r[2], r[2] - .1, r[2] + .1, 1, 1000, "DETECTED", ...(Object.keys(tags).length ? [(tags[r[0]] || []).join(";")] : [])])];
    },
    tags: async req => {
      const q = JSON.parse(req); window.__ops.push(q.op + ":" + (q.word || "")); const d = read(q.doc); d.log = d.log || [];
      if (q.op === "add" || q.op === "remove") {
        if (!/^[^\\s,"\\\\]{1,32}$/.test(q.word)) throw new Error("err.tags.word");
        const w = d.tags[q.id] || []; const had = w.includes(q.word);
        if (q.op === "add" && !had) { d.tags[q.id] = [...w, q.word].sort(); d.log.push({ actor: q.actor, id: q.id, op: "add", word: q.word }); }
        if (q.op === "remove" && had) { d.tags[q.id] = w.filter(x => x !== q.word); if (!d.tags[q.id].length) delete d.tags[q.id]; d.log.push({ actor: q.actor, id: q.id, op: "remove", word: q.word }); }
      } else if (q.op === "undo" && d.log.length) {
        const e = d.log.pop(), w = d.tags[e.id] || [];
        d.tags[e.id] = e.op === "add" ? w.filter(x => x !== e.word) : [...w, e.word].sort(); if (!d.tags[e.id].length) delete d.tags[e.id];
      }
      return JSON.stringify({ log: d.log, schema: "tags/1", tags: d.tags });
    },
    row: async () => ({ rt: 5.0, rt_lo: 4.9, rt_hi: 5.1, cells: [{ type: "sample", state: "detected", area: 1000, time: 0, apex_rt: 5.0 }], quality: null, ms2: null }),
    traces: async () => ({ xic: [], ms1: null, ms2: null }),
  };
  const host = document.createElement("div"); host.id = "tg-host"; host.style.cssText = "position:fixed;left:0;top:0;width:100%;max-width:1000px;height:100%;overflow:auto;background:var(--panel)"; document.body.appendChild(host);
  window.PIPET.mount(host, { session, names: ["a"], gate: { ok: true, table: true }, say: e => String(e && e.message || e), cs: null, ppm: () => 10, pol: () => 1, formula: "", levels: null, identsOf: () => [] });
}"""
rows = "[...document.querySelectorAll('#tg-host #ft-t tbody tr.clk')].map(tr => tr.dataset.id).join()"
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); c = b.new_context(viewport={"width": 1100, "height": 900}, reduced_motion="reduce"); pg = c.new_page()
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');localStorage.removeItem('mzlab.tags.e2e-tags');}catch(_){}")
        one_load(pg); pg.goto(f"http://127.0.0.1:{PORT}/"); open_mzfinder(pg)
        pg.wait_for_function("window.PIPET && window.PIPETAG && window.TPRIGA", timeout=60000)
        pg.evaluate(STUB); pg.wait_for_selector("#tg-host #ft-t tbody tr.clk", timeout=20000)
        def none():
            assert pg.evaluate(rows) == "1,2,3"
            assert pg.locator("#tg-host #ft-tagf").is_hidden(), "the tag filter shows only once a tag exists"
            assert "tags" not in json.loads(pg.evaluate("window.__specs[window.__specs.length - 1]")), "a table without tags writes no `tags` key"
            assert pg.locator("#tg-host #ft-tagb").is_disabled(), "no row is open"
        step("a table without tags has no filter, no tags key and the button waits for an open row", none)
        def advanced():
            trigger = pg.locator("#tg-host #ft-moreb")
            chip = pg.locator("#tg-host [data-fc=det]")
            cue = trigger.locator("span")
            for width, theme, zoom in [(1440, "light", 1), (1024, "dark", 1.25), (768, "light", 1.25)]:
                pg.set_viewport_size({"width": width, "height": 900})
                pg.evaluate("([t,z])=>{document.documentElement.dataset.theme=t;document.documentElement.style.zoom=z}", [theme, zoom])
                chip.press("Space")
                assert chip.get_attribute("aria-pressed") == "true" and cue.is_hidden()
                chip.press("Space")
                size = "()=>['.ft-bar','#ft-moreb','#ft-t tbody tr'].map(s=>{const e=document.querySelector('#tg-host '+s);return [e.offsetWidth,e.offsetHeight]})"
                before = pg.evaluate(size)
                trigger.press("Space")
                pg.fill("#tg-host #ft-det", "3")
                trigger.press("Space")
                assert trigger.get_attribute("aria-expanded") == "false" and cue.is_visible()
                assert trigger.evaluate("b=>b===document.activeElement")
                assert trigger.get_attribute("aria-label") == "More filters, active"
                assert pg.evaluate(size) == before and pg.evaluate(rows) == "1,2,3"
                trigger.press("Enter")
                pg.fill("#tg-host #ft-det", "")
                assert cue.is_hidden() and trigger.get_attribute("aria-label") is None
                for field in ("rt0", "rt1", "mz0", "mz1"):
                    bound = pg.locator("#tg-host #ft-" + field)
                    bound.fill("0")
                    assert cue.is_visible()
                    bound.fill("")
                    assert cue.is_hidden()
                trigger.press("Space")
            pg.set_viewport_size({"width": 1100, "height": 900})
            pg.evaluate("document.documentElement.style.zoom=''")
        step("advanced filter status survives collapse independently of chips, clears and includes zero bounds", advanced)
        def menu():
            pg.click("#tg-host #ft-t tbody tr[data-id='2']", button="right"); pg.wait_for_selector(".ft-tagm:not([hidden])")
            assert pg.evaluate("document.activeElement.getAttribute('aria-label')") == "New tag", "the field takes the focus"
            pg.fill(".ft-tagm input", "check"); pg.keyboard.press("Enter")
            lib.wait_for_js(pg, "document.querySelector('.ft-tagm').hidden && !document.querySelector('#tg-host #ft-tagf').hidden")
        step("right-click opens the menu; a new tag closes it and shows the filter", menu)
        def column():
            lib.wait_for_js(pg, "[...document.querySelectorAll('#tg-host #ft-t thead th')].some(t => t.textContent.trim().startsWith('Tags'))")
            lib.wait_for_js(pg, "[...document.querySelectorAll('#tg-host #ft-t tbody tr.clk')].some(tr => tr.lastElementChild.textContent.trim())")      # the column comes first, its words with the answer of the engine
            cells = pg.evaluate("[...document.querySelectorAll('#tg-host #ft-t tbody tr.clk')].map(tr => tr.lastElementChild.textContent.trim())")
            assert cells == ["", "check", ""], cells
            spec = json.loads(pg.evaluate("window.__specs[window.__specs.length - 1]")); assert spec["tags"] == {"2": ["check"]}, spec
        step("the Tags column shows the word and the spec carries it", column)
        def filt():
            pg.select_option("#tg-host #ft-tagw", "check")
            lib.wait_for_js(pg, rows + " === '2'")
            spec = json.loads(pg.evaluate("window.__specs[window.__specs.length - 1]")); assert {"rule": "tag", "word": "check", "has": True} in spec["filter"], spec
            pg.select_option("#tg-host #ft-tagh", "not"); lib.wait_for_js(pg, rows + " === '1,3'")
            pg.select_option("#tg-host #ft-tagw", ""); lib.wait_for_js(pg, rows + " === '1,2,3'")
        step("the filter keeps the rows with or without the tag (the rule `tag` of the spec)", filt)
        def keyboard():
            pg.click("#tg-host #ft-t tbody tr[data-id='1']"); pg.wait_for_selector("#tg-host .tpt-tabs", timeout=20000)
            assert pg.locator("#tg-host #ft-tagb").is_enabled()
            pg.focus("#tg-host #ft-tagb"); pg.keyboard.press("Enter"); pg.wait_for_selector(".ft-tagm:not([hidden])")
            assert "Tags of row 1" in pg.inner_text(".ft-tagm") and "Add “check”" in pg.inner_text(".ft-tagm")
            pg.click('.ft-tagm button[data-a="add"][data-w="check"]')
            lib.wait_for_js(pg, "document.querySelector('.ft-tagm').hidden")
            assert pg.evaluate("window.__ops").count("add:check") == 2
        step("«Tag open row…» does the same from the keyboard, with the words of the table offered", keyboard)
        def remove_undo():
            pg.click("#tg-host #ft-t tbody tr[data-id='2']", button="right"); pg.wait_for_selector(".ft-tagm:not([hidden])")
            pg.click('.ft-tagm button[data-a="remove"][data-w="check"]')
            lib.wait_for_js(pg, "[...document.querySelectorAll('#tg-host #ft-t tbody tr.clk')].map(tr => tr.lastElementChild.textContent.trim()).join('|') === 'check||'")
            pg.click("#tg-host #ft-t tbody tr[data-id='3']", button="right"); pg.wait_for_selector(".ft-tagm:not([hidden])")
            pg.click('.ft-tagm button[data-a="undo"]')
            lib.wait_for_js(pg, "[...document.querySelectorAll('#tg-host #ft-t tbody tr.clk')].map(tr => tr.lastElementChild.textContent.trim()).join('|') === 'check|check|'")
        step("Remove takes a tag off and Undo takes the last edit back", remove_undo)
        def esc():
            pg.click("#tg-host #ft-t tbody tr[data-id='3']", button="right"); pg.wait_for_selector(".ft-tagm:not([hidden])")
            pg.keyboard.press("Escape"); lib.wait_for_js(pg, "document.querySelector('.ft-tagm').hidden")
            pg.click("#tg-host #ft-t tbody tr[data-id='3']", button="right"); pg.fill(".ft-tagm input", "two words"); pg.click('.ft-tagm button[data-a="new"]')
            lib.wait_for_js(pg, "/err.tags.word/.test(document.querySelector('#tg-host #ft-why').textContent)")
        step("Escape closes the menu and a bad word is reported, not saved", esc)
        def kept():
            assert json.loads(pg.evaluate("localStorage.getItem('mzlab.tags.e2e-tags')"))["tags"] == {"1": ["check"], "2": ["check"]}
        step("the tags are kept for this table in the browser", kept)
        b.close()
finally:
    srv.terminate()
step("no page error", lambda: (_ for _ in ()).throw(AssertionError(errs[:3])) if errs else None)
for s in steps: print("  ", s)
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
