"""«Feature table» button of the 2D map (mappa-tabella-run.js): on two unit-resolution example files open in Data, the panel under the map lists what will run (profile, floor,
minimum height, tolerances) with the origin of each value (measured for each file, default, typed here), a typed value is kept as typed and cleared back to the default, Run
gives the table under the map with the markers on, a second run reuses the steps, the plan the button downloads gives the same table bytes with `mzlab-cli flow run`; «Trends vs t0» adds the class step and the CLI makes the same class table.
Needs the built site with the .wasm of mzFinder and the CLI (cargo): SKIP without cargo. LR example files."""
# covers: mzlab/web/mappa-tabella-run.js, mzlab/web/mappa-tabella-plan.js, mzlab/web/mappa-tabella.js, flow/lazy/flow-web-union.js, mzlab/web/mappa.js, flow/js/flow-tool.js, flow/lazy/flow-groups.js, TP_Mine/js/37_feature_table.js, mzlab/web/mappa-feat.js, flow/lazy/flow-kin-cols.js
import sys, os, hashlib, io, shutil, subprocess, tempfile, zipfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
FILES = [EX / "FullScan-0min.mzML", EX / "FullScan-30min.mzML"]
step = steps = Steps()
_man = ROOT / "site" / "static" / "wasm-feat" / "manifest.json"
if not (_man.is_file() and '"feat"' in _man.read_text(encoding="utf-8")): build_feat(ROOT / "site" / "static")   # the .wasm of mzFinder the Flow runner of the page loads (built once in the shared site)
if not shutil.which("cargo"): raise SystemExit("cargo is required for marked-row CLI parity")
r = Run(port=8897, wd="/tmp/wd_mappa_tabella")
M = "E.panels.find(q=>q.type==='map')"
FT = M + "._mz.ft"
try:
    with tempfile.TemporaryDirectory() as work, sync_playwright() as p:
        FILES = [Path(shutil.copy2(f, Path(work) / ("batch," + f.name))) for f in FILES]
        b = p.chromium.launch(); r.b = b
        ctx = b.new_context(locale="en-US", viewport={"width": 1440, "height": 950}, accept_downloads=True)
        pg = ctx.new_page()
        pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg.add_init_script("try{localStorage.setItem('mzlab.dev.flow','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        # the lists of the known background ions asked after `__bgHold` wait for `__bgGo()`: their verdict comes after the table, as on a slow computer
        pg.add_init_script("""(() => { const go = new Promise(ok => { window.__bgGo = ok; }), real = window.fetch;
            window.fetch = async (u, o) => { if (window.__bgHold && /contaminanti\\.json/.test(String((u && u.url) || u))) await go; return real(u, o); }; })()""")
        pg.goto(f"http://127.0.0.1:{r.port}/"); ready(pg)
        pg.set_input_files("#pick", [str(f) for f in FILES]); wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length>=2")
        pg.click("#opbtn"); ready(pg)
        pg.click("#np-map"); ready(pg)
        pg.evaluate("document.querySelectorAll('#tour-invito button').forEach(b => b.textContent.trim() === 'Not now' && b.click())")
        pg.evaluate(M + ".el.scrollIntoView({block:'center'})"); frames(pg, 3)
        txt = lambda sel: pg.evaluate(f"(document.querySelector('.pnl.map {sel}')||{{}}).textContent||''")
        def opens():
            wait_for_js(pg, "!!window.QTOOLS && !!QTOOLS.flowBoot")
            assert pg.evaluate("!!document.querySelector('.pnl.map [data-mz=ftab]')"), "the button is there with the package on"
            assert pg.evaluate("!document.querySelector('.pnl.map .mzft')")
            # pressed while the map is still loading (a large file): the panel waits for it
            pg.evaluate("(() => { const p = " + M + "; let a = p._a; Object.defineProperty(p, '_a', { configurable: true, enumerable: true, get: () => null, set: x => { a = x; } });"
                        " window.__drawn = () => Object.defineProperty(p, '_a', { configurable: true, enumerable: true, writable: true, value: a });"
                        " document.querySelector('.pnl.map [data-mz=ftab]').click(); })()")
            hold(pg, 3000)
            assert pg.evaluate("!document.querySelector('.pnl.map .mzft-t') && !!document.querySelector('.pnl.map .mzft')"), txt(".mzft")[:200]
            pg.evaluate("__drawn()")
            wait_for_js(pg, "!!document.querySelector('.pnl.map .mzft-t tbody tr')"); frames(pg, 2)
            assert "unit resolution" in txt(".mzft"), txt(".mzft")[:200]
            rows = pg.evaluate("[...document.querySelectorAll('.pnl.map .mzft-t tbody tr')].map(t => [t.cells[1].textContent, t.cells[3].textContent])")
            names = [x[0] for x in rows]; assert {"floor", "min_height", "min_points", "tol_da", "rt_gap", "rt_tol"} <= set(names), names
            org = dict(rows); assert org["floor"] == "measured for each file" and org["min_height"] == "measured for each file" and org["min_points"] == "default", org
            assert pg.evaluate("document.querySelector('.pnl.map .mzft').getAttribute('role')") == "region"
            assert "mzlab-cli flow run" in txt(".mzft")
        step("the button opens the panel: profile, values and the origin of each", opens)
        def typed():
            pg.evaluate("(() => { const i = [...document.querySelectorAll('.pnl.map .mzft-t tbody tr')].find(t => t.cells[1].textContent === 'min_points').querySelector('input'); i.value = '7'; i.dispatchEvent(new Event('change', { bubbles: true })); })()")
            wait_for_js(pg, "[...document.querySelectorAll('.pnl.map .mzft-t tbody tr')].find(t => t.cells[1].textContent === 'min_points').cells[3].textContent === 'typed here'")
            assert pg.evaluate("(" + FT + ".F.findStep(" + FT + ".S.plan, 'features.detect').params || {}).min_points") == 7
            pg.evaluate("(() => { const i = [...document.querySelectorAll('.pnl.map .mzft-t tbody tr')].find(t => t.cells[1].textContent === 'min_points').querySelector('input'); i.value = ''; i.dispatchEvent(new Event('change', { bubbles: true })); })()")
            wait_for_js(pg, "[...document.querySelectorAll('.pnl.map .mzft-t tbody tr')].find(t => t.cells[1].textContent === 'min_points').cells[3].textContent === 'default'")
        step("a typed value is marked typed and goes back to the default when cleared", typed)
        def run_it():
            wait_for_js(pg, "(async () => { const d = await navigator.storage.getDirectory(); try { const i = await (await d.getDirectoryHandle('mzlab')).getDirectoryHandle('idx'); let n = 0; for await (const k of i.keys()) if (/\\.mzidx$/.test(k) && !/\\.cen\\.mzidx$/.test(k)) n++; return n >= 2; } catch (e) { return false; } })()")
            pg.evaluate("window.__bgHold = true")
            pg.evaluate("document.querySelector('.pnl.map [data-ft=run]').click()")
            wait_for_js(pg, "/^Done/.test((document.querySelector('.pnl.map .mzft-s')||{}).textContent||'') || /stopped/.test((document.querySelector('.pnl.map .mzft-s')||{}).textContent||'')")
            assert txt(".mzft-s").startswith("Done"), txt(".mzft-s")
            wait_for_js(pg, "!!document.querySelector('.pnl.map .mzft-h #ft-t tbody tr')")
            assert pg.evaluate("MAPPA.prefs.feat === true") and pg.evaluate("document.querySelector('.pnl.map [data-mz=feat]').getAttribute('aria-pressed')") == "true"
            wait_for_js(pg, f"!!window.MAPFEAT && ({M}._mz.fmn || '') !== ''")
            assert pg.evaluate("!document.querySelector('.pnl.map [data-ft=run]').disabled && document.querySelector('.pnl.map [data-ft=cancel]').disabled")
            assert pg.evaluate("[...document.querySelectorAll('.pnl.map .mzft-l li')].every(l => !/waiting/.test(l.textContent))"), txt(".mzft-l")
        step("Run: the table is under the map and the markers are on", run_it)
        CHARTS = "document.querySelectorAll('.pnl.map #tp-det .tpr-ov .tpr-ch svg').length"
        def late_verdict():
            # the first row is a background ion here: open when the verdict comes, it stays with its charts; closed and with the chip pressed twice, it is hidden
            first = pg.evaluate("document.querySelector('.pnl.map #ft-t tbody tr.clk').dataset.id")
            row = f"document.querySelector('.pnl.map #ft-t tbody tr.clk[data-id=\"{first}\"]')"
            assert pg.evaluate("document.querySelector('.pnl.map [data-kbg]').getAttribute('aria-disabled')") == "true", "the verdict is not here yet"
            pg.evaluate(row + ".querySelector('[data-tg]').click()"); wait_for_js(pg, CHARTS + " >= 2")
            pg.evaluate("__bgGo()"); wait_for_js(pg, "document.querySelector('.pnl.map [data-kbg]').getAttribute('aria-disabled') === 'false'"); frames(pg, 2)
            assert "hidden as known background" in txt("#ft-n"), txt("#ft-n")
            assert pg.evaluate(f"!!{row} && {row}.classList.contains('sel') && {CHARTS} >= 2"), "the open row stays"
            pg.evaluate(row + ".querySelector('[data-tg]').click()")
            for _ in range(2): pg.evaluate("document.querySelector('.pnl.map [data-kbg]').click()"); frames(pg, 2)
            assert pg.evaluate("!" + row), "closed, the background row is hidden"
        step("A row that is open when the background verdict comes stays open", late_verdict)
        def exported():
            # the chip «Known background ions» is on: the export says so, in the CSV and in a sheet of the workbook
            def get(kind):
                with pg.expect_download() as d: pg.evaluate(f"document.querySelector('.pnl.map .mzft-h .tpt-xm [data-x={kind}]').click()")
                return Path(d.value.path()).read_bytes()
            line = get("csv").decode("utf-8-sig").splitlines()[0]
            assert line == "# filters: Known background ions", line
            book = zipfile.ZipFile(io.BytesIO(get("xlsx")))
            assert 'name="Filters"' in book.read("xl/workbook.xml").decode(), book.namelist()
        step("the exported table names what leaves rows out", exported)
        def open_rows():
            # the table takes the width of the panel; an open row draws the XIC and the spectrum of that row, not a failure of the engine
            w = pg.evaluate("(() => { const p = document.querySelector('.pnl.map .mzft'), h = p.querySelector('#ft-host'); return [h.getBoundingClientRect().width, p.getBoundingClientRect().width]; })()")
            assert w[0] > 0.9 * w[1], w
            ids = pg.evaluate("[...document.querySelectorAll('.pnl.map #ft-t tbody tr.clk')].slice(0, 3).map(t => t.dataset.id)"); assert len(ids) == 3, ids
            seen = []
            for i in ids:
                pg.evaluate("i => document.querySelector(`.pnl.map #ft-t tbody tr.clk[data-id=\"${i}\"] [data-tg]`).click()", i)
                try: wait_for_js(pg, CHARTS + " >= 2")
                except Exception as e: raise AssertionError(("no charts in row", i, txt("#tp-det")[:300])) from e
                q = pg.evaluate("i => ({ open: document.querySelector('.pnl.map #ft-t [data-tg][aria-expanded=true]').dataset.tg, n: document.querySelectorAll('.pnl.map #tp-det .tpr-ov .tpr-ch svg').length, tip: document.querySelector('.pnl.map #tp-det .tpr-ch svg')?.dataset.ttText || '', txt: document.querySelector('.pnl.map #tp-det').textContent.slice(0, 200) })", i)
                assert q["open"] == i and q["n"] >= 2, q
                seen.append(pg.evaluate("document.querySelector('.pnl.map #tp-det .tpr-ov .tpr-ch svg').innerHTML"))
            assert len(set(seen)) == 3, "every row has its own chart"
        step("An open row draws its own XIC and spectrum, in a table as wide as the panel", open_rows)
        def busy_index():
            # an index that a writer holds: the row says why; opened again when the index is free, it draws its charts
            pg.evaluate("""() => new Promise((ok, no) => {
                const code = `onmessage = async e => { const d = await (await (await navigator.storage.getDirectory()).getDirectoryHandle("mzlab")).getDirectoryHandle("idx");
                  if (e.data === "free") { self.h.close(); postMessage("free"); return; }
                  for await (const [n, f] of d.entries()) if (/\\.mzidx$/.test(n) && !/\\.cen\\./.test(n)) for (let i = 0; i < 200 && !self.h; i++) { try { self.h = await f.createSyncAccessHandle(); } catch (_) { await new Promise(r => setTimeout(r, 50)); } }
                  postMessage(self.h ? "held" : "not held"); }`;
                const w = window.__hold = new Worker(URL.createObjectURL(new Blob([code]))); w.onmessage = e => e.data === "held" ? ok() : no(new Error(e.data)); w.postMessage("hold"); })""")
            pick = "document.querySelectorAll('.pnl.map #ft-t tbody tr.clk [data-tg]')[3]"
            try:
                pg.evaluate(pick + ".click()")
                try: wait_for_js(pg, "(document.querySelector('.pnl.map #tp-det .tpr-ov .tpr-none')||{textContent:'reading'}).textContent.indexOf('reading') < 0")
                except Exception as e: raise AssertionError(("no reason in the row", txt("#tp-det")[:300])) from e
                assert pg.evaluate(CHARTS) < 2
            finally: pg.evaluate("() => new Promise(ok => { __hold.onmessage = () => { __hold.terminate(); ok(); }; __hold.postMessage('free'); })")
            pg.evaluate(pick + ".click()"); pg.evaluate(pick + ".click()")
            wait_for_js(pg, CHARTS + " >= 2")
        step("A row opened while its index is busy draws its charts when it is opened again", busy_index)
        def again():
            pg.evaluate("document.querySelector('.pnl.map [data-ft=run]').click()")
            wait_for_js(pg, "(() => { const t = (document.querySelector('.pnl.map .mzft-s')||{}).textContent||''; return /^Done/.test(t); })()")
            assert "reused" in txt(".mzft-l"), txt(".mzft-l")
        step("a second Run reuses the steps", again)
        def cli():
            tmp = Path(tempfile.mkdtemp()); data = tmp / "in"; data.mkdir()
            for f in FILES: shutil.copy2(f, data / f.name)
            with pg.expect_download() as d: pg.evaluate("document.querySelector('.pnl.map [data-ft=plan]').click()")
            plan = tmp / "plan.mzflow.json"; d.value.save_as(str(plan))
            web = pg.evaluate("(async () => { const b = " + FT + ".table; return [...new Uint8Array(await crypto.subtle.digest('SHA-256', b))].map(x => x.toString(16).padStart(2, '0')).join(''); })()")
            out = tmp / "run"
            subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "flow", "run", str(plan), "--in", str(data), "--out", str(out)], cwd=ROOT, check=True, capture_output=True, text=True)
            shas = {hashlib.sha256(f.read_bytes()).hexdigest() for f in out.rglob("*.mzfeat")}
            assert web in shas, (web, shas)
        step("the plan the button gives makes the same table bytes with mzlab-cli flow run", cli)
        def marked_rows():
            # «Rows» of the marked points: one point on a detected row, one where the table has none; union with origin, then quant.targets in every file
            r0 = pg.evaluate("FEATMAP.rows().find(r => r.states.every(s => s === 'detected'))")
            pg.evaluate(f"MAPPA.addPointAt({M}, {r0['rt']}, {r0['mz']}, 0.5)"); pg.evaluate(f"MAPPA.addPointAt({M}, {M}._a.x0 + 0.37 * ({M}._a.x1 - {M}._a.x0), {M}._a.y0 + 0.63 * ({M}._a.y1 - {M}._a.y0), 0.5)")
            wait_for_js(pg, f"({M}._mz.rows || []).length >= 2 && !!document.querySelector('.pnl.map [data-t=rows]')")
            pg.evaluate("document.querySelector('.pnl.map [data-t=rows]').click()")
            wait_for_js(pg, f"!!{FT} && !!{FT}.marked && /^Done/.test((document.querySelector('.pnl.map .mzft-s')||{{}}).textContent||'')")
            q = pg.evaluate(f"{FT}.marked"); lines = q.strip().split("\n")
            assert lines[0].startswith("file,id,area"), lines[0]
            assert lines[1].startswith('"batch,'), lines[1]
            uni = pg.evaluate(f"(() => {{ const z = {FT}; return z.F.live.state().files.get(z.F.findStep(z.S.plan, 'features.union').id).text; }})()").strip().split("\n")
            assert sum(1 for l in uni if l.endswith("+marked.csv")) == 1, uni[:3]
            assert sum(1 for l in uni if l.endswith(",marked.csv")) == 1, [l for l in uni if "marked" in l]
            assert len(lines) - 1 == 2 * (len(uni) - 1), (len(lines), len(uni))      # every target in both files
            ids = pg.evaluate(f"{FT}.markedIds"); assert len(ids) == 2, ids
            shown = pg.evaluate("[...document.querySelectorAll('.pnl.map .mzft-m table.flx-table')].at(-1).querySelectorAll('tbody tr').length"); assert shown == 2 * len(ids), shown
            txt_m = pg.evaluate("document.querySelector('.pnl.map .mzft-m .mzft-c').textContent"); assert "M1" in txt_m and "with a table row" in txt_m and "(new)" in txt_m, txt_m
            tmp = Path(tempfile.mkdtemp()); data = tmp / "in"; data.mkdir()
            for f in FILES: shutil.copy2(f, data / f.name)
            with pg.expect_download() as d: pg.evaluate("document.querySelector('.pnl.map [data-ft=plan]').click()")
            plan = tmp / "plan.mzflow.json"; d.value.save_as(str(plan))
            with pg.expect_download() as d: pg.evaluate("document.querySelector('.pnl.map [data-ft=marked]').click()")
            d.value.save_as(str(data / "marked.csv"))
            expected = hashlib.sha256((data / "marked.csv").read_bytes()).hexdigest()
            assert pg.evaluate(f"{FT}.S.plan.inputs.find(i => i.name === 'marked.csv').sha256") == expected
            out = tmp / "run"
            subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "flow", "run", str(plan), "--in", str(data), "--out", str(out)], cwd=ROOT, check=True, capture_output=True, text=True)
            qid = pg.evaluate(f"{FT}.markId"); cli = next(out.rglob(qid + ".csv")).read_text(encoding="utf-8")
            assert cli == q, (cli[:300], q[:300])
        step("Rows of the marked points: union with origin and quant.targets, the same table as the CLI", marked_rows)
        def trends():
            # «Trends vs t0» in the map options: the class step joins the plan, the markers take the shapes, and the CLI makes the same class table from the same plan
            wait_for_js(pg, "(e => !!e && !e.disabled)(document.querySelector('.pnl.map [data-mzff=kin]'))")
            pg.evaluate("document.querySelector('.pnl.map [data-mzff=kin]').click()")
            wait_for_js(pg, "/^Done/.test((document.querySelector('.pnl.map .mzft-s')||{}).textContent||'') && !!window.FEATMAP && !!FEATMAP.kin")
            assert pg.evaluate(f"{FT}.F.findStep({FT}.S.plan, 'table.kinetic_class').params.columns") == "on"
            # each change of the table empties the markers until the next drawing: text and markers are read together, when both are there
            kinds = "(s => s.fml && s.fmc && s.fmc.dots.length ? { text: s.fml, of: s.fmc.dots.map(d => d.k) } : null)(%s._mz)" % M
            got = pg.wait_for_function(kinds, timeout=30000); assert "time 0" in got["text"] and "plain" not in got["of"], got
            assert pg.evaluate("!document.querySelector('.pnl.map [data-mzff=kin]')"), "the table has classes: no offer"
            tmp = Path(tempfile.mkdtemp()); data = tmp / "in"; data.mkdir()
            for f in FILES: shutil.copy2(f, data / f.name)
            marked = pg.evaluate(f"{FT}.S.samplesJson?.['marked.csv'] || null")
            if marked is not None: (data / "marked.csv").write_bytes(marked.encode("utf-8"))
            with pg.expect_download() as d: pg.evaluate("document.querySelector('.pnl.map [data-ft=plan]').click()")
            plan = tmp / "plan.mzflow.json"; d.value.save_as(str(plan))
            web = pg.evaluate("(async () => { const b = " + FT + ".table; return [...new Uint8Array(await crypto.subtle.digest('SHA-256', b))].map(x => x.toString(16).padStart(2, '0')).join(''); })()")
            out = tmp / "run"
            subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "flow", "run", str(plan), "--in", str(data), "--out", str(out)], cwd=ROOT, check=True, capture_output=True, text=True)
            shas = {hashlib.sha256(f.read_bytes()).hexdigest() for f in out.rglob("*.mzfeat")}
            assert web in shas, (web, sorted(str(f.relative_to(out)) for f in out.rglob("*.mzfeat")))
        step("Trends vs t0: the class step runs, the markers take the shapes, the CLI makes the same table", trends)
        def rt_groups():
            # «Group by RT» of the table view: features.companions joins the plan; with two files the correlation needs min_corr_samples 2 (typed on the step, as a user would in Flow)
            wait_for_js(pg, "!!document.querySelector('.pnl.map [data-companions=run]')")
            pg.evaluate("document.querySelector('.pnl.map [data-companions=run]').click()")
            wait_for_js(pg, f"!!{FT}.compId && /^Done/.test((document.querySelector('.pnl.map .mzft-s')||{{}}).textContent||'')")
            pg.evaluate(f"(() => {{ const z = {FT}, c = z.F.findStep(z.S.plan, 'features.companions'); c.params = {{ ...(c.params || {{}}), min_corr_samples: 2 }}; document.querySelector('.pnl.map [data-ft=run]').click(); }})()")
            wait_for_js(pg, "/groups/.test((document.querySelector('.pnl.map #ft-n')||{}).textContent||'')")
            n_all = pg.evaluate("document.querySelector('.pnl.map #ft-n').textContent"); assert "groups" in n_all, n_all
            assert pg.evaluate("FEATMAP.groups === true")
            # the known background ions are hidden, so a group can miss some rows, its tallest ion too: the shown groups are read from the rows
            full = pg.evaluate("FEATMAP.rows().filter(r => r.ghead && FEATMAP.rows().filter(x => x.grp === r.grp).length >= 2).length"); assert full >= 1, full
            wait_for_js(pg, f"(({M}._mz.fmc || {{}}).dots || []).some(d => ['square', 'circle', 'cross'].includes(d.s))")
            assert "RT group" in pg.evaluate(f"{M}._mz.fml"), pg.evaluate(f"{M}._mz.fml")
            want = pg.evaluate("(R => R.filter(r => r.grp == null).length + new Set(R.filter(r => r.grp != null).map(r => r.grp)).size)(FEATMAP.rows())")
            pg.evaluate("document.querySelector('.pnl.map [data-fc=grp]').click()")
            wait_for_js(pg, f"document.querySelector('.pnl.map [data-fc=grp]').getAttribute('aria-pressed') === 'true'")
            wait_for_js(pg, f"FEATMAP.rows().length === {want}")      # one row for each shown group, also when its tallest ion is a hidden background ion
            tmp = Path(tempfile.mkdtemp()); data = tmp / "in"; data.mkdir()
            for f in FILES: shutil.copy2(f, data / f.name)
            marked = pg.evaluate(f"{FT}.S.samplesJson?.['marked.csv'] || null")
            if marked is not None: (data / "marked.csv").write_bytes(marked.encode("utf-8"))
            with pg.expect_download() as d: pg.evaluate("document.querySelector('.pnl.map [data-ft=plan]').click()")
            plan = tmp / "plan.mzflow.json"; d.value.save_as(str(plan))
            web = pg.evaluate(f"(() => {{ const z = {FT}; return z.F.live.state().files.get(z.compId).text; }})()")
            out = tmp / "run"
            subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "flow", "run", str(plan), "--in", str(data), "--out", str(out)], cwd=ROOT, check=True, capture_output=True, text=True)
            cid = pg.evaluate(f"{FT}.compId"); cli = next(out.rglob(cid + ".json")).read_text(encoding="utf-8")
            assert cli == web, (cli[:200], web[:200])
        step("Group by RT: companions joins the plan, groups in the table and one shape per group on the map, same companions as the CLI", rt_groups)
        def closes():
            pg.evaluate("document.querySelector('.pnl.map [data-ft=off]').click()")
            wait_for_js(pg, "!document.querySelector('.pnl.map .mzft')")
        step("Close removes the panel", closes)
        b.close()
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
