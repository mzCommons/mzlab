"""Layout of the card «Integrations» under the chart (synthetic SIM .wiff of tools/wiff_sim.py, no laboratory data): the card starts right under the
chart panel (no reserved gap) and its table is as tall as its rows (header + one line per integration) up to 60 % of the viewport, then scrolls inside;
closed it stays one compact line; the chart does not move when a row is added. Checked with 1, 5 and 30 rows, at 1500 px and 390 px, and in full screen.
MZLAB_SHOTS=<dir> also saves a screenshot per case. Needs the site and the .wasm (python3 tools/prepara_sito.py). Run from the repo root: python3 tests_e2e/e2e_manint_layout.py"""
# covers: mzlab/web/integrazioni-manuali.js, mzlab/web/integra-batch-export.js, mzlab/web/integra-batch-entry.js, mzlab/web/app.css
import json, subprocess, sys, os, tempfile
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))

D = Path(tempfile.mkdtemp(prefix="manint_layout_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_sim.py"), str(D)], check=True, capture_output=True)
TRUE = json.loads((D / "sim3.json").read_text())
SHOTS = os.environ.get("MZLAB_SHOTS")
throw = lambda m: (_ for _ in ()).throw(AssertionError(m))
SHOWN = "(() => { const c = document.querySelector('#manint'); return !!c && !c.hidden && c.querySelectorAll('tbody tr').length === %d; })()"
# integrates the window [a, b] (min) of ion `ion` of sample `name` on the SIM panel, as the end of a drag of the user
INTEG = """([name, ion, a, b]) => { const p = E.panels.find(q => q.type === 'mrm' && q._a);
  const f = E.files.find(x => x.label === name || x.file.startsWith(name + '.')); addInt(p, p._a.sr.filter(x => x.k === f.k)[ion], a, b, false); }"""
# [bottom of the last chart panel, card top, table box top, table box height, one row, header, document width, viewport height, panel top]
GEO = """(() => { const p = E.panels.find(q => q.type === 'mrm' && q._a).el.getBoundingClientRect(), lb = document.getElementById('dpanels').lastElementChild.getBoundingClientRect().bottom, c = document.getElementById('manint').getBoundingClientRect(),
  w = document.getElementById('manint-b'), r = w.getBoundingClientRect(), tr = w.querySelector('tbody tr'), th = w.querySelector('thead');
  return { pb: lb, pt: p.top, ct: c.top, wt: r.top, wh: r.height, row: tr ? tr.getBoundingClientRect().height : 0, head: th ? th.getBoundingClientRect().height : 0,
    sw: document.documentElement.scrollWidth, cw: document.documentElement.clientWidth, vh: innerHeight, scrolls: w.scrollHeight > w.clientHeight + 1, hidden: w.hidden, ch: c.height }; })()"""

