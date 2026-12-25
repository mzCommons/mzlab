"""A file moved in the list or taken out of it: every panel still shows the data of the file it names. The answers a panel keeps belong to the file, not to its place in the list.
Three invented files whose values say which file they are from: file n has an ion with the apex at n min, a UV band of 100 n mAU, a pump at 100 n bar and MS2 windows of 0.4 n on each side."""
# covers: mzlab/web/file-index.js, mzlab/web/uv-spettro.js, mzlab/web/gradiente.js, mzlab/web/xic-lente.js, mzlab/web/ricerca-dove.js, mzlab/web/spettro.js, mzlab/web/mappa.js, mzlab/web/scroll.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from lib import *
sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici as ds, dati_sintetici_uv as du
D = Path("/tmp/file_place_e2e"); D.mkdir(exist_ok=True)
FILES = {"one": 1, "two": 2, "three": 3}
def write(name, n):
    specs, rts, wl = [], np.arange(1, 81) * .05, np.arange(200., 301., 2)
    for i, t in enumerate(rts):
        specs.append(ds._spec(2 * i, round(t, 4), np.array([150.1, 400.4]), np.array([1e5 * n * np.exp(-.5 * ((t - n) / .1) ** 2) + 10, 50.])))
        q = 300. + 10 * n; specs.append(ds._spec(2 * i + 1, round(t + .01, 4), np.array([110.1, 220.2]), np.array([1000. * n, 500.]), level=2, prec=q, ce=20, iso=(q - .4 * n, q + .4 * n)))
    for i, t in enumerate(rts):
        y = 100. * n * np.exp(-.5 * ((wl - 254) / 10) ** 2)
        specs.append(f'<spectrum index="{len(specs)}" id="uv={i}" defaultArrayLength="{wl.size}">' + du._cvp("MS:1000804", "electromagnetic radiation spectrum") + du._cvp("MS:1000016", "scan start time", f"{t}", du._MIN)
                     + '<userParam name="intensity unit" value="mAU"/><binaryDataArrayList count="2">' + du._arr("MS:1000617", "wavelength array", wl, 32) + du._arr("MS:1000515", "intensity array", y, 32) + "</binaryDataArrayList></spectrum>")
    pump = ds._chrom(1, "Pump Pressure 1", rts, np.full(rts.size, n * 1e7), '<cvParam cvRef="MS" accession="MS:1003019" name="pressure chromatogram" value=""/>', "pascal")
    ds._write(D / f"{name}.mzML", specs, [ds._chrom(0, "TIC", rts, np.full(rts.size, 1e5)), pump])
