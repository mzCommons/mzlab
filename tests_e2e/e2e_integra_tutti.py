"""«Integrate every peak shown» (the ▾ next to the automatic tool, integra-tutti.js) on a jagged 3200 QTRAP-like MRM file (tools/synthetic_data_jagged.py):
every peak of the transition shown (three touching peaks, two valleys) in one undoable step, split at the valleys, the page area equal to the engine's, the JSON of the page
engine (QUALITA.lrAuto, the .wasm) byte for byte the one of `mzlab-cli peak auto-lr` on the same trace, the settings of the dialog reach the engine, and the shape gates of the dialog keep a peak that misses one as forced, with its failed check."""
# covers: mzlab/web/integra-tutti.js, mzlab/web/integra-valli.js, mzlab/web/integra-originale.js, mzlab/web/integra-confronto.js
import sys, os, json, subprocess; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import load
from lib_saved import saved
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(ROOT / "tests"))
from synthetic_data_jagged import jagged_file
from cargo_util import cli_argv
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_integra_tutti.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
D = HERE / "shots" / "integra_tutti_tmp"; D.mkdir(parents=True, exist_ok=True)
F = D / "J_MRM-jagged.mzML"
TRUTH = jagged_file(F)
M = "E.panels.find(p=>p.type==='mrm')"
WINS = f"(()=>{{const p={M};return p.ints.map(i=>[i.ion,+i.a.toFixed(4),+i.b.toFixed(4)]).sort((u,v)=>u[0]<v[0]?-1:u[0]>v[0]?1:u[1]-v[1])}})()"

