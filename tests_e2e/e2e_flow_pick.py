"""The menu «Add step» of the Flow canvas: a checkbox per analysis and «Select all», the ticked steps added together (wired, in order, one Undo), the ones the open files or a missing file
do not allow grey with the reason in words, the ones of the plan ticked already. The open files and the installed libraries are invented here (`FLOW.openFiles`, `LIB.call`).
Run from the repo root: python3 tests_e2e/e2e_flow_pick.py"""  # covers: flow/lazy/flow-pick.js, flow/lazy/flow-ready.js, flow/lazy/flow-shell.js
import socket, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib import free_port, wait_for_js; PORT = free_port()
from lib_flow import MSP, pick_row, template
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))

FILES = """([hr, ms2]) => { FLOW.openFiles = () => ['a', 'b'].map(n => ({ file: n + '.mzML', kind: 'full', polarity: 'positive', ms1: 40, ms2: ms2 ? 25 : 0, prof1: { hr } }));
  FLOW.current.refresh(null, true); }"""
LIBRARIES = """n => { LIB.call = async () => ({ text: JSON.stringify({ libraries: Array.from({ length: n }, (_, k) => ({ id: 'f:' + k, name: 'pack' + k + '.mzlib', sha256: String(k).repeat(64), bytes: 9, version: '1' })) }) }); }"""
IDS = "() => FLOW.current.plan.steps.map(s => s.step.split('@')[0])"
tmp = Path(tempfile.mkdtemp()); site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(2000):
    try: socket.create_connection(("127.0.0.1", PORT), timeout=1).close(); break
    except OSError: pass