for name, n in FILES.items(): write(name, n)
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " ".join(str(e).split())[:600]))
r = Run(port=9306, wd="/tmp/wd_file_place")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 1800})
        pg.set_input_files("#pick", [str(D / f"{n}.mzML") for n in FILES]); wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.length >= 3", 60000); ready(pg)
        pg.evaluate("""(async () => { UIP.xicLens = true; await loadScript('ricerca.js'); await loadScript('ricerca-dove.js'); window.UVSPEC ||= await import(new URL('static/uv-spettro.js', location.href)); setTab('full'); soloFile(E.files[0]);
            await UVSPEC.open(E.panels.find(p => p.type === 'chrom' && p.tab === 'full'), 0, 1, 1); addPanel('map', { k: 0 }); })()"""); ready(pg)
        # one panel of each kind goes from file to file: MS1 and MS2 together, then only the file of the tab is on
        # (the wheel ends the scroll to the block of the file, which would keep the page busy for 3.5 s each time)
        SHOW = """([n, i, tab]) => { const of = t => E.files.find(f => f.file === `${n}.mzML#${t === 'ms2' ? 'MS2' : 'MS1'}`); setTab(tab);
            for (const p of E.panels) if (p.type !== 'chrom') { p.k = of(p.tab).k; if (p.type === 'spec') { p.r0 = p.r1 = p.uv || p.tab === 'ms2' ? 1 : i; p.si = null; } } else { p.overlay = 'press'; p.cur = 2; }
            soloFile(of(tab)); E.panels.filter(p => p.tab === tab).forEach(p => { ctl(p); draw(p); }); dispatchEvent(new Event('wheel')); }"""
        P = "const P = (t, uv) => E.panels.find(p => p.type === t && p.tab === 'full' && !!p.uv === !!uv), top = t => t.rt[t.y.indexOf(Math.max(...t.y))];"
        def shown(n):
            """What the panels show for a file; `right` is what they must show."""
            i, o = FILES[n], {}
            pg.evaluate(SHOW, [n, i, "full"]); ready(pg)
            o["UV spectrum"], o["UV table"], o["UV band"] = pg.evaluate(f"(() => {{ {P} const p = P('spec', 1), max = y => Math.round(Math.max(...y)); return [max(p._a.uvd.y), max(TDATI_P.data(p).rows.map(r => +r[1])), max(UVSPEC.bandTrace(p.k, 254, 1).y)]; }})()")
            o["pump"] = pg.evaluate(f"(() => {{ {P} return GRADIENTE.cursorText(P('chrom')); }})()").split()[-2:]
            pg.evaluate(f"(() => {{ {P} XICLENS.show(P('spec'), 150.1); }})()"); wait_for_js(pg, f"(() => {{ {P} return !!XICLENS.trace(P('spec')); }})()")
            o["lens"] = pg.evaluate(f"(() => {{ {P} const t = top(XICLENS.trace(P('spec'))); XICLENS.closeAll(); return t; }})()")
            o["where"] = pg.evaluate("async n => (await RICDOVE.groups(150.1))[0].rows.map(r => r.html.replace(/<[^>]+>/g, '')).find(t => t.startsWith(n + ' ')).match(/apex ([0-9.]+)/)[1]", n)
            pg.evaluate(f"i => {{ {P} const p = P('map'), s = p._mz; s.mir = true; MAPPA.layoutNow(p); s.lock = {{ rt: i, mz: 150.1 }}; draw(p); }}", i); ready(pg)
            o["map"] = pg.evaluate(f"(() => {{ {P} const s = P('map')._mz; return [top(s.xic.tr[0]), Math.round(Math.max(...s.spec.y) / 1e5)]; }})()")
            pg.evaluate(SHOW, [n, i, "ms2"]); ready(pg)
            o["window"] = pg.evaluate("(() => { const p = E.panels.find(p => p.type === 'spec' && p.tab === 'ms2'), w = p._win; return w && [w.lo, w.hi]; })()")
            o["library precursor"] = pg.evaluate("LIB.queryOf(E.panels.find(p => p.type === 'spec' && p.tab === 'ms2')).prec")
            o["MS2 channel"] = pg.evaluate("async () => { const c = await CANALI.canali(E.panels.find(p => p.type === 'spec' && p.tab === 'ms2').k); return +c.channels.find(x => x.ms_level === 2).group.split('|')[2]; }")
            o["MS2 scans"] = pg.evaluate("async () => { const k = E.panels.find(p => p.type === 'spec' && p.tab === 'ms2').k; if (!DDA.ready(k)) await DDA.get(k); return DDA.ready(k).prec[0]; }")
            return o
        def right(n):
            i = FILES[n]; q = 300 + 10 * i
            return {"UV spectrum": 100 * i, "UV table": 100 * i, "UV band": 100 * i, "pump": [str(100 * i), "bar"], "lens": i, "where": f"{i}.00", "map": [i, i], "window": [round(q - .4 * i, 4), round(q + .4 * i, 4)], "library precursor": q, "MS2 channel": q, "MS2 scans": q}
        def all_right():
            bad = [(n, k, v, right(n)[k]) for n in pg.evaluate("[...new Set(E.files.filter(f => !f.gone).map(f => f.file.split('.')[0]))]") for k, v in shown(n).items() if v != right(n)[k]]
            assert not bad, bad
        def order(): return pg.evaluate("[...new Set(E.files.map(f => f.file.split('.')[0]))]")
        def move():
            for part in ("MS1", "MS2"): pg.evaluate("part => { const of = n => E.files.find(f => f.file === `${n}.mzML#${part}`).k; reorderFiles(of('three'), of('one'), true); }", part)
            ready(pg); assert order()[0] == "three", order(); all_right()
        def remove():
            pg.evaluate("n => removeAllFiles(E.files.filter(f => f.file.startsWith(n)), n)", "one"); wait_for_js(pg, "E.files.every(f => !f.file.startsWith('one'))", 20000)
            ready(pg); assert order() == ["three", "two"], order(); all_right()
        def replace(n):
            """The last file, «two», leaves the list for good; another file with its name comes to its place."""
            for tab in ("ms2", "full"): pg.evaluate(SHOW, ["three", 3, tab]); ready(pg)      # the panels stay on a file that stays
            pg.evaluate("removeAllFiles(E.files.filter(f => f.file.startsWith('two')), 'two')"); wait_for_js(pg, "E.files.every(f => !f.file.startsWith('two'))", 20000)
            FILES["two"] = n; write("two", n); pg.set_input_files("#pick", [str(D / "two.mzML")])
            wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.some(f => f.file === 'two.mzML#MS2')", 60000); ready(pg)
        def same_name():
            # the engine answers with a gradient that says which of the two files it is of
            pg.evaluate("""() => { const real = window.fetch; window.__b = 20; GRADIENTE.forget(); window.fetch = async (u, o) => String(u?.url || u).includes('api/gradient')
                ? new Response(JSON.stringify({ gradient: { points: [{ t: 0, b: __b }, { t: 5, b: __b }] } })) : real(u, o); }""")
            grad = lambda: pg.evaluate("async () => (await GRADIENTE.get(E.files.find(f => f.file.startsWith('two')))).points[0].b")
            assert grad() == 20
            pg.evaluate("__b = 40"); replace(4)
            assert order() == ["three", "two"], order(); all_right(); assert grad() == 40
        def same_name_area():
            """The window of a file that is not shown: its row is measured on the trace of that file, not on the one of the file that had its name."""
            XP = "E.panels.find(p => p.type === 'xic')"
            solo = lambda n: (pg.evaluate("n => { setTab('full'); soloFile(E.files.find(f => f.file === n + '.mzML#MS1')); E.panels.filter(p => p.tab === 'full').forEach(p => { ctl(p); draw(p); }); dispatchEvent(new Event('wheel')); }", n), ready(pg))
            def apex():
                got = pg.evaluate("async () => { while (await MANTR.sync() !== false); const [h, r] = MANTR.csv().trim().split('\\n').map(l => l.split(',')); return +r[h.indexOf('apex_rt_min')]; }"); return got
            pg.evaluate("(() => { setTab('full'); const p = addPanel('xic', {}); p.mz0 = p.mz1 = 150.1; p.traces = [{ mz: 150.1 }]; })()"); solo("two")
            put = f"n => {{ const p = {XP}, s = p._a.sr[0]; p.ints = [intRec(p, s, 1, 4.9, null, false)]; draw(p); return JSON.parse(JSON.stringify(p.ints[0])); }}"
            rec = pg.evaluate(put); ready(pg); wait_for_js(pg, "!!window.MANTR", 20000); assert apex() == FILES["two"], apex()
            solo("three"); assert apex() == FILES["two"], apex()
            replace(3)
            pg.evaluate(f"rec => {{ const p = {XP}; p.ints = [{{ ...rec, k: E.files.findIndex(f => f.file === 'two.mzML#MS1') }}]; draw(p); }}", rec); ready(pg)
            assert pg.evaluate(f"{XP}.ints[0].key.split('|')[1] == {XP}.ints[0].k"), "the new file is not at the place of the old one"
            assert apex() == 3, apex()
        def two_panels():
            pg.evaluate(SHOW, ["one", 1, "ms2"]); ready(pg)
            # the answer with the window waits until both panels are drawn
            got = pg.evaluate("""async () => { const p = E.panels.find(p => p.type === 'spec' && p.tab === 'ms2'), q = addPanel('spec', { k: p.k, level: 2 }), real = window.fetch, both = [p, q];
                const until = async ok => { for (let i = 0; i < 100 && !ok(); i++) await new Promise(r => setTimeout(r, 20)); };
                let go, asked = 0; const gate = new Promise(r => { go = r; });
                window.fetch = async (u, o) => { if (String(u?.url || u).includes('api/scan?')) { asked++; await gate; } return real(u, o); };
                for (const x of both) { x._a = null; x.r0 = x.r1 = 2; x.si = null; draw(x); }
                await until(() => asked && both.every(x => x._a)); go(); await until(() => both.every(x => x._win)); window.fetch = real;
                const o = both.map(x => !!x._win && x._a.data[0].d.sid); closePanel(q); return [asked, ...o]; }""")
            assert got[0] and got[1] and got[1] == got[2], got
        step("the files as opened", all_right)
        step("two panels on the same MS2 scan: both have its isolation window", two_panels)
        step("the last file moved to the top of the list", move)
        step("a file removed from the list", remove)
        step("another file with the name of a removed one", same_name)
        step("the area of a file not shown, with the name of a removed one", same_name_area)
finally: r.close()
r.report(); print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
