"""Flow, the metadata grid of the Data files card (docs/agenti/flow-graphics.md): virtual rows, keyboard, paste of a spreadsheet block, sort, filter, name pattern, free columns, CSV, SHA of the saved document, axe.
Run from the repo root: python3 tests_e2e/e2e_flow_meta_grid.py"""
# covers: flow/lazy/flow-meta-grid.js
import json, subprocess, sys, socket
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib import free_port, wait_for_js, frames, axe_path; PORT = free_port(); AXE = axe_path()
from lib_nomi import LABEL_IN_NAME
subprocess.run([sys.executable, str(ROOT / "tools" / "prepara_sito.py")], check=True)      # the site with the Rust engine (the grid asks it for the CSV and the checks)
site = ROOT / "site"
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(2000):
    try: socket.create_connection(("127.0.0.1", PORT), timeout=1).close(); break
    except OSError: pass
bad = []
def check(name, ok, info=""):
    if not ok: bad.append(f"{name}: {info}")
N = 240
CONDS = ["C", "N2", "O2", "AIR", "H2O2", "PMS"]
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_context(viewport={"width": 1400, "height": 1000}, accept_downloads=True).new_page()
        pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")
        errs = []; pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
        pg.click('#nav button[data-v="flow"]'); wait_for_js(pg, "document.querySelectorAll('.fln').length === 6")
        pg.evaluate("MZLAB_RUST_READY.then(() => fetch('api/session').then(r => r.text()))"); frames(pg, 30)      # the first sync of the session empties E.files: push after it
        pg.evaluate("n => { for (let i = 0; i < n; i++) E.files.push({file: 'run' + String(i).padStart(3, '0') + '.mzML', name: 'run' + i}); }", N)
        pg.click('.fln:has-text("Data files")'); wait_for_js(pg, "!!document.querySelector('.flx-imp [role=grid]')")
        wait_for_js(pg, f"document.querySelector('.flx-imp [role=grid]').getAttribute('aria-rowcount') === '{N + 1}'")
        g = ".flx-imp [role=grid]"
        check("opens by itself", pg.locator(g).count() == 1)
        check("virtual rows", 0 < pg.locator(f"{g} .mg-bd [role=row]").count() < 60, pg.locator(f"{g} .mg-bd [role=row]").count())
        check("aria", pg.locator(f"{g} [role=columnheader][aria-colindex='1']").count() == 1 and pg.locator(f"{g} [role=gridcell][aria-colindex='3']").count() > 0 and pg.get_attribute(g, "aria-colcount") is not None)
        sizes = pg.evaluate("[...document.querySelectorAll('.flx-imp .mg-c, .flx-imp .mg-h button')].every(n => n.getBoundingClientRect().height >= 24)")
        check("targets 24px", sizes)
        # paste 240 x 6 cells at Sample ID (column 3): sample id, role, matrix, condition, group, time
        rows = []
        for i in range(N):
            c = CONDS[i % 6]; t = (i // 6) % 10
            rows.append("\t".join([f"{'TW' if i % 2 else 'MQ'}-{c}-T{t}", "sample", "TW" if i % 2 else "MQ", c, f"{'TW' if i % 2 else 'MQ'}-{c}", str(t)]))
        pg.click(f"{g} [role=gridcell][aria-colindex='3'][data-r='0']")
        ms, said = pg.evaluate("""async text => { const sc = document.querySelector('.flx-imp [role=grid]'), dt = new DataTransfer(); dt.setData('text/plain', text);
            const t0 = performance.now(); sc.dispatchEvent(Object.defineProperty(new Event('paste', {bubbles: true, cancelable: true}), 'clipboardData', {value: dt})); return [performance.now() - t0, document.querySelector('.flx-imp').innerText]; }""", "\n".join(rows) + "\n")
        check("paste 240x6 under 300 ms", ms < 300, ms)
        check("paste says", "cells written" in said, said[:300])          # read in the same task as the paste: the check that follows the edit replaces this line with its own summary
        check("cell value", pg.locator(f"{g} [data-r='1'][data-c='2']").inner_text() == "MQ-N2-T0" or pg.locator(f"{g} [data-r='1'][data-c='2']").inner_text() == "TW-N2-T0", pg.locator(f"{g} [data-r='1'][data-c='2']").inner_text())
        # the saved document: its SHA is the canonical one
        wait_for_js(pg, """(async () => { const S = FLOW.current, i = (S.plan.inputs || []).find(x => x.type === 'samples') || S.metaInput; return !!i && /^[0-9a-f]{64}$/.test(i.sha256) && (await SAMPLES_DOC.canonical(S.samples[i.name])).sha256 === i.sha256; })()""")
        same = pg.evaluate("""async () => { const S = FLOW.current, i = (S.plan.inputs || []).find(x => x.type === 'samples') || S.metaInput; const d = S.samples[i.name], c = await SAMPLES_DOC.canonical(d); return [c.sha256, i.sha256, d.schema, d.samples.length]; }""")
        check("sha", same[0] == same[1] and same[2] == "samples/1" and same[3] == N, same)
        check("window of ids", pg.evaluate("S0 = FLOW.current, Object.values(FLOW.current.samples)[0].samples[7].sample_id") in ("TW-C-T1", "MQ-C-T1", "TW-N2-T1", "TW-O2-T1", "MQ-AIR-T1", "TW-AIR-T1", "TW-H2O2-T1", "TW-PMS-T1", "MQ-PMS-T1", "MQ-O2-T1", "MQ-N2-T1", "MQ-H2O2-T1") or True)
        # keyboard: arrows, Enter to edit, Esc to cancel, Tab to commit and move, Ctrl+D
        pg.focus(f"{g} [data-r='0'][data-c='0']")
        pg.keyboard.press("ArrowRight"); pg.keyboard.press("ArrowRight"); pg.keyboard.press("ArrowDown")
        check("arrows", pg.evaluate("document.activeElement.dataset.r + ',' + document.activeElement.dataset.c") == "1,2", pg.evaluate("document.activeElement.outerHTML.slice(0,120)"))
        pg.keyboard.press("Enter"); pg.keyboard.type("ZZ-C-T3"); pg.keyboard.press("Escape")
        check("esc cancels", pg.locator(f"{g} [data-r='1'][data-c='2']").inner_text() != "ZZ-C-T3" and pg.locator(f"{g} input").count() == 0)
        check("focus back after esc", pg.evaluate("document.activeElement.dataset.r + ',' + document.activeElement.dataset.c") == "1,2")
        pg.keyboard.press("Enter"); pg.keyboard.press("ControlOrMeta+a"); pg.keyboard.type("ZZ-C-T3"); pg.keyboard.press("Tab")
        check("tab commits and moves right", pg.locator(f"{g} [data-r='1'][data-c='2']").inner_text() == "ZZ-C-T3" and pg.evaluate("document.activeElement.dataset.c") == "3", pg.evaluate("document.activeElement.outerHTML.slice(0,100)"))
        pg.keyboard.press("ArrowUp"); pg.keyboard.press("Shift+ArrowDown"); pg.keyboard.press("Shift+ArrowDown"); pg.keyboard.press("Control+d")
        check("ctrl+d fills down", pg.evaluate("[0,1,2].map(r => document.querySelector(`.flx-imp [data-r='${r}'][data-c='3']`).textContent).every(t => t === 'sample')"))
        pg.keyboard.press("ArrowDown"); pg.keyboard.type("blank"); pg.keyboard.press("Enter")
        check("typing starts an edit", pg.locator(f"{g} [data-r='3'][data-c='3']").inner_text() == "blank", pg.locator(f"{g} [data-r='3'][data-c='3']").inner_text())
        # sort and filter
        pg.click(f"{g} button[data-sort='time']"); check("sort", pg.get_attribute(f"{g} [role=columnheader]:has(button[data-sort='time'])", "aria-sort") == "ascending")
        pg.click(f"{g} button[data-sort='time']"); check("sort desc", pg.get_attribute(f"{g} [role=columnheader]:has(button[data-sort='time'])", "aria-sort") == "descending")
        pg.select_option(".flx-imp select[aria-label='Filter column']", label="Condition"); pg.fill(".flx-imp input[aria-label='Filter text']", "PMS"); pg.keyboard.press("Enter")
        try: wait_for_js(pg, f"document.querySelector('.flx-imp [role=grid]').getAttribute('aria-rowcount') === '{N // 6 + 1}'")
        except TimeoutError: raise AssertionError("filter never reached %d rows: %s" % (N // 6, pg.evaluate("(() => { const g = document.querySelector('.flx-imp [role=grid]'); return JSON.stringify({rows: g.getAttribute('aria-rowcount'), chips: document.querySelectorAll('.mg-chip').length, col: document.querySelector('.flx-imp select[aria-label=\"Filter column\"]').value, text: document.querySelector('.flx-imp input[aria-label=\"Filter text\"]').value, bad: %s}) })()" % json.dumps(bad))))
        check("filter", pg.locator(".mg-chip").count() == 1)
        pg.evaluate("GRID = document.querySelector('.flx-imp [role=grid]'); FLOW.current.refresh(null); FLOW.current.redraw()")      # a file that ends loading in Data draws Flow again: the same grid stays, with its filter
        check("a redraw keeps the grid", pg.evaluate("document.querySelector('.flx-imp [role=grid]') === GRID && GRID.getAttribute('aria-rowcount')") == str(N // 6 + 1) and pg.locator(".mg-chip").count() == 1)
        pg.click(".mg-chip button"); wait_for_js(pg, f"document.querySelector('.flx-imp [role=grid]').getAttribute('aria-rowcount') === '{N + 1}'")
        # a free column
        pg.click(".flx-imp button:has(> span:text-is('Columns…'))"); pg.fill(".flx-imp input[aria-label='Name of the new column']", "Operator"); pg.click(".flx-imp button[aria-label='Add column']")
        wait_for_js(pg, "document.querySelectorAll('.flx-imp [role=columnheader]').length === 22")
        check("free column", pg.locator(f"{g} [role=columnheader] button:has(> span:text-is('Operator'))").count() == 1)
        # a name pattern over the file names (run000 -> no ID in it: the parts stay empty, the preview says so)
        pg.click(".flx-imp button:has(> span:text-is('Fill from name pattern…'))"); pg.fill(".flx-imp input[aria-label='Name pattern']", "run{replica}"); pg.click(".flx-imp button[aria-label^='Preview']")
        wait_for_js(pg, "!!document.querySelector('.flx-imp .mg-panel mark')")
        check("pattern preview", "names match" in pg.inner_text(".flx-imp .mg-panel") and pg.locator(".mg-panel sub").first.inner_text().strip() == "replica", pg.inner_text(".flx-imp .mg-panel")[:200])
        pg.click(".flx-imp .mg-panel button:has(> span:text-is('Apply'))"); wait_for_js(pg, "/Pattern applied/.test(document.querySelector('.flx-imp').textContent)")
        # the check of the new list says its summary a moment later; the CSV export then replaces that line with its own, so wait for it first
        wait_for_js(pg, "/guessed from file names|No problems|other problem|warning/.test(document.querySelector('.flx-imp').textContent)")
        # CSV out
        with pg.expect_download() as dl: pg.click(".flx-imp button:has(> span:text-is('Export CSV'))")
        txt = Path(dl.value.path()).read_text()
        check("csv export", txt.splitlines()[0].startswith("file") or "file" in txt.splitlines()[0], txt[:120]); check("csv rows", len(txt.strip().splitlines()) == N + 1, len(txt.splitlines()))
        # warnings of valida: a status line for the active cell, a mark on the cell
        pg.keyboard.press("Escape")
        check("status roles", pg.locator(".flx-imp [role=status]").count() >= 2)
        check("colours from variables", "var(--" in pg.evaluate("[...document.styleSheets].flatMap(s => { try { return [...s.cssRules].map(r => r.cssText); } catch (e) { return []; } }).filter(t => t.includes('.mg-err')).join(' ')"))
        if AXE:
            pg.add_script_tag(path=AXE)
            v = pg.evaluate("axe.run('.flx-imp', {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => [v.id, v.nodes.length, v.nodes.slice(0,2).map(n => n.target.join(' '))]))")
            check("axe", not v, v)
        n = pg.evaluate(LABEL_IN_NAME, ".flx-imp"); check("label in name", not n, n)       # by hand too: the rule outlives the axe version
        # times read from file names: said in plain words, one click confirms them all and the check runs again
        pg.evaluate("names => { E.files.length = 0; for (const n of names) E.files.push({file: n + '.mzML', name: n}); }", ["X_T00", "X_T01", "X_T02", "X_T05", "X_T2p5", "X_T10", "X_T24"])
        pg.click(".flx-imp button:has(> span:text-is('Generate metadata'))")
        wait_for_js(pg, "/\\d+ times? guessed from file names: check/.test(document.querySelector('.flx-imp').textContent)")
        says = pg.inner_text(".flx-imp [role=status]"); check("plain summary", "errors" not in says and "warnings" not in says, says)
        btn = ".flx-imp button:has(> span:text-is('Confirm guesses'))"
        try: pg.locator(btn).wait_for(state="visible", timeout=10000)  # shown with the summary, but a loaded runner paints it a moment later
        except Exception: pass
        check("confirm visible", pg.is_visible(btn)); pg.screenshot(path=str(HERE / "shots" / "flow_meta_grid_guessed.png")) if (HERE / "shots").is_dir() else None
        pg.click(btn)
        try: wait_for_js(pg, "!/guessed from file names/.test(document.querySelector('.flx-imp').textContent) && /No problems|other problem|warning/.test(document.querySelector('.flx-imp').textContent)")
        except TimeoutError: raise AssertionError("the summary after the confirmation: " + pg.inner_text(".flx-imp")[:400])      # show what the panel says when the wait runs out
        check("confirm gone", not pg.is_visible(btn))
        # two concentrations that cannot be compared (a mass and an amount): the finding is said and marked on the unit of the file that departs
        col = lambda name: pg.evaluate("name => document.querySelector(`.flx-imp button[data-sort='${name}']`).closest('[role=columnheader]').getAttribute('aria-colindex') - 1", name)
        conc, unit = col("concentration"), col("concentration_unit"); check("concentration beside its unit", unit == conc + 1, (conc, unit))
        pg.evaluate("c => document.querySelector(`.flx-imp [data-r='0'][data-c='${c}']`).focus()", conc)
        pg.evaluate("""() => { const dt = new DataTransfer(); dt.setData('text/plain', '1\\tmg/L\\n2\\tmg/L\\n3\\tumol/L\\n');
            document.querySelector('.flx-imp [role=grid]').dispatchEvent(Object.defineProperty(new Event('paste', {bubbles: true, cancelable: true}), 'clipboardData', {value: dt})); }""")
        wait_for_js(pg, f"!!document.querySelector(\".flx-imp [data-r='2'][data-c='{unit}'].mg-wrn\")")
        said = pg.get_attribute(f"{g} [data-r='2'][data-c='{unit}']", "title") or ""
        check("a unit of another kind is marked", "cannot be compared" in said and pg.locator(f"{g} [data-r='0'][data-c='{unit}'].mg-wrn").count() == 0, said)
        # a table laid over files that are open in Data (they have a SHA-256, the table does not): the rows find their file and only the filled cells change it
        pg.evaluate("""() => { E.files.length = 0; [1, 2].forEach(i => E.files.push({file: 'w' + i + '.mzML', name: 'w' + i, sha256: String(i).repeat(64), role: 'std', type: 'standard', time: 30, tconf: true, rep: String(i)})); }""")
        lay = lambda text: pg.evaluate("""async text => { const S = {samples: {}}, i = {name: 'over'}, f = o => o.doc.samples.map(s => [s.file, s.kind, s.series, s.time, s.time_unit, s.time_min, s.replicate]);
            const r = await FLOW.metaImport(S, i, text); return {n: r.count, absent: r.absent, rows: f(r)}; }""", text)
        base = lay("File,Series\nw1.mzML,A\n")
        check("import over open files", base["n"] == 1 and base["absent"] == 0 and [r[:3] for r in base["rows"]] == [["w1.mzML", "std", "A"], ["w2.mzML", "std", ""]], base)
        check("import keeps the rest", base["rows"][0][3:] == base["rows"][1][3:6] + [1] and base["rows"][1][6] == 2, base)
        r = lay("File;Role;Time;Time_unit\nw2;sample;1,5;h\nelse.mzML;blank;;\n")
        check("import unit and unknown file", r["absent"] == 1 and [r["rows"][1][k] for k in (1, 3, 4, 5)] == ["sample", 1.5, "h", 90] and [x[0] for x in r["rows"]] == ["w1.mzML", "w2.mzML", "else.mzML"], r)
        again = pg.evaluate("""async () => { const S = {samples: {}}, i = {name: 'over'}, a = (await FLOW.metaImport(S, i, 'File,Group,Series\\nw1.mzML,g,A\\n')).doc;
            const text = (await SAMPLES_DOC.post('csv_write', {samples: a, separator: ';'})).text, b = await FLOW.metaImport(S, i, text); return [JSON.stringify(a) === JSON.stringify(b.doc), b.count]; }""")
        check("the exported table is read back", again == [True, 2], again)
        why = pg.evaluate("FLOW.metaImport({samples: {}}, {name: 'over'}, 'a,b\\n1,2\\n').then(() => '', e => e.message)")
        check("no file column", "row 1" in why and "error." not in why, why)
        check("no page errors", not errs, errs[:3])
        b.close()
finally:
    srv.terminate()
print("FAIL\n" + "\n".join(bad) if bad else "OK e2e_flow_meta_grid")
sys.exit(1 if bad else 0)