errs = []
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        def opened(w=1280, h=800, **k):
            pg = b.new_context(viewport={"width": w, "height": h}, reduced_motion="reduce", **k).new_page(); pg.on("pageerror", lambda e: errs.append(str(e)))
            pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector('#nav button[data-v="flow"]', timeout=120000); pg.click('#nav button[data-v="flow"]')
            pg.wait_for_selector(".fl-add", timeout=60000); wait_for_js(pg, "typeof FLOW.samplesReady === 'function' && typeof FLOW.openFiles === 'function' && !!FLOW.parentText", 60000)
            template(pg, "table"); pg.evaluate(LIBRARIES, 0); pg.evaluate(FILES, [True, True])
            return pg
        pg = opened()
        def menu(col="identify"):
            pg.click(f'.fl-add[data-add="{col}"]'); pg.wait_for_selector(".flx-pick"); wait_for_js(pg, "!document.querySelector('.flx-pick').textContent.includes('Looking for')")
        why = lambda name: pick_row(pg, name).locator("small").inner_text()
        off = lambda name: pick_row(pg, name).locator("[data-pick]").get_attribute("aria-disabled") == "true"
        on = lambda name: pick_row(pg, name).locator("[data-pick]").is_checked()
        button = lambda: pg.locator(".flx-pick-foot button")

        def reasons():
            menu()
            assert not off("Molecular formulas") and why("Molecular formulas").startswith("Suggest formulas")
            assert off("Match to a spectral library") and why("Match to a spectral library") == "Needs a spectral library."
            assert why("Regulatory lists") == "Needs a spectral library and a regulatory list." and why("Transformation products") == "Needs the parent molecule."
            pick_row(pg, "Confidence level").locator("[data-pick]").focus(); pg.keyboard.press("Space"); assert not on("Confidence level"), "a grey step cannot be ticked"
            assert button().is_disabled() and pg.locator('.flx-pick [data-give="library"]').count() == 1, "one button for a file, not one for each step that needs it"
            pg.keyboard.press("Escape"); assert pg.evaluate("document.activeElement.dataset.add") == "identify" and pg.locator(".flx-pick").count() == 0
            pg.evaluate(FILES, [False, True]); menu(); assert why("Molecular formulas") == "Needs high-resolution files."; pg.keyboard.press("Escape")
            pg.evaluate(FILES, [True, False]); menu(); assert why("Match to a spectral library") == "No MS2 spectra in the open files." == why("Formulas from fragments") and not off("Molecular formulas"); pg.keyboard.press("Escape")
            pg.evaluate(FILES, [True, True])
        step("a step that cannot be added is grey and says what is missing: a file, or what the open files do not hold", reasons)

        def together():
            before = pg.evaluate(IDS); menu(); pg.locator(".flx-pick-all input").first.check()
            assert on("Molecular formulas") and on("Formulas from fragments") and not on("Confidence level")
            assert button().inner_text() == "Add 3 steps" and "Read MS2 spectra" in pg.inner_text(".flx-pick-foot p"), pg.inner_text(".flx-pick-foot")
            button().click(); wait_for_js(pg, "document.querySelector('#flx-live').textContent.includes('Added 3 steps.')")
            assert pg.evaluate(IDS) == [*before, "formula.ms1", "spectra.ms2", "formula.ms2"] and pg.evaluate("FLOW.current.problems") == []
            menu(); assert off("Molecular formulas") and on("Molecular formulas") and why("Molecular formulas") == "Already in the plan."; pg.keyboard.press("Escape")
            pg.click('#flx-live button:has-text("Undo")'); assert pg.evaluate(IDS) == before, "one Undo takes all of them away"
        step("«Select all» adds every step that can be added, wired and in order; one Undo removes them", together)

        def given():
            menu(); pg.set_input_files('.flx-pick [data-give="library"]', files=[MSP]); wait_for_js(pg, "document.activeElement.dataset.pick === 'match'")
            assert on("Match to a spectral library") and "mine.msp" in why("Match to a spectral library") and why("Regulatory lists") == "Needs a regulatory list."
            pick_row(pg, "Confidence level").locator("[data-pick]").check()
            pick_row(pg, "Match to a spectral library").locator("[data-pick]").uncheck(); assert not on("Confidence level"), "what needed it is cleared with it"
            pick_row(pg, "Confidence level").locator("[data-pick]").check(); assert on("Match to a spectral library"), "what it needs is ticked with it"
            pg.keyboard.press("Enter"); wait_for_js(pg, "document.querySelector('#flx-live').textContent.includes('Added 2 steps.')")
            plan = pg.evaluate("FLOW.current.plan"); at = {s["step"].split("@")[0]: s for s in plan["steps"]}
            assert at["table.match"]["in"]["library"] == ["file:mine.msp"] and at["annot.level"]["in"]["candidates"] == [at["table.match"]["id"] + ".hits"], plan
            assert next(f for f in plan["inputs"] if f["name"] == "mine.msp")["sha256"] and pg.evaluate("FLOW.current.samplesJson['mine.msp']").startswith("NAME: Invented A")
            pg.evaluate("FLOW.current.undo()")
        step("a file given in the menu unlocks the steps that need it; ticks follow what a step needs", given)

        def installed():
            pg.evaluate("() => { FLOW.current.givenFiles = {}; }"); pg.evaluate(LIBRARIES, 2); menu()
            assert "Reads 2 installed libraries." in why("Match to a spectral library") and not off("Confidence level")
            pick_row(pg, "Match to a spectral library").locator("[data-pick]").check(); button().click(); wait_for_js(pg, "FLOW.current.plan.steps.at(-1).step.startsWith('table.match@')")
            assert pg.evaluate("FLOW.current.plan.steps.at(-1).in.library") == ["file:pack0.mzlib", "file:pack1.mzlib"] and pg.evaluate("FLOW.current.samplesJson['pack1.mzlib']") == "installed:f:1"
            pg.evaluate("FLOW.current.undo()")
        step("the installed libraries are found and wired without asking", installed)

        def molecule():
            menu(); pick_row(pg, "Molecular formulas").locator("[data-pick]").check(); pg.click('.flx-pick button:has-text("Set molecule")')
            wait_for_js(pg, "!!document.querySelector('.fln.sel') && document.querySelector('.fln.sel').textContent.includes('Parent structure')")
            pg.evaluate("async () => { const S = FLOW.current; await FLOW.parentSet(S, S.plan.inputs.find(f => f.type === 'structure'), 'CCO'); S.refresh(null); }")
            menu(); assert on("Molecular formulas"), "the ticks wait for the molecule"
            pick_row(pg, "Product network").locator("[data-pick]").check(); assert on("Transformation products"); button().click(); wait_for_js(pg, "FLOW.current.plan.steps.some(s => s.step.startsWith('tp.network@'))")
            assert pg.evaluate("FLOW.current.problems") == [] and pg.evaluate("FLOW.current.plan.inputs.filter(f => f.type === 'structure').length") == 1
        step("the molecule is set in its card, then the steps that need it can be ticked", molecule)

        def gnps():
            menu("export"); pick_row(pg, "Export for GNPS (FBMN)").locator("[data-pick]").check(); button().click(); wait_for_js(pg, "FLOW.current.plan.steps.some(s => s.step.startsWith('export.fbmn_bundle@'))")
            steps_, ids = pg.evaluate("FLOW.current.plan.steps"), pg.evaluate(IDS); at = {s["step"].split("@")[0]: s for s in steps_}
            csv = at["export.table_csv"]; assert at["spectra.ms2"]["in"]["features"] == csv["id"] + ".report" and csv["in"]["table"] == at["export.fbmn_bundle"]["in"]["table"], steps_
            assert ids.count("export.table_csv") == 1 and ids.index("export.table_csv") < ids.index("spectra.ms2") < ids.index("export.fbmn_bundle") and pg.evaluate("FLOW.current.problems") == [], ids
        step("the GNPS export reads spectra that know their row: the MS2 step takes the CSV of the same table", gnps)

        def saved():
            """A finished step of this browser (an invented one, no engine runs) hands out its files and the note of the engine in its panel, also with Auto-run."""
            pg.click('.fln:has-text("Export for GNPS")'); assert pg.locator(".fl-made button").count() == 0
            pg.evaluate("""() => { const id = FLOW.current.plan.steps.find(s => s.step.startsWith('export.fbmn_bundle@')).id, was = FLOW.live.state;
              window.stateWas = was; FLOW.live.state = () => ({ files: new Map([[id, { id, name: id + '.fbmn.quant.csv', text: 'row ID\\n1\\n' }], ['x', { id: 'x', name: 'other.csv', text: '1' }]]), notes: new Map() });
              FLOW.liveView.ingest([{ format: 'flowlive/1', kind: 'node', rev: 1e6, instance: id, state: 'done', ms: 5, note: 'An invented note' }]); }""")
            made = pg.locator(".fl-made"); assert made.locator("button").count() == 1 and "An invented note" in made.inner_text(), made.inner_text()
            with pg.expect_download() as d: made.locator("button").click()
            assert d.value.suggested_filename.endswith(".fbmn.quant.csv") and Path(d.value.path()).read_text() == "row ID\n1\n"
            assert "GNPS (CSV)" in pg.inner_text(".fl-results"), "names of formats and programs keep their capitals"
            pg.evaluate("() => { FLOW.live.state = window.stateWas; FLOW.liveView.clear(); FLOW.current.undo(); }")
        step("the panel of a finished step saves the files it wrote and shows its note", saved)

        def outside():
            menu("align"); pg.mouse.click(1270, 790); assert pg.locator(".flx-pick").count() == 0
            menu("export"); pg.keyboard.press("ArrowDown"); assert pg.evaluate("document.activeElement.dataset.pick") and pg.evaluate("document.activeElement.closest('.flx-pick').getAttribute('aria-label')") == "Add steps: Export"
            pg.keyboard.press("Space"); assert button().is_enabled(); pg.keyboard.press("Escape")
        step("a click outside closes it; the arrows walk the boxes", outside)

        def fits():
            for w, h, k in ((1024, 768, {"has_touch": True, "is_mobile": True}), (768, 1024, {"has_touch": True, "is_mobile": True}), (1440, 900, {}), (640, 400, {})):
                q = opened(w, h, **k)
                for col in ("find", "align", "identify", "export"):
                    q.evaluate(f"document.querySelector('.fl-add[data-add=\"{col}\"]').click()"); q.wait_for_selector(".flx-pick")
                    r = q.evaluate("(() => { const r = document.querySelector('.flx-pick').getBoundingClientRect(), f = document.querySelector('.flx-pick-foot button').getBoundingClientRect(), l = document.querySelector('.flx-pick-list'); return [r.left, innerWidth - r.right, r.bottom - f.bottom, l.scrollWidth - l.clientWidth, Math.min(...[...document.querySelectorAll('.flx-pick label')].filter(n => n.offsetHeight).map(n => n.offsetHeight))]; })()")
                    assert r[0] >= 0 and r[1] >= 0 and r[2] >= 0 and r[3] <= 0 and r[4] >= (40 if k else 24), (w, col, r)
                    q.keyboard.press("Escape")
                q.context.close()
        step("on a tablet, a desktop and a small window the menu stays inside, its button in sight, its rows large enough to tap", fits)
        b.close()
    steps.append(("no page errors", "ok" if not errs else "FAIL " + str(errs[:3])))
finally:
    srv.kill()
for n, s in steps: print(("OK   " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else ": " + s))
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
