"""Carry-over in the card «Integrations»: with a sample and a wash opened after it, the bars button opens a dialog with the area left in the wash
in % of the sample, the same number the engine gives (api/samples/carryover); with no blank open the button is grey and says why.
Needs the site and the .wasm (python tools/prepara_sito.py)."""
# covers: mzlab/web/carryover, mzlab/web/integrazioni-manuali
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import numpy as np
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds

step = steps = Steps()
site = ROOT / "site"
if not (site / "index.html").exists() or not (site / "static" / "wasm" / "mzlab_wasm.js").exists():
    print("  ", ("site", "FAIL site/ or site/static/wasm not built: run python tools/prepara_sito.py")); sys.exit(1)
D = HERE / "shots" / "carryover_tmp"; D.mkdir(parents=True, exist_ok=True)      # synthetic full scans (no laboratory data in this repository)
# the wash is the same run 150 «minutes» later: about 0.5 % of the signal is left, an invented carry-over
ds.full_scan(D / "C_FullMass-t0.mzML", 0, np.random.default_rng(41)); ds.full_scan(D / "wash_1.mzML", 150, np.random.default_rng(42))
SHOT = os.environ.get("MZLAB_SHOT_DIR", "")
r = Run(port=8875, wd="/tmp/wd_carryover")
XP = "E.panels.find(p=>p.type==='xic')"
try:
    with sync_playwright() as p:
        pg = r.page(p); errs = r.errs
        pg.set_viewport_size({"width": 1280, "height": 900})
        pg.wait_for_selector("#drop", timeout=120000)
        pg.set_input_files("#pick", [str(D / "C_FullMass-t0.mzML"), str(D / "wash_1.mzML")])
        pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 2", timeout=120000)
        pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
        pg.wait_for_function("E.files.length >= 2 && E.pending.length === 0", timeout=120000)
        pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]})")
        def roles():
            kinds = pg.evaluate("E.files.map(f => SAMPLES_DOC.kindOf(f))")
            assert kinds == ["sample", "blank"], kinds
        step("the wash opened after the sample is a blank", roles)
        def windows():
            # the same window on each file, shown one at a time (the bar's file chooser)
            x = None
            for i in (0, 1):
                pg.evaluate(f"activeFile(E.files[{i}].k)")
                pg.wait_for_function(f"{XP} && {XP}._a && {XP}._a.sr && {XP}._a.sr.length === 1 && {XP}._a.sr[0].k === E.files[{i}].k", timeout=60000)
                if x is None:
                    x = pg.evaluate(f"(()=>{{const s={XP}._a.sr[0];let k=0;s.y.forEach((v,i)=>{{if(v>s.y[k])k=i}});return s.x[k]}})()")
                pg.evaluate(f"(()=>{{const p={XP};setActive(p);p.imode=null;intTargets(p,{x},null).forEach(s=>autoInt(p,s,{x}))}})()")
                pg.wait_for_function(f"{XP}.ints.length === {i + 1}", timeout=60000)
            # both files ticked: the card lists the windows of the files shown
            pg.evaluate("E.files.forEach(f => { f.vis = true; }); renderFileList(); redrawAll()")
            pg.wait_for_function("window.MANTR && MANTR.csv().split('\\n').filter(l => l && !l.includes(',sum,')).length === 3", timeout=60000)
        step("the window has a row in both files", windows)
        def dialog():
            b = pg.locator("#manint [data-carry]")
            b.wait_for(timeout=30000)
            assert not b.is_disabled(), b.get_attribute("title")
            # the synthetic files have no start time: the ones typed in the table
            pg.evaluate("NB.sampleEx = {'C_FullMass-t0.mzML': {acq: '2031-02-03 10:00'}, 'wash_1.mzML': {acq: '2031-02-03 10:30'}}")
            b.click()
            pg.wait_for_selector("#carry-dlg[open] .carry-tab tbody tr", timeout=60000)
            cells = pg.locator("#carry-dlg .carry-tab tbody tr").first.locator("td").all_inner_texts()
            assert cells[0] == "wash_1.mzML" and cells[1] == "1" and cells[2] == "C_FullMass-t0.mzML", cells
            pct = float(cells[5])
            # the engine's own number for the same tables (the bytes the CLI gives)
            want = pg.evaluate("""(async () => { const v = JSON.parse(await (await fetch('api/samples/carryover', {method: 'POST', body: JSON.stringify(
                {samples: SAMPLES_DOC.doc(E.files), table: MANTR.csv()})})).text()); return v.rows[0].carryover_pct; })()""")
            assert pct == want and 0.05 < pct < 5, (pct, want)
            if SHOT:
                pg.screenshot(path=os.path.join(SHOT, "carryover.png"), full_page=False)
            pg.keyboard.press("Escape")
            pg.wait_for_function("!document.querySelector('#carry-dlg[open]')", timeout=10000)
        step("the dialog shows the wash after the sample with the engine's percent", dialog)
        def by_time():
            def seen(times):
                pg.evaluate("t => { NB.sampleEx = Object.fromEntries(Object.entries(t).map(([f, acq]) => [f, {acq}])); }", times)
                pg.locator("#manint [data-carry]").click()
                pg.wait_for_selector("#carry-dlg[open] .carry-tab tbody tr", timeout=60000)
                cells = pg.locator("#carry-dlg .carry-tab tbody tr").first.locator("td").all_inner_texts()
                said = pg.locator("#carry-dlg [data-carry-order]").inner_text()
                pg.keyboard.press("Escape")
                pg.wait_for_function("!document.querySelector('#carry-dlg[open]')", timeout=10000)
                return cells[2], said
            # without the times the list is not the order of the run: no injection before the wash, and the dialog says why
            before, said = seen({})
            assert before == "" and "not known" in said, (before, said)
            # the wash ran first although it is the last of the list: nothing was injected before it
            before, said = seen({"C_FullMass-t0.mzML": "2031-02-03 10:30", "wash_1.mzML": "2031-02-03 10:00"})
            assert before == "" and "start times" in said, (before, said)
            before, said = seen({"C_FullMass-t0.mzML": "2031-02-03 10:00", "wash_1.mzML": "2031-02-03 10:30"})
            assert before == "C_FullMass-t0.mzML" and "start times" in said, (before, said)
            seen({})
        step("only the start times of the files give the order; without them the dialog says that it is not known", by_time)
        def refresh():
            result = pg.evaluate("""async () => {
                const previous = MANTR.csv(), fetch0 = window.fetch, open0 = CARRYOVER.open;
                let release, started, received;
                const gate = new Promise(resolve => { release = resolve; });
                try {
                    window.fetch = async (url, opts) => {
                        if (url === "api/mantraces") { started = true; await gate; }
                        return fetch0(url, opts);
                    };
                    CARRYOVER.open = tables => { received = tables[1]; };
                    const window2 = E.panels.find(p => p.type === "xic").ints[1];
                    window2.b = (window2.a + window2.b) / 2;
                    const job = MANINT.now();
                    for (let n = 0; !started && n < 60; n++) await new Promise(requestAnimationFrame);
                    if (!started) throw new Error("No trace refresh");
                    document.querySelector("#manint [data-carry]").click();
                    await new Promise(requestAnimationFrame);
                    release();
                    await job;
                    for (let n = 0; !received && n < 60; n++) await new Promise(requestAnimationFrame);
                    return [previous !== MANTR.csv(), received === MANTR.csv()];
                } finally { release(); window.fetch = fetch0; CARRYOVER.open = open0; }
            }""")
            assert result == [True, True], result
        step("a report waits for the edited window's new area", refresh)
        def retry():
            result = pg.evaluate("""async () => {
                const original = window.fetch, win = E.panels.find(p => p.type === "xic").ints[1];
                const old = win.b;
                try {
                    win.b = (win.a + win.b) / 2;
                    window.fetch = (url, opts) => url === "api/mantraces"
                        ? Promise.resolve(new Response("failed", {status: 500})) : original(url, opts);
                    const failed = await MANINT.now();
                    window.fetch = original;
                    const recovered = await MANINT.now();
                    return [failed, recovered, !!MANTR.csv()];
                } finally { window.fetch = original; win.b = old; await MANINT.now(); }
            }""")
            assert result == [False, True, True], result
        step("a failed refresh is retried with the same window", retry)
        def failed_csv():
            result = pg.evaluate("""async () => {
                const original = window.fetch, toast = window.toast;
                let notices = 0;
                try {
                    window.toast = () => { notices++; };
                    window.fetch = async (url, opts) => JSON.parse(opts.body).format === "csv"
                        ? new Response("failed", {status: 500}) : new Response('{"rows":[]}');
                    await CARRYOVER.open(["table"]);
                    return [notices, !!document.querySelector("#carry-dlg[open]")];
                } finally { window.fetch = original; window.toast = toast; }
            }""")
            assert result == [1, False], result
        step("a failed CSV response leaves the download unavailable", failed_csv)
        def newest():
            result = pg.evaluate("""async () => {
                const original = window.fetch, download = window.dl;
                let release, csv;
                const gate = new Promise(resolve => { release = resolve; });
                try {
                    window.fetch = async (url, opts) => {
                        if (url !== "api/samples/carryover") return original(url, opts);
                        const {table, format} = JSON.parse(opts.body);
                        if (table === "older") await gate;
                        const rows = [{id:table, blank:"wash", previous:"std", position:1, reason:"measured"}];
                        return new Response(format === "csv" ? table : JSON.stringify({rows}));
                    };
                    window.dl = (_, text) => { csv = text; };
                    const old = CARRYOVER.open(["older"]);
                    await CARRYOVER.open(["latest"]);
                    release();
                    await old;
                    const dlg = document.getElementById("carry-dlg");
                    dlg.querySelector("[data-carry-dl]").click();
                    dlg.close();
                    return [dlg.querySelector("tbody th").textContent, csv];
                } finally { release(); window.fetch = original; window.dl = download; }
            }""")
            assert result == ["latest", "latest"], result
        step("a slow earlier request cannot replace the rows or CSV", newest)
        def grey():
            pg.evaluate("E.files[1].role = 'sample'; renderFileList()")
            pg.wait_for_function("document.querySelector('#manint [data-carry]') && document.querySelector('#manint [data-carry]').disabled", timeout=30000)
            b = pg.locator("#manint [data-carry]")
            t = b.get_attribute("title") or b.get_attribute("data-tip")      # the page's tooltips move `title` to `data-tip`
            assert t and "Blank" in t, t
        step("with no blank the button is grey and its tooltip says why", grey)
        bad = [e for e in errs if e[0] in ("pageerror", "console.error")]
        step("no page errors", lambda: (_ for _ in ()).throw(AssertionError(bad[:3])) if bad else None)
finally:
    r.close()
for s in steps: print("  ", s)