r = Run(port=8987, wd="/tmp/wd_integra_tutti")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1280, "height": 800})
        load(pg, [F], 4000, 1)
        open_kind(pg, "mrm"); ready(pg)
        wait_for_js(pg, f"(()=>{{const p={M};return !!(p&&p._a&&p._a.sr&&p._a.sr.length>=1)}})()")
        pg.evaluate(f"{M}.ints=[]")
        def every_peak():
            bar(pg, ".pnl.mrm", "iall", keep=True)
            pg.locator("#ctx >> text=" + pg.evaluate("I18N.t('int.menu.all')")).first.click()
            wait_for_js(pg, f"{M}.ints.length>0", timeout=30000)
            assert pg.evaluate(f"{M}._a.sr[0].name").endswith("triple")
            w, tr = pg.evaluate(WINS), TRUTH["triple"]
            assert len(w) == tr["expected"] == 3, w
            for a in tr["apex"]: assert sum(x[1] <= a <= x[2] for x in w) == 1, (a, w)
            for v in tr["valley"]:
                cut = [x[2] for x, y in zip(w, w[1:]) if abs(x[2] - y[1]) < 1e-6 and x[1] < v < y[2]]
                assert len(cut) == 1 and abs(cut[0] - v) <= 0.0625, (v, cut, w)            # the shared border within 2.5 points of the clean valley
            assert pg.evaluate("!document.querySelector('#qnote').hidden")
        step("one click integrates the three touching peaks of the jagged transition, split at the valleys", every_peak)
        expected = []
        def same_area():
            wait_for_js(pg, f"{M}.ints.length>0&&{M}.ints.every(i=>Number.isFinite(i.area)&&Number.isFinite(i.below))", 30000)      # a record under load can still be waiting for its area (NaN)
            v = pg.evaluate(f"""(async()=>{{const p={M},a=p._a;const out=[];for(const s of a.sr){{const t=await QUALITA.lrAuto(s.x,s.y,a.x0,a.x1,INTTUTTI.engineParams(PK));
              const r=JSON.parse(t);const its=p.ints.filter(i=>i.key===s.key).sort((u,w)=>u.a-w.a);
              its.forEach((it,k)=>{{const q=r.peaks[k];out.push([it.area,(q.area-q.below),it.below,q.below,it.bm,it.snap&&it.snap.a,it.my&&it.my.a,q.b0,it.auto,q,r.params])}})}}return out}})()""")
            assert v, v
            for page, net, pb, eb, bm, snap, my, b0, au, q, params in v:
                expected.append((q, params))
                assert bm == "line" and snap == "man" and my == b0 and au["half_auto"] is True, v      # the engine's baseline as two manual anchors
                # the page keeps its signed measure of a line (above minus the part under it, shown apart): the engine's area minus its `below`
                assert abs(page - net) <= 1e-6 * abs(net) and abs(pb - eb) <= 1e-6 * max(abs(eb), 1), (page, net, pb, eb)
                # the record keeps every choice: the engine's areas (counts x s), its baseline, why each end stopped and what its clamp did
                assert au["baseline"] == "engine" and abs(au["area"] - q["area"]) <= 1e-9 * q["area"] and au["area"] >= 0 and au["below"] >= 0, au
                assert au["split"] == "drop" and {au["clamp0"], au["clamp1"]} <= {"none", "trace"} and au["end0"] and au["end1"], au
            note = pg.evaluate("document.querySelector('#qnote').textContent")
            assert pg.evaluate("I18N.t('pk.split.0')") in note and pg.evaluate("I18N.t('int.lrAll.done',{n:0,w:0,a:'',v:0,sn:0,noise:0,split:'',c:0,e:0,below:0})").split(" · ")[6] in note, note
        step("each record is the engine's peak: same baseline, same area", same_area)
        pg.screenshot(path=str(HERE / "shots" / "integra_tutti.png"))
        def parity():
            # the names of --set are the names of the output "params" (valley a fraction); the old dialog names stay as aliases and give the same bytes
            new = ["half=3", "valley=0.2", "sn=4", "split=valley"]
            old = ["lr_half=3", "lr_valley=20", "lr_sn=4", "lr_split=valley"]
            def argv(sets):
                return cli_argv("peak", "auto-lr", "-", *[a for x in sets for a in ((("--split", x.split("=")[1])) if x.endswith(("split=valley",)) else ("--set", x))])
            for pk, sets in (("{}", []), ("{lrSmooth:7,lrValley:20,lrSn:4,lrSplit:1}", new)):
                pg.evaluate(f"(async()=>{{const s={M}._a.sr[0];window.__csv=s.x.map((t,i)=>t+','+s.y[i]).join('\\n');window.__lr=await QUALITA.lrAuto(s.x,s.y,0,1e9,INTTUTTI.engineParams({{...PK,...{pk}}}))}})()")
                wait_for_js(pg, "typeof window.__lr==='string'")
                site, csv = pg.evaluate("window.__lr"), pg.evaluate("window.__csv")
                out = subprocess.run(argv(sets), input=csv, capture_output=True, text=True, cwd=ROOT, check=True).stdout
                assert out == site + "\n", (out[:300], site[:300])
                if sets:
                    legacy = subprocess.run(argv(old), input=csv, capture_output=True, text=True, cwd=ROOT, check=True)
                    assert legacy.stdout == out and "lr_sn is the old name of sn" in legacy.stderr, (legacy.stdout[:200], legacy.stderr[:200])
                assert json.loads(site)["params"]["split"] == ("valley" if sets else "drop") and len(json.loads(site)["peaks"]) == 3
                pg.evaluate("window.__lr=null")
        step("the page engine and mzlab-cli peak auto-lr give the same bytes", parity)
        # Compare with the first engine reply, never with a recalculation using the new settings.
        originals = f"""() => {M}.ints.map(i => {{
            const o = INTORIGINAL.originalOf(i, E.files[0].sha256);
            return [o, i.peakHistory?.metadata];
        }}).sort(([a],[b]) => a.a - b.a)"""
        first = pg.evaluate(originals)
        def undo_again():
            assert len(first) == len(expected) == 3
            for (o, meta), (q, params) in zip(first, expected):
                assert [o["area"], o["below"], o["auto"]["b0"], o["auto"]["b1"]] == [q["area_signed"], q["below"], q["b0"], q["b1"]]
                assert meta["indices"] == [q["lo"], q["hi"]] and meta["unit"] == "counts x s" and meta["method"] == params
            n = pg.evaluate(f"{M}.ints.length")
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, f"{M}.ints.length===0")
            pg.evaluate("HISTORY.redo()"); wait_for_js(pg, f"{M}.ints.length==={n}")
            assert pg.evaluate(originals) == first
            pg.evaluate(f"INTTUTTI.run({M}).then(()=>1)")                        # run() is async: evaluate waits until it has drawn
            assert pg.evaluate(f"{M}.ints.length") == n                                     # a second run adds nothing over the peaks already there
        step("undo removes all peaks, redo preserves originals and another run adds no overlaps", undo_again)
        def restore_noise():
            pg.evaluate("Promise.all([loadScript('m:integra-confronto.js'), loadScript('noise-info.js')])")
            wait_for_js(pg, f"{M}._a.lbls.some(b => b.copy != null && b.int?.peakHistory)")
            peak = pg.evaluate(f"""() => {{
                const p = {M}, it = p._a.lbls.find(b => b.copy != null && b.int?.peakHistory).int;
                pushIh(p);
                p.noise = {{...p.noise, [it.ion]: [0.1, 0.2]}};
                NOISEINFO.pick(p, it, [0.3, 0.4]);
                draw(p);
                return it.id;
            }}""")
            target = f"{M}.ints.find(i => i.id === {peak})"
            zone = f"NOISEINFO.zoneOf({M}, {target})"
            visible = f"AZIONI.shown(AZIONI.get('int.restore'), {{view:'mrm', p:{M}, x:{target}.rt}})"
            try:
                assert pg.evaluate(zone) == [0.3, 0.4]
                assert pg.evaluate(visible), "Restore auto hidden after a per-file noise pick"
                x, y = pg.evaluate(f"""() => {{
                    const p = {M}, b = p._a.lbls.find(l => l.copy != null && l.int === {target});
                    const r = p.cv.getBoundingClientRect();
                    return [r.left + b.x + b.w / 2, r.top + b.y + b.h / 2];
                }}""")
                pg.mouse.click(x, y, button="right")
                pg.wait_for_selector("#ctx:visible")
                entry = pg.locator('#ctx [data-azione="int.restore"]')
                if not entry.count() and pg.locator('#ctx [data-azione="menu.more"]').count():
                    pg.locator('#ctx [data-azione="menu.more"]').press("Enter")
                entry.press("Enter", timeout=5000)
                wait_for_js(pg, f"{target}.peakHistory.revisions.at(-1).action === 'restore' && Number.isFinite({target}.area)")
                assert not pg.evaluate(visible) and pg.evaluate(zone) == [0.1, 0.2]
                assert pg.evaluate(originals) == first
                pg.evaluate("HISTORY.undo()")
                assert pg.evaluate(zone) == [0.3, 0.4]
                pg.evaluate("HISTORY.redo()")
                assert pg.evaluate(zone) == [0.1, 0.2] and pg.evaluate(f"!{target}.nz")
                pg.evaluate("HISTORY.undo()")
            finally:
                pg.evaluate("HISTORY.undo()")
        step("Restore auto clears a per-file noise pick and keeps shared noise through undo and redo", restore_noise)
        def restore_keyboard():
            wait_for_js(pg, f"{M}._a.lbls.some(b => b.copy != null && b.int?.peakHistory && {M}.ints.includes(b.int))")
            before = pg.evaluate("HISTORY.stack.v.length")
            try:
                peak, other = pg.evaluate(f"""() => {{
                    const p = {M}, labels = p._a.lbls;
                    const it = labels.find(b => b.copy != null && b.int?.peakHistory && p.ints.includes(b.int)).int;
                    const neighbor = p.ints.find(i => i !== it && i.peakHistory);
                    pushIh(p);
                    it.nz = {{z:[0.3,0.4], scope:'file'}};
                    p.cur = (it.a + it.b) / 2;
                    const px = p._a.X(p.cur), py = p.cv.getBoundingClientRect().height / 2;
                    // Place the neighbor's label exactly at the keyboard menu anchor, independent of font and viewport.
                    labels.unshift({{int:neighbor, copy:'1', x:px-5, y:py-5, w:10, h:10}});
                    try {{
                        const shown = e => AZIONI.shown(AZIONI.get('int.restore'), {{view:p.type,p,x:p.cur,px,py,e}});
                        if (!shown({{kbd:true}}) || shown({{type:'contextmenu'}}))
                            throw Error('Shift+F10 must use the cursor and a right click must use the label');
                        neighbor.nz = {{z:[0.5,0.6], scope:'file'}};
                        p.cv.dispatchEvent(new KeyboardEvent('keydown', {{key:'R', shiftKey:true, bubbles:true, cancelable:true}}));
                    }} finally {{ labels.shift(); }}
                    return [it.id, neighbor.id];
                }}""")
                target = f"{M}.ints.find(i => i.id === {peak})"
                neighbor = f"{M}.ints.find(i => i.id === {other})"
                wait_for_js(pg, f"!{target}.nz && {target}.peakHistory.revisions.at(-1).action === 'restore'")
                assert pg.evaluate(f"{neighbor}.nz.z") == [0.5, 0.6]
                assert pg.evaluate(f"{neighbor}.peakHistory.revisions.at(-1).action") == "auto"
                pg.evaluate("HISTORY.undo()")
                assert pg.evaluate(f"{target}.nz.z") == [0.3, 0.4]
                pg.evaluate("HISTORY.redo()")
                assert pg.evaluate(f"!{target}.nz") and pg.evaluate(f"{neighbor}.nz.z") == [0.5, 0.6]
            finally:
                for _ in range(pg.evaluate("HISTORY.stack.v.length") - before):
                    pg.evaluate("HISTORY.undo()")
        step("Shift+R and the keyboard menu restore the cursor peak under a neighboring label", restore_keyboard)
        def split_history():
            target = f"{M}.ints[0]"
            history = f"{target}.peakHistory.revisions"
            wait_for_js(pg, f"Number.isFinite({target}.area)")
            pg.evaluate("loadScript('m:integra-valli.js')")
            pg.evaluate(f"INTVALLI.startManual({M}, {target})")
            wait_for_js(pg, f"!!{M}.el.querySelector('.ivl-bar')")
            pg.evaluate(f"""() => {{
                const p = {M}, it = p.ints[0], x = p.cv.getBoundingClientRect().left;
                p.cv.dispatchEvent(new MouseEvent('mousedown', {{bubbles:true,clientX:x+p._a.X((it.a+it.b)/2)}}));
            }}""")
            wait_for_js(pg, f"!!{M}.el.querySelector('.ivl-mk')")
            initial = pg.evaluate(history)
            assert len(initial) == 2 and initial[-1]["details"] == {"gesture": "split", "mode": "manual"}
            assert initial[-1]["result"]["splits"] == pg.evaluate(f"{target}.splits")
            def drag(end):
                pg.evaluate(f"""() => {{
                    const p = {M}, it = p.ints[0], m = p.el.querySelector('.ivl-mk');
                    const send = (type, t) => m.dispatchEvent(new PointerEvent(type,
                        {{pointerId:77,button:0,clientX:p.cv.getBoundingClientRect().left+p._a.X(it.a+(it.b-it.a)*t)}}));
                    send('pointerdown',0.5); send('pointermove',0.4); send('pointermove',0.3); send('{end}',0.3);
                }}""")
            drag("pointercancel")
            assert pg.evaluate(history) == initial
            drag("pointerup")
            moved = pg.evaluate(history)
            assert len(moved) == 3 and moved[-1]["result"]["splits"] != initial[-1]["result"]["splits"]
            assert pg.evaluate(f"!!{target}.auto && INTORIGINAL.protectedPeak({target},E.files[0].sha256)")
            pg.evaluate(f"INTVALLI.cancel({M})")
            pg.evaluate("HISTORY.undo()")
            assert pg.evaluate(history) == initial
            pg.evaluate("HISTORY.redo()")
            assert pg.evaluate(history) == moved
            wait_for_js(pg, f"Number.isFinite({target}.area)")
            pg.evaluate("""async () => {
                const p = E.panels.find(p => p.type === 'mrm');
                const key = NOMI.KEY("int.split.depth"), old = localStorage.getItem(key);
                const original = MANINT.valleys, it = p.ints[0], answers = [];
                const prior = JSON.stringify([it.splits, it.peakHistory]);
                MANINT.valleys = () => new Promise(resolve => answers.push(resolve));
                try {
                    // draw() paints the proposal asynchronously after each change.
                    const painted = async ready => {
                        for (let frame = 0; frame < 120; ++frame) {
                            if (ready()) return;
                            await new Promise(requestAnimationFrame);
                        }
                        throw Error("Split controls did not update");
                    };
                    await INTVALLI.start(p, it);
                    await painted(() => p.el.querySelector(".ivl-bar [data-depth]"));
                    const input = p.el.querySelector(".ivl-bar [data-depth]");
                    const ok = p.el.querySelector(".ivl-bar [data-ok]");
                    const change = depth => {
                        input.value = String(depth);
                        input.dispatchEvent(new Event("change"));
                    };
                    const blocked = () => {
                        INTVALLI.confirm(p);
                        if (!p._split || !ok.disabled || JSON.stringify([it.splits, it.peakHistory]) !== prior)
                            throw Error("Unconfirmed valley result committed");
                    };
                    change(30); await painted(() => ok.disabled); blocked();
                    change(40);
                    answers[1](null); await painted(() => p._split.failed && p.el.querySelector(".ivl-none").textContent !== "…"); blocked();
                    answers[0]([]); await Promise.resolve(); blocked();
                    if (p.el.querySelector(".ivl-none").textContent !== I18N.t("canali.batch.error"))
                        throw Error("Failure presented as no valley");
                    change(50);
                    answers[2]([]); await painted(() => !ok.disabled);
                    if (ok.disabled || p.el.querySelector(".ivl-none").textContent !== I18N.t("int.split.none"))
                        throw Error("Valid empty proposal unavailable");
                } finally {
                    MANINT.valleys = original;
                    if (old == null) localStorage.removeItem(key); else localStorage.setItem(key, old);
                    INTVALLI.cancel(p);
                }
            }""")
            assert pg.evaluate(history) == moved
            for action in ["cancel", "confirm"]:
                pg.evaluate(f"INTVALLI.start({M}, {target})")
                wait_for_js(pg, f"!!{M}.el.querySelector('.ivl-mk')")
                pg.evaluate(f"{M}.el.querySelector('.ivl-mk').dispatchEvent(new KeyboardEvent('keydown',{{key:'Delete'}}))")
                pg.evaluate(f"INTVALLI.{action}({M})")
                if action == "cancel":
                    assert pg.evaluate(history) == moved
            revisions = pg.evaluate(history)
            assert len(revisions) == 4 and revisions[-1]["details"]["mode"] == "valleys"
            assert "splits" not in revisions[-1]["result"] and pg.evaluate(f"!{target}.splits")
            assert pg.evaluate(f"INTORIGINAL.protectedPeak({target},E.files[0].sha256)")
            assert pg.evaluate(originals) == first
        step("split gestures journal once, cancellation and undo preserve the signed original", split_history)
        def dialog():
            bar(pg, ".pnl.mrm", "iall", keep=True)        # a narrow header moves it into «⋯»
            pg.locator("#ctx >> text=" + pg.evaluate("I18N.t('int.menu.params')")).first.click()
            pg.wait_for_selector("#bigdlg [data-pk=lrSmooth]")
            box = pg.evaluate("(()=>{const r=document.querySelector('#bigdlg').getBoundingClientRect();return [r.bottom,innerHeight]})()")
            assert box[0] <= box[1], box
            pg.fill("#bigdlg [data-pk=lrSmooth]", "8"); pg.fill("#bigdlg [data-pk=lrValley]", "25"); pg.select_option("#bigdlg [data-pk=lrSplit]", "1"); pg.click("#pk-ok")
            assert pg.evaluate("[PK.lrSmooth,PK.lrValley,PK.lrSplit]") == [9, 25, 1]                    # an even window goes to the next odd one
            assert pg.evaluate(originals) == first
            revisions = pg.evaluate(f"{M}.ints[0].peakHistory.revisions")
            saved(pg)
            pg.reload()
            wait_for_js(pg, f"typeof E !== 'undefined' && {M}?._a?.sr?.length && {M}.ints.length === 3", timeout=60000)
            ready(pg)
            assert pg.evaluate(f"{M}.ints[0].peakHistory.revisions") == revisions
            pg.evaluate("loadScript('m:integra-tutti.js')")  # Load the reader without running another integration.
            assert pg.evaluate(originals) == first
            pg.evaluate(f"(()=>{{{M}.ints=[];const f=QUALITA.lrAuto;window.__p=null;QUALITA.lrAuto=(...a)=>{{window.__p=a[4];QUALITA.lrAuto=f;return f(...a)}}}})()")
            pg.evaluate(f"INTTUTTI.run({M})"); wait_for_js(pg, "window.__p!==null")
            assert pg.evaluate("window.__p") == {"lrHalf": 4, "lrValley": 25, "lrSn": 5, "lrSplit": 1}, pg.evaluate("window.__p")
            wait_for_js(pg, f"{M}.ints.length>0"); assert pg.evaluate(f"{M}.ints.every(i=>i.auto.half===4&&!i.auto.half_auto&&i.auto.split==='valley')")
            pg.evaluate("Object.assign(PK, PK_DEF)")
        step("the settings of the dialog reach the engine and are kept on each record", dialog)
        def gates():
            # the three shape gates of the dialog: off (0) by default and then not sent; on, a peak that misses one stays, forced, with its failed check
            assert pg.evaluate("[PK_DEF.lrMinHalf,PK_DEF.lrMaxFwhm,PK_DEF.lrMaxAsym]") == [0, 0, 0] and "gates" not in pg.evaluate("INTTUTTI.engineParams(PK)")
            bar(pg, ".pnl.mrm", "iall", keep=True)
            pg.locator("#ctx >> text=" + pg.evaluate("I18N.t('int.menu.params')")).first.click()
            pg.wait_for_selector("#pk-gates-btn")
            assert pg.evaluate("document.querySelector('#pk-gates').hidden") and pg.get_attribute("#pk-gates-btn", "aria-expanded") == "false"   # off: behind its button
            pg.click("#pk-gates-btn"); pg.wait_for_selector("#bigdlg [data-pk=lrMaxFwhm]")
            assert pg.get_attribute("#pk-gates-btn", "aria-expanded") == "true"
            assert pg.evaluate("[...document.querySelectorAll('#bigdlg [data-pk^=lrM]')].map(i=>i.value)") == ["0", "0", "0"]
            pg.fill("#bigdlg [data-pk=lrMaxFwhm]", "0.01"); pg.click("#pk-ok")
            assert pg.evaluate("INTTUTTI.engineParams(PK).gates") == {"min_half": 0, "max_fwhm": 0.01, "max_asym": 0}
            pg.evaluate(f"{M}.ints=[]"); pg.evaluate(f"INTTUTTI.run({M})"); wait_for_js(pg, f"{M}.ints.length>0")
            its = pg.evaluate(f"{M}.ints.map(i=>i.gate)")
            assert len(its) == 3 and all(g and g["state"] == "forced" and "fwhm_s" in [c["name"] for c in g["checks"] if not c["pass"]] for g in its), its
            note, tag = pg.evaluate("document.querySelector('#qnote').textContent"), pg.evaluate("I18N.t('int.gate.tag')")
            assert pg.evaluate("I18N.t('int.gate.list',{n:3,list:''})").split(":")[0] in note and "0.01" in note, note
            lb = pg.evaluate(f"(async()=>{{const p={M},o=[];for(const i of p.ints){{p.isel=i.id;await draw(p);o.push(...p._a.lbls.filter(l=>l.int&&l.int.id===i.id).map(l=>l.text))}}p.isel=null;await draw(p);return o}})()")
            assert lb and all(l.endswith(" · " + tag) for l in lb), lb
            # the page bytes with a gate on are the bytes of mzlab-cli peak auto-lr --set max_fwhm=0.01
            pg.evaluate(f"(async()=>{{const s={M}._a.sr[0];window.__csv=s.x.map((t,i)=>t+','+s.y[i]).join('\\n');window.__lr=await QUALITA.lrAuto(s.x,s.y,0,1e9,INTTUTTI.engineParams(PK))}})()")
            wait_for_js(pg, "typeof window.__lr==='string'")
            out = subprocess.run(cli_argv("peak", "auto-lr", "-", "--set", "max_fwhm=0.01"), input=pg.evaluate("window.__csv"), capture_output=True, text=True, cwd=ROOT, check=True).stdout
            assert out == pg.evaluate("window.__lr") + "\n" and '"state":"forced"' in out, out[:300]
            # a value the engine refuses (asymmetry under 1) is said in words, nothing is added
            pg.evaluate(f"(()=>{{{M}.ints=[];PK.lrMaxAsym=0.5}})()"); pg.evaluate(f"INTTUTTI.run({M}).then(()=>1)")
            assert pg.evaluate(f"{M}.ints.length") == 0 and "max_asym" in pg.evaluate("document.querySelector('#qnote').textContent")
            pg.evaluate("Object.assign(PK, PK_DEF);pkSave()")
        step("the shape gates of the dialog: off by default, on a missed gate keeps the peak as forced with its check, the CLI's bytes", gates)
        def selection():
            pg.evaluate(f"{M}.ints=[]"); pg.evaluate(f"INTTUTTI.run({M}).then(()=>1)")                       # the peaks of the whole stretch first, to choose a selection around the first
            lo, hi = pg.evaluate(f"(()=>{{const p={M},xs=p.ints.map(i=>[i.a,i.b].sort((u,v)=>u-v)).sort((u,v)=>u[0]-v[0]);return [xs[0][0]-0.01,xs[0][1]+0.01]}})()")
            pg.evaluate(f"{M}.ints=[]"); pg.evaluate(f"INTTUTTI.run({M},[{lo},{hi}]).then(()=>1)")
            got = pg.evaluate(f"{M}.ints.map(i=>[Math.min(i.a,i.b),Math.max(i.a,i.b),i.peakHistory?.metadata?.search])")
            assert 1 <= len(got) <= 3 and all(a >= lo - 1e-6 and b <= hi + 1e-6 and sr == [lo, hi] for a, b, sr in got)   # a selection around a whole peak keeps that peak whole; the stretch is recorded
            pg.evaluate(f"{M}.ints=[]"); pg.evaluate(f"INTTUTTI.run({M},[{hi},{lo}]).then(()=>1)")
            assert pg.evaluate(f"{M}.ints.length") == 0                                      # a backwards range is nothing
        step("a selected range integrates only the peaks inside it and records that stretch", selection)
        def scopes():
            # a zoom on the first peak: «view» sees what the stretch holds, «run» and «method» see the whole run, the hidden trace too
            pg.evaluate(f"{M}.ints=[]"); pg.evaluate(f"INTTUTTI.run({M}).then(()=>1)")
            whole = pg.evaluate(f"{M}.ints.length"); first = pg.evaluate(f"{M}.ints.map(i=>[Math.min(i.a,i.b),Math.max(i.a,i.b)]).sort((u,v)=>u[0]-v[0])[0]")
            pg.evaluate(f"{M}.ints=[]; {M}.zoom=[{first[0]}-0.05,{first[1]}+0.05]"); pg.evaluate(f"draw({M}).then(()=>1)")
            pg.evaluate(f"INTTUTTI.run({M}).then(()=>1)"); view = pg.evaluate(f"{M}.ints.length")
            note = pg.evaluate("document.querySelector('#qnote').textContent")
            assert 0 < view < whole, (view, whole)
            pg.evaluate(f"{M}.ints=[]"); pg.evaluate(f"INTTUTTI.run({M},undefined,'run').then(()=>1)")
            assert pg.evaluate(f"{M}.ints.length") == whole                                    # the zoom does not narrow the run
            pg.evaluate(f"{M}.ints=[]"); pg.evaluate(f"INTTUTTI.run({M},undefined,'method').then(()=>1)")
            assert pg.evaluate(f"{M}.ints.length") >= whole
            pg.evaluate(f"{M}.zoom=null; {M}.ints=[]"); pg.evaluate(f"draw({M}).then(()=>1)")
        step("«whole run» and «method» scopes reach past the zoomed stretch", scopes)
        def one_step():
            pg.evaluate(f"{M}.ints=[]")
            pg.evaluate(f"""HISTORY.group(async()=>{{const p={M};pushIh(p);p.ints.push({{id:9001,key:'x',a:1,b:2}});await new Promise(r=>setTimeout(r,50));pushIh(p);p.ints.push({{id:9002,key:'x',a:3,b:4}})}}).then(()=>1)""")
            assert pg.evaluate(f"{M}.ints.length") == 2
            pg.evaluate("HISTORY.undo()"); assert pg.evaluate(f"{M}.ints.length") == 0       # the two writes of one async gesture are one undo step
            pg.evaluate("HISTORY.redo()"); assert pg.evaluate(f"{M}.ints.length") == 2
            pg.evaluate(f"{M}.ints=[]")
        step("an async gesture that writes twice is one undo and one redo step", one_step)
        def own_level():
            # the engine's line belongs to its peak: an end moved out goes down with the tail, a window drawn later takes nothing from it
            S, L = f"{M}._a.sr[0]", f"{M}.ints.slice().sort((u,v)=>u.a-v.a).at(-1)"
            draw = f"""([a,b])=>{{const p={M};p.ints=[];addInt(p,{S},a,b,true,true);return draw(p).then(()=>1)}}"""
            settled = f"{M}.ints.length&&{M}.ints.every(i=>i.bm&&Number.isFinite(i.area))"
            pg.evaluate(f"INTTUTTI.run({M}).then(()=>1)"); wait_for_js(pg, settled, 30000)
            w = pg.evaluate(f"(i=>[i.a,i.b,i.my.a,i.my.b])({L})")
            # raise the engine's level of that end above the trace that follows: a tail not back to the ground
            pg.evaluate(f"(i=>{{i.my={{a:900,b:900}};i.bl=[i.a,900,i.b,900];i.found=JSON.stringify([i.a,i.b,'line',i.bl,null])}})({L})"); pg.evaluate(f"draw({M}).then(()=>1)")
            pg.evaluate(f"{M}._ep.find(b=>b._it==={L}&&b.dataset.e==='1').focus()"); pg.keyboard.press("Shift+ArrowRight")
            wait_for_js(pg, f"{L}.b>{w[1]!r}", 10000); wait_for_js(pg, "!!document.querySelector('.icmp-ok')&&!document.querySelector('.icmp-ok').disabled", 10000)
            v = pg.evaluate(f"(i=>[i.snap,i.my,i.bl,i.area])({L})")
            assert v[0] == {"a": "man", "b": "curve"} and v[1]["a"] == 900 and v[2][3] < 900, v
            kept = json.loads(pg.evaluate(f"(i=>{{const s={S};return QUALITA.peakArea(s.x,s.y,i.a,i.b,2,[i.a,900,i.b,900])}})({L})"))["area"]
            assert v[3] > kept, (v, kept)                            # held at the level the wider window would lose area
            pg.keyboard.press("Enter"); wait_for_js(pg, "!document.querySelector('.icmp')", 10000)
            # the same window drawn by hand on an empty panel and after an automatic run: the same record
            pg.evaluate(draw, w[:2]); wait_for_js(pg, settled, 30000); alone = pg.evaluate(f"(i=>[i.snap,i.bm,i.area])({L})")
            assert alone[0] == {"a": "curve", "b": "curve"} and alone[1] == "edges", alone
            pg.evaluate(f"{M}.ints=[]"); pg.evaluate(f"INTTUTTI.run({M}).then(()=>1)"); wait_for_js(pg, settled, 30000)
            pg.evaluate(f"([a,b])=>{{const p={M};p.ints=p.ints.filter(i=>i.b<=a);addInt(p,{S},a,b,true,true);return draw(p).then(()=>1)}}", w[:2]); wait_for_js(pg, settled, 30000)
            assert pg.evaluate(f"{M}.ints.length") > 1 and pg.evaluate(f"(i=>[i.snap,i.bm,i.area])({L})") == alone, alone
            pg.evaluate(f"{M}.ints=[]")
        step("the engine's level stays with its peak: a moved end follows the tail, a window drawn later starts on the trace", own_level)
        errs = [e for e in r.errs if "allow-same-origin" not in e[1] and not (e[0] == "reqfail" and "/vendor/ketcher/" in e[1] and e[2] == "net::ERR_ABORTED")]          # the sandboxed iframe of the drawing editor, not this tool; and its loads cancelled when the page replaces that iframe (the browser cancels them, nothing failed)
        steps.append(("no page errors", "ok" if not errs else "FAIL " + str(errs)[:240]))
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