r = Run(port=8877, wd="/tmp/wd_manint_layout")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [D / "sim3.wiff", D / "sim3.wiff.scan"]); pg.click("text=Load data"); ready(pg); wait_for_js(pg, "E.files.length >= 3", timeout=120000)
        open_first(pg)
        if pg.is_visible("#np-add-panel"):
            pg.click("#np-add-panel")
            pg.click("#stmenu [data-cmd=mrm]")
        else:
            pg.click("#np-mrm")
        wait_for_js(pg, "E.panels.some(p => p.type === 'mrm' && p._a)", timeout=60000)
        pg.evaluate("(() => { E.browse = false; E.files.forEach(f => { f.vis = true; }); const p = E.panels.find(q => q.type === 'mrm'); p.tr = ''; draw(p); })()")
        wait_for_js(pg, "(() => { const p = E.panels.find(q => q.type === 'mrm' && q._a); return !!p && new Set(p._a.sr.map(s => s.k)).size === E.files.length; })()", timeout=60000)
        c = TRUE["picchi"][3][0][0]
        # one sample shown: a window drawn on a sample is applied to the others shown (a row each), so N rows need N windows on one sample
        pg.evaluate("(() => { E.files.forEach(f => { f.vis = f.label === 'Sample_A' || f.file.startsWith('Sample_A.'); }); draw(E.panels.find(q => q.type === 'mrm')); })()")
        wait_for_js(pg, "(() => { const p = E.panels.find(q => q.type === 'mrm' && q._a); return !!p && new Set(p._a.sr.map(s => s.k)).size === 1; })()", timeout=60000)
        made = [0]
        def grow(n):
            # windows apart on the traces of one sample: an overlapping window replaces the one under it
            while made[0] < n:
                i = made[0]; ion, k = i % 7, i // 7
                pg.evaluate(INTEG, ["Sample_A", ion, c - 0.15 + 0.4 * k, c + 0.15 + 0.4 * k]); made[0] += 1
            wait_for_js(pg, SHOWN % n, timeout=60000)
            ready(pg)
        def shot(tag):
            if SHOTS: Path(SHOTS).mkdir(parents=True, exist_ok=True); pg.screenshot(path=str(Path(SHOTS) / f"manint_{tag}.png"), full_page=True)
        need = lambda cond, m: cond or throw(m)
        geo = {}
        def preview():
            grow(1)
            pg.evaluate("""() => {
                E.files.forEach(f => { f.vis = true; });
                draw(E.panels.find(q => q.type === 'mrm'));
            }""")
            wait_for_js(pg, "document.querySelector('#manint [data-batch]')", timeout=10000)
            records = "JSON.stringify(E.panels.map(p => p.ints))"
            before = pg.evaluate(records)
            pg.locator("#manint [data-batch]").first.click(timeout=8000)
            pg.wait_for_selector("#batch-preview tbody tr", timeout=10000)
            units = pg.evaluate("[...document.querySelectorAll('#batch-preview tbody tr')].map(r => r.cells[2].textContent)")
            need(units == ["number of detector counts"] * 3, units)      # the unit the WIFF reader reports now
            pg.keyboard.press("Escape")
            pg.wait_for_selector("#batch-preview", state="detached")
            # Edit a raw trace in place or add a manual target while the follow request is outstanding.
            # Neither changes file identity, transition metadata or the source window.
            for edit in ("trace", "manual"):
                pg.evaluate("""async edit => {
                    const p = E.panels.find(q => q.type === 'mrm' && q.ints?.length);
                    const src = p.ints[0], dst = E.files.find(f => f.k !== src.k);
                    const from = (await getMrm(src.k)).find(t => src.key === 'm|' + src.k + '|' + t.id);
                    const trace = (await getMrm(dst.k)).find(t => t.q1 === from.q1 && t.q3 === from.q3);
                    const original = window.fetch;
                    window.fetch = (url, init) => {
                        if (!String(url).startsWith("api/manfollow?")) return original(url, init);
                        window.fetch = original;
                        if (edit === "trace") {
                            const old = trace.y[0];
                            trace.y[0] = old + 1;
                            window.undoPreviewEdit = () => { trace.y[0] = old; };
                        } else {
                            const item = {...src, k:dst.k, key:'m|' + dst.k + '|' + trace.id};
                            p.ints.push(item);
                            window.undoPreviewEdit = () => { p.ints.splice(p.ints.indexOf(item), 1); };
                        }
                        return original(url, init);
                    };
                }""", edit)
                pg.locator("#manint [data-batch]").first.click(timeout=8000)
                pg.wait_for_selector('#batch-preview:has-text("Preview unavailable")', timeout=8000)
                pg.evaluate("() => { window.undoPreviewEdit(); delete window.undoPreviewEdit; }")
                pg.keyboard.press("Escape")
                pg.wait_for_selector("#batch-preview", state="detached")
            # the reader now reports the detector-count unit of a WIFF (INT-BATCH-UNIT): drop it from the loaded transitions to keep the
            # «unit absent» case this step guards
            pg.evaluate("""async () => { for (const f of E.files) for (const t of await getMrm(f.k)) delete t.intensity_unit; }""")
            for width, height in [(1280, 800), (820, 1180)]:
                pg.set_viewport_size({"width": width, "height": height})
                pg.locator("#manint [data-batch]").first.click(timeout=8000)
                pg.wait_for_selector("#batch-preview tbody tr", timeout=10000)
                result = pg.evaluate("""() => {
                    const d = document.getElementById('batch-preview');
                    return [d.scrollWidth <= d.clientWidth + 1, [...d.querySelectorAll('tbody tr')].map(r =>
                        [...r.cells].map(c => c.textContent))];
                }""")
                need(not pg.locator("#batch-preview button[data-batch-apply]:enabled").count(), "missing units allowed apply")
                need(result[0] and len(result[1]) == 3, result)
                need(all(row[3:5] == ["–","–"] and row[-1] == "Missing intensity unit" for row in result[1]), result)
                pg.keyboard.press("Escape")
                pg.wait_for_selector("#batch-preview", state="detached")
            pg.evaluate("""() => {
                const original = window.fetch;
                window.fetch = (url, init) => {
                    if (url !== "api/mantraces") return original(url, init);
                    window.fetch = original;
                    return Promise.resolve(new Response("", {status: 400}));
                };
            }""")
            pg.locator("#manint [data-batch]").first.click(timeout=8000)
            pg.wait_for_selector('#batch-preview:has-text("Preview unavailable")', timeout=8000)
            pg.locator("#batch-preview button").click()
            pg.wait_for_selector("#batch-preview", state="detached")
            pg.evaluate("""() => {
                const original = window.fetch;
                window.fetch = (url, init) => {
                    if (url !== "api/mantraces") return original(url, init);
                    window.fetch = original;
                    window.previewSignal = init.signal;
                    return new Promise((_, reject) => init.signal.addEventListener("abort", () => reject(init.signal.reason)));
                };
            }""")
            pg.locator("#manint [data-batch]").first.click(timeout=8000)
            wait_for_js(pg, "!!window.previewSignal", timeout=8000)
            pg.keyboard.press("Escape")
            wait_for_js(pg, "window.previewSignal.aborted && !document.getElementById('batch-preview')", timeout=8000)
            need(before == pg.evaluate(records), "preview saved integrations")
            pg.evaluate("""() => {
                E.files.forEach(f => f.vis = f.label === 'Sample_A' || f.file.startsWith('Sample_A.'));
                draw(E.panels.find(q => q.type === 'mrm'));
            }""")
            wait_for_js(pg, SHOWN % 1, timeout=10000)
            pg.set_viewport_size({"width": 1500, "height": 2200})
            ready(pg)
        step("preview keeps WIFF windows read-only when intensity units are absent", preview)
        def rows_grow():
            for n in (1, 5, 30):
                grow(n); g = geo[n] = pg.evaluate(GEO); shot(f"{n}rows")
                need(abs(g["ct"] - g["pb"]) <= 20, ("the card starts right under the chart panel", n, g["pb"], g["ct"]))
                need(abs(g["wt"] - g["ct"]) <= 60, ("the table follows the heading", n, g))
                need(g["sw"] <= g["cw"], ("no horizontal page scroll", g))
            # the box is the header plus one line per row while it fits, the cap (60 % of the viewport) beyond
            for n in (1, 5):
                g = geo[n]; want = g["head"] + n * g["row"]
                need(not g["scrolls"] and abs(g["wh"] - want) <= 6, ("height = header + rows, no scroll", n, g["wh"], want))
            need(geo[5]["wh"] > geo[1]["wh"] + 3 * geo[1]["row"], ("grows with the rows", geo[1]["wh"], geo[5]["wh"]))
            g = geo[30]; need(g["scrolls"] and g["wh"] <= g["vh"] * 0.6 + 2 and g["wh"] > geo[5]["wh"], ("30 rows: capped at 60 % of the viewport and scrolling inside", g))
        step("the table starts under the chart and grows with its rows (1, 5, 30), capped with an inner scroll", rows_grow)
        def batch_json():
            button = pg.locator("#manint [data-batch-json]")
            need(button.count() == 0, "ordinary integrations offered batch provenance")
            # Model the persisted record of an independently identified acquisition.
            # The other 30 integrations in this panel must never enter its download.
            match = pg.evaluate("""async () => {
                const p = E.panels.find(q => q.type === 'mrm' && q.ints.length);
                const f = E.files.find(x => x.file.startsWith('Sample_B.'));
                const t = (await getMrm(f.k))[0], sha = f.sha256;
                const batch = {version:1, sourceId:'a'.repeat(64), fileId:'b'.repeat(64),
                    revision:17, origin:'shifted', channel:'SIM', polarity:'+', q1:t.q1, q3:null,
                    transition:JSON.stringify([String(t.q1),t.ce,t.dwell]), unit:'number of detector counts'};
                const it = {id:E.seq++, k:f.k, key:'m|' + f.k + '|' + t.id, name:t.name, ion:t.name,
                    file:f.label, time:f.time, panel:p.title, a:1.923456789, b:2.234567891, bm:'zero', batch};
                f.sha256 = batch.fileId;
                pushIh(p);
                p.ints.push(it);
                window.finishBatchFixture = () => {
                    if (p._cmp) INTCMP.cancel(p);
                    HISTORY.undo();
                    f.sha256 = sha;
                    delete window.finishBatchFixture;
                };
                draw(p);
                return batch;
            }""")
            try:
                button.wait_for(timeout=10000)
                for width, height in [(1280, 800), (1440, 900), (1180, 820), (820, 1180), (390, 844)]:
                    pg.set_viewport_size({"width": width, "height": height})
                    box = button.bounding_box()
                    need(box and box["width"] >= 24 and box["height"] >= 24 and box["x"] + box["width"] <= width, box)
                pg.set_viewport_size({"width": 1500, "height": 2200})
                pg.evaluate("""async () => {
                    await loadScript('m:integra-confronto.js');
                    const p = E.panels.find(q => q.ints?.some(i => i.batch)), it = p.ints.find(i => i.batch);
                    INTCMP.begin(p, it, intSnap(p));
                    it.a = 2.01;
                }""")
                with pg.expect_download(timeout=10000) as dl:
                    button.press("Enter")
                need(dl.value.suggested_filename == "integration-batch.json", dl.value.suggested_filename)
                data = json.loads(dl.value.path().read_text())
                window = {"start_min": 1.923456789, "end_min": 2.234567891, "baseline": "zero"}
                need(data == {"format": "integration-batch/1", "windows": [{"batch": match, "currentWindow": window}]}, data)
            finally:
                pg.evaluate("window.finishBatchFixture()")
            button.wait_for(state="detached", timeout=10000)
            wait_for_js(pg, SHOWN % 30, timeout=10000)
        step("Batch JSON contains only the committed target and ignores a pending edit", batch_json)
        def no_shift():
            pg.evaluate("window.scrollTo(0, 0)")
            before = pg.evaluate(GEO)
            made[0] = 30
            pg.evaluate("(() => { const p = E.panels.find(q => q.type === 'mrm' && q._a); delInts(p, p.ints.slice(5)); })()"); wait_for_js(pg, SHOWN % 5, timeout=60000)
            g = pg.evaluate(GEO)
            need(g["pt"] == before["pt"] and abs(g["pb"] - before["pb"]) < 1, ("the chart does not move when rows come and go", before, g))
            made[0] = 5; grow(6)
            h = pg.evaluate(GEO)
            need(abs(h["pb"] - g["pb"]) < 1 and abs(h["ct"] - g["ct"]) < 1, ("a row added moves nothing above the table", g, h))
            need(abs((h["wh"] - g["wh"]) - g["row"]) <= 3, ("the new row is one row of height", g["wh"], h["wh"], g["row"]))
        step("a row added or removed moves nothing above the table", no_shift)
        def collapsed():
            grow(30) if made[0] < 30 else None
            if pg.evaluate("document.getElementById('manint-b').hidden"): pg.click("#manint .manint-tg")
            open_h = pg.evaluate(GEO)["ch"]
            pg.click("#manint .manint-tg"); g = pg.evaluate(GEO); shot("collapsed")
            need(g["hidden"] and g["ch"] < 80 and g["ch"] < open_h, ("collapsed = one compact line", g["ch"], open_h))
            need(abs(g["ct"] - g["pb"]) <= 20, ("still right under the chart", g))
            pg.click("#manint .manint-tg")
        step("closed it is one compact line, still under the chart", collapsed)
        def narrow():
            pg.set_viewport_size({"width": 390, "height": 844}); ready(pg)
            for n in (5, 30):
                if made[0] > n:
                    pg.evaluate(f"(() => {{ const p = E.panels.find(q => q.type === 'mrm' && q._a); delInts(p, p.ints.slice({n})); }})()"); made[0] = n
                else: grow(n)
                wait_for_js(pg, SHOWN % n, timeout=60000); ready(pg)
                g = pg.evaluate(GEO); shot(f"390px_{n}rows")
                need(abs(g["ct"] - g["pb"]) <= 20, ("390 px: right under the chart", n, g))
                need(g["sw"] <= g["cw"], ("390 px: no horizontal page scroll", g))
                need(g["wh"] <= g["vh"] * 0.6 + 2, ("390 px: capped", g))
            pg.set_viewport_size({"width": 1500, "height": 2200}); ready(pg)
        step("at 390 px: under the chart, capped, the table scrolls inside (no page scroll sideways)", narrow)
        def fullscreen():
            try:
                pg.evaluate("document.documentElement.requestFullscreen()"); ready(pg)
            except Exception:
                return          # headless Chromium may refuse: the layout rules above are the same ones
            if not pg.evaluate("!!document.fullscreenElement"): return
            g = pg.evaluate(GEO); shot("fullscreen")
            need(abs(g["ct"] - g["pb"]) <= 20 and g["wh"] <= g["vh"] * 0.6 + 2, ("full screen", g))
            pg.evaluate("document.exitFullscreen()")
        step("in full screen", fullscreen)
        def key_cols():
            pg.evaluate("window.scrollTo(0, 0)")
            heads = pg.evaluate("[...document.querySelectorAll('#manint thead th')].map(t => t.textContent.trim())")
            ia, ib = pg.evaluate("I18N.t('canali.manint.h.apex')"), pg.evaluate("I18N.t('canali.manint.h.area')")
            need(heads.index(ib) == heads.index(ia) + 1, ("Apex RT is immediately left of Area", heads))
            need(heads.index(ia) == heads.index(pg.evaluate("I18N.t('canali.manint.h.label')")) + 1, ("Apex RT follows the name", heads))
            r = pg.evaluate("""(() => { const q = s => [...document.querySelectorAll(s)], bg = e => getComputedStyle(e).backgroundColor, fw = e => +getComputedStyle(e).fontWeight;
              const th = q('#manint thead th.manint-key'), td = q('#manint tbody tr:first-child td.manint-key'), plain = document.querySelector('#manint tbody tr:first-child td:not(.manint-key):not(.num)');
              return { n: th.length, m: td.length, hb: th.map(bg), tb: td.map(bg), fw: td.map(fw).concat(th.map(fw)), pb: bg(plain), pw: fw(plain) }; })()""")
            need(r["n"] == 2 and r["m"] == 2, ("exactly two emphasised columns, header and cells", r))
            need(all(w >= 600 for w in r["fw"]) and r["pw"] < 600, ("semi-bold only on the two columns", r))
            need(all(b != r["pb"] for b in r["hb"] + r["tb"]), ("a tinted background on the two columns, header included", r))
        step("Apex RT sits left of Area; both columns are semi-bold on a tint, header included", key_cols)
        def sw_colour():
            probe = """(() => { const f = E.files.find(x => x.file.startsWith('Sample_A.')), c = document.querySelector('#manint tbody tr:first-child td:nth-child(2)'), sw = c.querySelector('.manint-sw'),
              d = document.createElement('i'); d.style.background = f.color; return { want: d.style.backgroundColor, got: sw && sw.style.backgroundColor, hidden: sw && sw.getAttribute('aria-hidden'), text: c.textContent.trim(), name: f.file.replace(/\\.wiff$/i, '') }; })()"""
            g = pg.evaluate(probe)
            need(g["got"] and g["got"] == g["want"] and g["hidden"] == "true", ("the square is the sample colour and decorative", g))
            need(g["text"] != "" , ("the sample name stays as text", g))
            pg.evaluate("(() => { const f = E.files.find(x => x.file.startsWith('Sample_A.')); f.color = '#123456'; f.colorSet = true; draw(E.panels.find(q => q.type === 'mrm' && q._a)); })()")
            wait_for_js(pg, "(() => { const s = document.querySelector('#manint tbody tr:first-child .manint-sw'); return !!s && s.style.backgroundColor === 'rgb(18, 52, 86)'; })()", timeout=30000)
            shot("swatch")
        step("the sample colour square equals the sample colour and follows a change", sw_colour)
        def apply_batch():
            # Reuse the real SIM signals, identity worker and follow replies. Model separate
            # acquisitions for the four samples in this single synthetic WIFF container.
            pg.evaluate("""async () => {
                const p = E.panels.find(q => q.type === 'mrm' && q.ints?.length);
                const src = p.ints[0];
                p.ints = [{id:src.id, key:src.key, k:src.k, ion:src.ion, name:src.name,
                    file:src.file, panel:src.panel, a:src.a, b:src.b, bm:'zero'}];
                for (const f of E.files) {
                    f.vis = true;
                    f.sha256 = (f.k + 1).toString(16).repeat(64);
                    f.excluded = f.label === 'Blank' || f.file.startsWith('Blank.');
                    for (const t of await getMrm(f.k)) t.intensity_unit = 'number of detector counts';
                }
                draw(p);
            }""")
            panel = "E.panels.find(q => q.type === 'mrm' && q.ints?.length)"
            wait_for_js(pg, f"new Set({panel}._a.sr.map(s => s.k)).size === 4 && {panel}.ints[0].area > 0", timeout=10000)
            ready(pg)
            apply = pg.locator("#batch-preview button[data-batch-apply]")
            def measured():
                pg.locator("#manint [data-batch]").first.click(timeout=8000)
                pg.wait_for_selector("#batch-preview tbody tr", timeout=10000)
                rows = pg.locator("#batch-preview tbody tr").evaluate_all("rs => rs.map(r => [...r.cells].map(c => c.textContent))")
                need(len(rows) == 3 and sum(len(r) == 8 and r[5] != "–" for r in rows) == 2, rows)
                need(apply.is_visible() and apply.is_enabled(), rows)

            snapshot = f"[JSON.stringify({panel}.ints), HISTORY.stack.v.length]"
            before = pg.evaluate(snapshot)
            measured()
            pg.keyboard.press("Escape")
            pg.wait_for_selector("#batch-preview", state="detached")
            need(pg.evaluate(snapshot) == before, "cancel wrote integrations or history")

            measured()
            pg.evaluate(f"{panel}.ints[0].a += 0.01")
            edited = pg.evaluate(snapshot)
            apply.click(timeout=8000)
            need(pg.evaluate(snapshot) == edited, "stale confirmation wrote integrations or history")
            if pg.locator("#batch-preview[open]").count():
                pg.keyboard.press("Escape")
            pg.wait_for_selector("#batch-preview", state="detached")
            pg.evaluate(f"a => {{ {panel}.ints[0].a = a; }}", json.loads(before[0])[0]["a"])

            measured()
            apply.click(timeout=8000)
            pg.wait_for_selector("#batch-preview", state="detached")
            need(pg.evaluate("HISTORY.stack.v.length") == before[1] + 1, "expected one batch history entry")
            wait_for_js(pg, f"{panel}.ints.length === 3 && {panel}.ints.every(i => i.area > 0)", timeout=10000)
            check = """p => {
                const [src, ...targets] = p.ints;
                if (new Set(p.ints.map(i => i.area)).size !== 3 || new Set(p.ints.map(i => i.k)).size !== 3)
                    throw Error('Expected separate areas for A, B and C');
                for (const it of targets) {
                    const b = it.batch, f = E.files[it.k];
                    if (f.excluded || it.fol || it.bm !== 'zero' || it.base || it.bl || it.snap ||
                        b?.version !== 1 || b.sourceId !== E.files[src.k].sha256 || b.fileId !== f.sha256 ||
                        b.channel !== 'SIM' || b.polarity !== '+' || !b.transition || b.q3 !== null ||
                        b.unit !== 'number of detector counts' || !Number.isSafeInteger(b.revision) ||
                        !['applied','shifted'].includes(b.origin) || !(it.a < it.b) ||
                        ['area','height','snr','sn','rt','y'].some(k => k in b))
                        throw Error(JSON.stringify(it));
                }
                return p.ints.map(({id,key,a,b,bm,batch}) => [id,key,a,b,bm,batch]);
            }"""
            committed = pg.evaluate(f"({check})({panel})")
            pg.keyboard.press("Control+z")
            wait_for_js(pg, f"{panel}.ints.length === 1 && {panel}.ints[0].area > 0", timeout=10000)
            need(pg.evaluate(snapshot) == before, "one undo must restore the source alone")
            pg.keyboard.press("Control+y")
            wait_for_js(pg, f"{panel}.ints.length === 3 && {panel}.ints.every(i => i.area > 0)", timeout=10000)
            need(pg.evaluate(f"({check})({panel})") == committed, "redo changed target identities or windows")
        step("only confirmed SIM targets persist in one undoable batch", apply_batch)
        step("no page error", lambda: (lambda e: e and throw(e))([x for x in r.errs if x[0] == "pageerror"]))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
sys.exit(1 if any(s.startswith("FAIL") for _, s in steps) else 0)
