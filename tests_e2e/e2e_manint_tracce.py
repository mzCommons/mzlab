"""The card «Integrations» lists the windows drawn on an XIC too (engine route api/mantraces, manint::table_text), and its numbers are those stored on the
window records: area, height and apex, on an XIC and on the TIC; with the optional columns on (S/N of a noise zone, w1/2, plates, tailing, quality) the engine fills the figures in.
Needs the site and the .wasm (python tools/prepara_sito.py)."""
# covers: mzlab/web/integrazioni-tracce, mzlab/web/integrazioni-manuali, mzlab/web/rust-bridge
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import numpy as np
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
site = ROOT / "site"
if not (site / "index.html").exists() or not (site / "static" / "wasm" / "mzlab_wasm.js").exists():
    print("  ", ("site", "FAIL site/ or site/static/wasm not built: run python tools/prepara_sito.py")); sys.exit(1)
D = HERE / "shots" / "manint_tracce_tmp"; D.mkdir(parents=True, exist_ok=True)      # synthetic full scans (no laboratory data in this repository)
ds.full_scan(D / "B_FullMass-t0.mzML", 0, np.random.default_rng(2026)); ds.full_scan(D / "B_FullMass-t15.mzML", 15, np.random.default_rng(2027))
r = Run(port=8871, wd="/tmp/wd_manint_tracce")
XP = "E.panels.find(p=>p.type==='xic')"
try:
    with sync_playwright() as p:
        pg = r.page(p); errs = r.errs
        pg.wait_for_selector("#drop", timeout=120000)
        pg.set_input_files("#pick", [str(D / "B_FullMass-t0.mzML"), str(D / "B_FullMass-t15.mzML")])
        pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 2", timeout=120000)
        pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
        pg.wait_for_function("E.files.length >= 2 && E.pending.length === 0", timeout=120000)
        pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]})"); pg.wait_for_function("E.panels.some(p=>p.type==='xic'&&p._a&&p._a.sr&&p._a.sr.length)", timeout=60000)
        pg.evaluate(f"(()=>{{const p={XP};setActive(p);p.imode=null;p.intf='all'}})()")
        x = pg.evaluate(f"(()=>{{const s={XP}._a.sr[0];let k=0;s.y.forEach((v,i)=>{{if(v>s.y[k])k=i}});return s.x[k]}})()")
        pg.evaluate(f"(()=>{{const p={XP};intTargets(p,{x},null).forEach(s=>autoInt(p,s,{x}))}})()")
        TP = "E.panels.find(p=>p.type==='chrom')"
        pg.evaluate(f"(()=>{{const p={TP};setActive(p);p.imode=null;p.intf='all';const s=p._a.sr[0];let k=0;s.y.forEach((v,i)=>{{if(v>s.y[k])k=i}});intTargets(p,s.x[k],null).forEach(q=>autoInt(p,q,s.x[k]))}})()")
        pg.wait_for_function(f"{TP}.ints.length > 0", timeout=60000)
        pg.wait_for_function("document.querySelector('#manint') && !document.querySelector('#manint').hidden && document.querySelector('#manint-x tbody tr')", timeout=60000)
        pg.wait_for_function("MANTR.count() > 0", timeout=60000)
        def card():
            n = pg.evaluate("E.panels.reduce((a,p)=>a+p.ints.length,0)"); assert n >= 1
            assert pg.locator("#manint-x tbody tr").count() == n, (n, pg.locator("#manint-x tbody tr").count())
            assert f"({n})" in pg.inner_text("#manint-h")
            heads = pg.locator("#manint-x th").all_inner_texts()
            for h in ["Panel", "Channel", "Sample", "Conc.", "Below the line", "Correction"]: assert h in heads, (h, heads)
        step("the card has a row per window drawn on the XIC, with panel, conc., below and correction columns", card)
        def parity():
            dlg = pg.evaluate("E.panels.flatMap(p => p.ints.map(r => ({panel: ptitle(p.title), file: r.file, a: r.a, b: r.b, area: r.area, height: r.height, rt: r.rt})))")
            rows = pg.evaluate("(() => { const [h, ...b] = MANINT.rows(MANTR.csv()); const c = n => h.indexOf(n); return b.map(r => ({panel: r[c('panel')], below: +r[c('below')] || 0, corr: r[c('correction')], sample: r[c('sample')], a: +r[c('start_min')], b: +r[c('end_min')], area: +r[c('area')], height: +r[c('height')], rt: +r[c('apex_rt_min')]})); })()")
            assert len(dlg) == len(rows) and dlg, (dlg, rows)
            for d in dlg:
                r = next(r for r in rows if r["panel"] == d["panel"] and r["sample"] in d["file"] and abs(r["a"] - min(d["a"], d["b"])) < 6e-4)
                for k in ("area", "height"): assert abs(r[k] - d[k]) <= 1e-4 * max(abs(d[k]), 1), (k, d, r)
                assert abs(r["rt"] - d["rt"]) < 6e-4, (d, r)
            assert len({d["panel"] for d in dlg}) >= 2, dlg      # the XIC and the TIC are both compared
        step("area, height and apex of the card are those of the window records", parity)
        def figures():
            # a noise zone for each trace (the first tenth of it), the three optional groups on; then the card asks the engine again
            pg.evaluate("""(() => { for (const p of E.panels) { if (!p.ints || !p.ints.length || ESP.mrm(p)) continue;
              const it = p.ints[0], s = p._a.sr.find(q => q.key === it.key), n = Math.floor(s.x.length / 10); setNoiseZone(p, it, [s.x[0], s.x[n]]); }
              COMMANDS.run('peaks.settings', COMMANDS.GLOBAL, () => { INTOPT.sn = INTOPT.par = INTOPT.q = true; }); E.panels.forEach(p => draw(p)); })()""")
            pg.wait_for_function("MANINT.rows(MANTR.csv())[0].includes('gaussian') && MANINT.rows(MANTR.csv())[0].includes('sn_zone')", timeout=60000)
            heads = pg.locator("#manint-x th").all_inner_texts()
            for h in ["S/N (noise zone)", "w½ (min)", "N (plates)", "Tailing (USP, 5%)", "Gaussian similarity", "Asymmetry 10%", "Noise score"]: assert h in heads, (h, heads)
            rows = pg.evaluate("""(() => { const [h, ...b] = MANINT.rows(MANTR.csv()); const c = n => h.indexOf(n); return b.map(r => ({panel: r[c('panel')],
              sn: r[c('sn_zone')], w50: r[c('w_half_min')], N: r[c('plates')], T: r[c('tailing')], qg: r[c('gaussian')], qa: r[c('asymmetry')], qn: r[c('noise_score')]})); })()""")
            for r in rows:      # numbers when present, never NaN text; the values themselves are tested in Rust (manint_fig_tests.rs)
                for k in ("sn", "w50", "N", "T", "qg", "qa", "qn"): assert r[k] == "" or float(r[k]) == float(r[k]), (k, r)
                if r["w50"] != "": assert float(r["w50"]) > 0 and float(r["N"]) > 0, r
            assert any(r["sn"] != "" for r in rows) and any(r["N"] != "" for r in rows), rows
        step("with the optional columns on, S/N, w1/2, plates, tailing and quality are filled in by the engine", figures)
        def excel():
            with pg.expect_download() as dl: pg.click("#manint [data-xlsx]")
            assert dl.value.suggested_filename.endswith(".xlsx"), dl.value.suggested_filename
        step("the card exports its tables to Excel", excel)
        def trace_changes():
            # Reuse the same arrays and trace key so object identity cannot mask a stale measurement.
            pg.evaluate("""async () => {
                const p = E.panels.find(p => p.type === 'xic' && p.ints.length);
                const it = p.ints[0], series = p._a.sr, saved = p.ints;
                const s = {key: it.key, x: [0, 1, 2], y: [0, 1, 0]};
                const check = async expected => {
                    if (!await MANTR.sync()) throw Error('Reused a stale trace');
                    const [head, ...rows] = MANINT.rows(MANTR.csv());
                    const row = rows.find(r => r[0] === 'shape check');
                    if (!row || +row[head.indexOf('area')] !== expected) throw Error('Expected area ' + expected);
                    if (await MANTR.sync() !== false) throw Error('Unchanged trace missed the cache');
                };
                try {
                    p.ints = [{...it, a:0, b:2, bm:'zero', ion:'shape check'}];
                    p._a.sr = [s];
                    await check(60);
                    s.y.splice(0, 2, 1, 0);
                    await check(30);
                    s.x[1] = 0.5;
                    await check(15);
                } finally {
                    p.ints = saved; p._a.sr = series;
                    await MANTR.sync();
                }
            }""")
        step("same-sum edits and changes to RT refresh the measured area", trace_changes)
        def late_body():
            # Let the first response arrive, but hold its body until a newer
            # measurement (or removal of all windows) has finished.
            pg.evaluate("""async () => {
                const panels = E.panels.filter(p => p.ints?.length && !ESP.mrm(p));
                const saved = panels.map(p => p.ints);
                const it = saved[0][0], ion = it.ion, original = window.fetch;
                for (const clear of [false, true]) {
                    let entered, release;
                    const reading = new Promise(resolve => { entered = resolve; });
                    const body = new Promise(resolve => { release = resolve; });
                    try {
                        it.ion = 'old trace';
                        window.fetch = (url, ...args) => {
                            if (url !== 'api/mantraces') return original(url, ...args);
                            window.fetch = original;
                            return Promise.resolve({ ok: true, text() { entered(); return body; } });
                        };
                        const pending = MANTR.sync();
                        await Promise.race([reading, pending.then(() => { throw Error('No body read'); })]);
                        if (clear) panels.forEach(p => { p.ints = []; });
                        else it.ion = 'new trace';
                        await MANTR.sync();
                        const latest = MANTR.csv();
                        if (clear ? latest !== '' : !latest.includes('new trace')) throw Error('Bad control');
                        release('obsolete response');
                        const changed = await pending;
                        if (MANTR.csv() !== latest || changed !== false) throw Error('Stale trace result');
                    } finally {
                        window.fetch = original;
                        release('');
                        panels.forEach((p,i) => { p.ints = saved[i]; });
                        it.ion = ion;
                        await MANTR.sync();
                    }
                }
            }""")
        step("late trace bodies cannot overwrite a newer table or revive deleted windows", late_body)
        def places():
            # The list changes place while one file is hidden: its rows are measured again on the same trace, not on the provisional TIC of the loading.
            pg.evaluate("setVisOf(E.files, true)"); ready(pg); wait_for_js(pg, f"{TP}._a.sr.length === 2")
            pg.evaluate(f"(()=>{{const p={TP};E.panels.forEach(q=>{{q.ints=[]}});setActive(p);p._a.sr.forEach(s=>{{const k=s.y.indexOf(Math.max(...s.y));addInt(p,s,s.x[k]-.4,s.x[k]+.4,true,true);addInt(p,s,3,4,true,true)}})}})()"); ready(pg)
            ROWS = """async () => { for (let i = 0; i < 40 && await MANTR.sync() !== false; i++); const [h, ...b] = MANINT.rows(MANTR.csv()), c = ['file', 'start_min', 'end_min', 'area', 'height', 'snr'].map(n => h.indexOf(n));
              return [b.map(r => c.map(i => r[i]).join(' ')).sort(), E.panels.flatMap(p => p.ints.map(i => [i.file, i.a, i.b, i.area, i.height].join(' '))).sort()]; }"""
            want = pg.evaluate(ROWS); assert len(want[0]) == 4 and len(want[1]) == 4, want
            pg.evaluate("soloFile(E.files[0])"); ready(pg); assert pg.evaluate(ROWS) == want, "one file shown"
            pg.evaluate("reorderFiles(1, 0, true)"); ready(pg); got = pg.evaluate(ROWS); assert got == want, (want, got)
            pg.evaluate("setVisOf(E.files, true)"); ready(pg); got = pg.evaluate(ROWS); assert got == want, (want, got)
        step("the areas stay the same when the files change place", places)
        bad = [e for e in errs if e[0] in ("pageerror", "console.error")]
        step("no page errors", lambda: (_ for _ in ()).throw(AssertionError(bad[:3])) if bad else None)
finally:
    r.close()
for s in steps: print("  ", s)
