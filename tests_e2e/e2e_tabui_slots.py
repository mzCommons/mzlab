"""Tabui, the «Slots» tab of an open row (TP_Mine/js/48_tp_slots.js, `TPSLOTS`): fed with a synthetic `feature-slots/1` (no wasm needed), it lays the nine slots out in a fixed order
(three columns, one under 600 px), says filled / empty / not applicable in words, names the step and the command that fill an empty slot, lists the source files with their SHA-256 for a filled one,
and reuses the charts of TPRIGA; the «Card» button downloads the feature-card/1 page of the session. Checked at 390 px without horizontal scroll, in the dark theme, with reduced motion and with axe. Run from the repo root: python3 tests_e2e/e2e_tabui_slots.py"""
import json, os, subprocess, sys, tempfile, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401,E402
from lib import open_mzfinder, one_load  # noqa: E402
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:700]))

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
SHA = "0" * 64
def slot(name, state, ev=None, reason=None, src=None, fill=None): return {"slot": name, "state": state, "reason": reason, "evidence": ev, "source": src, "fill": fill}
SRC = lambda step, n=2: {"output": "table.mzfeat", "step": step, "files": [{"name": f"S{i:02d}.mzML", "sha256": SHA} for i in range(1, n + 1)]}
DOC = {"schema": "feature-slots/1", "id": 7, "mz": 268.1, "rt": 5.42, "output": "table.mzfeat", "slots": [
    slot("structure", "empty", fill={"step": "tp.generate", "command": None}),
    slot("xic", "filled", {"files": 2, "detected": 1, "filled": 1, "targeted": 0, "absent": 0, "na": 0, "rt_lo": 5.3, "rt_hi": 5.6}, src=SRC("features.align")),
    slot("kinetics", "na", reason="no_time_axis", fill={"step": None, "command": "mzlab-cli sample table"}),
    slot("ms2", "empty", fill={"step": "features.ms2_link", "command": "mzlab-cli spectrum list"}),
    slot("isotopes", "filled", {"iso_m1": 0.139, "adduct": "[M+H]+", "family_size": None}, src=SRC("features.group", 0)),
    slot("uv", "empty", fill={"step": None, "command": "mzlab-cli dad spectrum"}),
    slot("sim", "na", reason="not_a_transition_table", fill={"step": "chrom.transitions", "command": None}),
    slot("link", "filled", {"parent": {"id": 1, "mz": 252.1, "rt_min": 6.1}, "delta": "+O", "n_supports": 1,
                            "ms2": {"sign": "supports", "reason": "cosine", "ref": None, "cos_mod": 0.81, "entropy": 0.6, "equal": 3, "shifted": 2, "losses": 1},
                            "rt": {"sign": "against", "reason": "other_side", "shift_min": 0.9, "observed": "less_polar", "expected": "more_polar", "rules": ["hydroxylation"]},
                            "kinetics": {"sign": "no_data", "reason": "no_time_course"}}, src={"output": "table.mzfeat", "step": "tp.pillars", "files": []}),
    slot("semi", "filled", {"estimate": 12.5, "low": 6.25, "high": 25, "factor": 2, "model": "rt-line", "domain": "inside", "unit": "ng/mL", "level": 0.9, "calibrated": False},
         src={"output": "table.mzfeat", "step": "quant.semi_estimate", "files": []})]}
DOC_NOSTD = {**DOC, "slots": [dict(x, state="empty", reason="no_standards", evidence=None, source=None, fill={"step": "quant.semi_estimate", "command": "mzlab-cli quant semi"}) if x["slot"] == "semi" else x for x in DOC["slots"]]}
MODEL = {"missing": {}, "apexRt": 5.42, "lo": 5.3, "hi": 5.6, "xic": [{"file": "S01", "group": "treated", "time": 0, "rt": [5.0 + i * 0.05 for i in range(20)], "y": [100 * (1 - ((i - 9) / 9) ** 2) if 2 < i < 17 else 0 for i in range(20)]}],
         "spectrum": {"kind": "ms1", "mz": [268.1, 269.1], "y": [100, 14]}}
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        def fresh(scheme="light", width=1100):
            c = b.new_context(viewport={"width": width, "height": 900}, reduced_motion="reduce", color_scheme=scheme); pg = c.new_page()
            pg.on("pageerror", lambda e: errs.append(str(e)))
            pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")
            one_load(pg); pg.goto(f"http://127.0.0.1:{PORT}/"); open_mzfinder(pg)
            pg.wait_for_function("window.TPSLOTS && window.TPRIGA && window.TPRIGA.parts && window.TPKIN", timeout=60000)
            pg.evaluate("() => { const d = document.createElement('div'); d.className = 'tp'; d.id = 'sl-host'; d.style.cssText = 'position:fixed;left:0;top:0;width:100%;background:var(--panel)'; const p = document.createElement('div'); p.id = 'sl-panel'; d.appendChild(p); document.body.appendChild(d); }")
            return pg
        def show(pg, doc=DOC): pg.evaluate("([d, m]) => TPSLOTS.fill(document.getElementById('sl-panel'), d, m)", [doc, MODEL])
        def cards(pg): return pg.evaluate("() => [...document.querySelectorAll('#sl-panel .tpsl-card')].map(c => c.dataset.slot + ':' + c.dataset.state)")
        pg = fresh(); show(pg)
        def order():
            got = cards(pg); assert got == ["structure:empty", "xic:filled", "kinetics:na", "ms2:empty", "isotopes:filled", "uv:empty", "sim:na", "link:filled", "semi:filled"], got
        step("the nine slots in the fixed order, each with its state", order)
        def pillars():
            t = pg.inner_text("#sl-panel [data-slot=link]")
            assert "Link to parent #1" in t and "+O" in t and "1 of 3 pillars support" in t, t
            got = pg.evaluate("() => [...document.querySelectorAll('#sl-panel [data-slot=link] [data-pillar]')].map(s => s.textContent)")
            assert len(got) == 3 and got[0].startswith("MS2 ✓ supports: cosine 0.81") and got[1].startswith("RT shift ✗ against: 0.90 min") and "less polar" in got[1] and got[2] == "Kinetics – no data (no time course)", got
            assert pg.evaluate("() => getComputedStyle(document.querySelector('#sl-panel [data-slot=link]')).gridColumnStart") == "1"
        step("the link slot shows the three pillars as marks with words and numbers, never colour alone", pillars)
        def semi():
            t = pg.inner_text("#sl-panel [data-slot=semi]")
            assert "About 12.500 ng/mL" in t and "90 % interval 6.250–25.000" in t and "×2.00" in t and "rt-line model, inside" in t and "not calibrated" in t and "quant.semi_estimate" in t, t
            pe = fresh(); show(pe, DOC_NOSTD)
            t = pe.inner_text("#sl-panel [data-slot=semi]").lower()
            assert pe.get_attribute("#sl-panel [data-slot=semi]", "data-state") == "empty" and "no standards were given" in t and "mzlab-cli quant semi" in t and "quant.semi_estimate" in t, t
        step("SEMIQUANT-TP-CARD: the semi slot gives the estimate with its interval and says it is not calibrated; without standards it is empty with the reason and what fills it", semi)
        def widths():
            # desktop (1280, 1440) and tablet (landscape 1180, portrait 820): the slot fits, its words are whole and the page does not scroll sideways
            for w in (1280, 1440, 1180, 820):
                pw = fresh(width=w); show(pw)
                assert pw.evaluate("() => document.documentElement.scrollWidth <= document.documentElement.clientWidth"), w
                box = pw.evaluate("() => { const c = document.querySelector('#sl-panel [data-slot=semi]').getBoundingClientRect(), h = document.getElementById('sl-panel').getBoundingClientRect(); return [c.left >= h.left - 1, c.right <= h.right + 1, c.height > 20]; }")
                assert box == [True, True, True], (w, box)
        step("SEMIQUANT-TP-CARD: the semi slot fits at 1280, 1440, tablet landscape and portrait", widths)
        def words():
            t = pg.inner_text("#sl-panel"); assert "✓ filled" in t and "○ empty" in t and "– not applicable" in t, t
            t = t.lower(); assert "the files have no time axis" in t and "this is not a transition table" in t, t
        step("the state is a word and a mark; a n/a slot says why", words)
        def fillwith():
            t = pg.inner_text("#sl-panel [data-slot=ms2]"); assert "features.ms2_link" in t and "mzlab-cli spectrum list" in t, t
            t = pg.inner_text("#sl-panel [data-slot=uv]"); assert "mzlab-cli dad spectrum" in t and "step" not in t, t
        step("an empty slot names the step and the command that fill it", fillwith)
        def source():
            t = pg.inner_text("#sl-panel [data-slot=xic]"); assert "features.align" in t and "table.mzfeat" in t, t
            assert pg.evaluate("() => document.querySelectorAll('#sl-panel [data-slot=xic] details li code').length") == 2
            assert pg.evaluate("() => document.querySelectorAll('#sl-panel [data-slot=isotopes] details').length") == 0
        step("a filled slot shows its source: output, step, the input files with SHA-256", source)
        step("the XIC slot reuses the chart of TPRIGA", lambda: pg.evaluate("() => document.querySelectorAll('#sl-panel [data-slot=xic] .tpr-ch svg').length") == 1 or (_ for _ in ()).throw(AssertionError("no chart")))
        def kinetics():
            norm = lambda m, sd, n, st="detected": {"n": n, "mean": m, "sd": sd, "mean_norm": m, "sd_norm": sd, "state": st}
            rep = lambda f, st, a: {"file": f, "state": st, "area": a, "height": a, "area_norm": a, "height_norm": a}
            pt = lambda t, m, sd, reps, st="detected": {"t": t, "area": norm(m, sd, len(reps), st), "height": norm(m, sd, len(reps), st), "replicates": reps}
            kin = {"schema": "kin-series/1", "conditions": [
                {"condition": "treated", "kind": "sample", "points": [pt(0, 0.0, None, [rep("a", "absent", 0.0)], "absent"), pt(10, 0.6, 0.1, [rep("b", "detected", 0.5), rep("c", "detected", 0.7)]), pt(20, 1.0, None, [rep("d", "filled", 1.0), rep("e", "na", None)])]},
                {"condition": "dark", "kind": "dark", "points": [pt(0, 0.0, None, [rep("f", "absent", 0.0)], "absent"), pt(20, 0.1, None, [rep("g", "detected", 0.1)])]}]}
            doc = {**DOC, "slots": [dict(s, state="filled", reason=None, evidence={"points": 4, "times_min": [0, 10, 20]}, source=SRC("features.align"), fill=None) if s["slot"] == "kinetics" else s for s in DOC["slots"]], "kin": kin}
            pk = fresh(); show(pk, doc)
            assert pk.evaluate("() => document.querySelectorAll('#sl-panel [data-slot=kinetics] svg.tpk').length") == 2
            assert pk.evaluate("() => document.querySelectorAll('#sl-panel [data-slot=kinetics] svg.tpk circle[fill=\"var(--panel)\"], #sl-panel [data-slot=kinetics] svg.tpk rect[fill=\"var(--panel)\"]').length") >= 2, "hollow points for absent"
            t = pk.inner_text("#sl-panel [data-slot=kinetics]"); assert "Area" in t and "Height" in t and "treated" in t and "dark" in t, t
            w = pk.evaluate("() => [document.documentElement.scrollWidth, document.documentElement.clientWidth]"); assert w[0] <= w[1], w
        step("the kinetics slot draws area and height per condition, absent as a hollow point", kinetics)
        def grid():
            cols = lambda w: pg.evaluate("() => getComputedStyle(document.querySelector('#sl-panel .tpsl')).gridTemplateColumns.split(' ').length")
            assert cols(1100) == 3
            pn = fresh(width=390); show(pn)
            assert pn.evaluate("() => getComputedStyle(document.querySelector('#sl-panel .tpsl')).gridTemplateColumns.split(' ').length") == 1
            w = pn.evaluate("() => [document.documentElement.scrollWidth, document.documentElement.clientWidth]"); assert w[0] <= w[1], w
        step("three columns, one under 600 px, no horizontal scroll at 390 px", grid)
        def card():
            pc = fresh()
            pc.evaluate("([d, m]) => TPSLOTS.fill(document.getElementById('sl-panel'), d, m, null, async () => '<!DOCTYPE html><title>card</title>')", [DOC, MODEL])
            assert len(cards(pc)) == 9
            with pc.expect_download() as got: pc.evaluate("() => document.querySelector('#sl-panel [data-slots=card]').click()")
            d = got.value; assert d.suggested_filename == "feature_7.html", d.suggested_filename
            assert Path(d.path()).read_text(encoding="utf-8") == "<!DOCTYPE html><title>card</title>"
            assert pg.evaluate("() => document.querySelectorAll('#sl-panel [data-slots=card]').length") == 0, "no card button without a session that writes one"
        step("FEATURE-CARD-EXPORT: the Card button downloads the page the engine wrote as feature_<id>.html", card)
        def decisions():
            # what the Card button gives the engine (feature-decisions/1): the text of before without an accepted structure, `accepted` beside the level with one
            pc = fresh(); series = {"files": ["s1.mzML", "s2.mzML"], "formula": "C6H6"}
            pc.evaluate("([d, m]) => TPSLOTS.fill(document.getElementById('sl-panel'), d, m, null, async (uv, dec) => dec || 'none')", [DOC, {**MODEL, "decide": {"series": series, "key": "268.10@5.40"}}])
            def sent():
                with pc.expect_download() as got: pc.evaluate("() => document.querySelector('#sl-panel [data-slots=card]').click()")
                return Path(got.value.path()).read_text(encoding="utf-8")
            assert sent() == "none"
            pc.evaluate("s => TPDEC.set(s, '268.10@5.40', '3a', 'isomer open')", series)
            before = sent(); assert before == '{"schema":"feature-decisions/1","id":7,"level":"3a","note":"isomer open","by":"user","structure":null}', before
            pc.evaluate("s => TPDEC.setStructure(s, '268.10@5.40', { smiles: 'Oc1ccccc1', name: 'phenol', from: 'assistant' })", series)
            assert sent() == before[:-1] + ',"accepted":{"smiles":"Oc1ccccc1","name":"phenol","by":"user","from":"assistant"}}', sent()
            pc.evaluate("s => TPDEC.set(s, '268.10@5.40', '', '')", series)
            assert json.loads(sent()) == {"schema": "feature-decisions/1", "id": 7, "level": "", "note": "", "by": "user", "structure": None, "accepted": {"smiles": "Oc1ccccc1", "name": "phenol", "by": "user", "from": "assistant"}}
        step("CARD-ACCEPTED-STRUCTURE: the Card button sends the accepted structure beside the level, and never a level of its own", decisions)
        def accepted():
            # the Structure slot shows the structure the chemist accepted (TPDEC) with the assistant off, follows `tpdec`, removes it and takes the drawing of Draw
            pa = fresh(); series = {"files": ["s1.mzML", "s2.mzML"], "formula": "C6H6"}; K = "268.10@5.40"; S = "#sl-panel [data-slot=structure]"
            fill = lambda pg: pg.evaluate("([d, m]) => TPSLOTS.fill(document.getElementById('sl-panel'), d, m)", [DOC, {**MODEL, "decide": {"series": series, "key": K}}])
            st = lambda: pa.evaluate("([s, k]) => ({ a: TPDEC.structure(s, k), d: TPDEC.get(s, k) })", [series, K])
            ops = lambda: pa.evaluate("() => NB.ops.filter(o => /^structure_/.test(o.op)).map(({ t, ...o }) => o)")
            say = lambda: pa.inner_text(S + " [data-slots=accepted] [role=status]")
            wait = lambda js: pa.wait_for_function("() => { const [s, k] = %s; return %s; }" % (json.dumps([series, K]), js))   # the state, never a pause
            key = lambda sel: (pa.focus(S + " " + sel), pa.keyboard.press("Enter"))
            LEVEL = {"level": "3a", "note": "isomer open"}
            fill(pa)
            assert pa.get_attribute(S, "data-state") == "empty" and "Nothing in this table yet" in pa.inner_text(S), pa.inner_text(S)
            assert pa.is_hidden(S + " [data-slots=remove]") and pa.is_visible(S + " [data-slots=keep-draw]") and pa.locator(S + " [data-ai]").count() == 0
            pa.evaluate("([s, k]) => { TPDEC.set(s, k, '3a', 'isomer open'); TPDEC.setStructure(s, k, { smiles: 'Oc1ccccc1', name: 'phenol', from: 'assistant' }); }", [series, K])
            pa.wait_for_selector(S + " [data-slots=accepted-pic] svg")
            assert pa.get_attribute(S + " [data-slots=accepted-pic] svg", "aria-label") == "Accepted structure phenol" and pa.locator(S + " [data-slots=accepted-pic] svg path").count() == 0, "a whole structure, no brackets"
            t = pa.inner_text(S); assert "✓ filled" in t and "Accepted structure: phenol · Oc1ccccc1" in t and "Accepted by the user · origin assistant" in t and "Nothing in this table yet" not in t, t
            assert pa.get_attribute(S, "data-state") == "filled"
            key("[data-slots=keep-draw]"); assert "Draw is not open yet" in say(), say()
            assert st() == {"a": {"smiles": "Oc1ccccc1", "name": "phenol", "by": "user", "from": "assistant"}, "d": LEVEL}, st()
            key("[data-slots=remove]")
            assert st() == {"a": None, "d": LEVEL}, st()
            assert "was removed" in say() and pa.get_attribute(S, "data-state") == "empty" and "Nothing in this table yet" in pa.inner_text(S), pa.inner_text(S)
            assert pa.evaluate("() => document.activeElement.dataset.slots") == "keep-draw" and pa.is_hidden(S + " [data-slots=remove]")
            assert ops() == [{"id": 7, "smiles": "Oc1ccccc1", "name": "phenol", "from": "assistant", "op": "structure_remove", "actor": "user"}], ops()
            # Draw: its drawing becomes the row's structure (from user); a second drawing replaces it only on the second press
            pa.evaluate("() => setView('draw')"); pa.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000)
            pa.evaluate("() => TPDraw.load('CCO')"); eth = pa.evaluate("() => TPDraw.smiles()"); assert eth, eth
            key("[data-slots=keep-draw]"); wait("!!TPDEC.structure(s, k)")
            assert st() == {"a": {"smiles": eth, "name": "", "by": "user", "from": "user"}, "d": LEVEL}, st()
            assert "now your structure" in say() and "Accepted by the user · origin user" in pa.inner_text(S), pa.inner_text(S)
            assert ops()[1:] == [{"id": 7, "smiles": eth, "name": "", "from": "user", "op": "structure_accept", "actor": "user"}], ops()
            assert pa.evaluate("() => Promise.race([TPDraw.load('Oc1ccccc1'), new Promise(r => setTimeout(() => r('pending'), 15000))])") is True, "a load over a loaded drawing asks nothing (DRAW-LOAD-UNSAVED)"; phe = pa.evaluate("() => TPDraw.smiles()"); assert phe and phe != eth, phe
            key("[data-slots=keep-draw]"); wait("document.querySelector('%s [data-slots=keep-draw]').textContent === 'Replace with the drawing'" % S)
            assert "already accepted" in say() and st()["a"]["smiles"] == eth and len(ops()) == 2, (say(), st())
            pa.keyboard.press("Enter"); wait("TPDEC.structure(s, k).smiles === %s" % json.dumps(phe))
            assert st()["d"] == LEVEL and len(ops()) == 3 and pa.inner_text(S + " [data-slots=keep-draw]") == "Keep the Draw drawing", (st(), ops())
            # a drawing with an open part (level 3 of TPDraw.partial) or an empty one is never kept
            for part, word in (({"smiles": "c1ccccc1", "delta": "+O", "level": 3}, "open part"), ({"smiles": "", "delta": "", "level": None}, "Draw is empty")):
                pa.evaluate("p => { window.__partial = window.__partial || TPDraw.partial; TPDraw.partial = async () => p; }", part)
                key("[data-slots=keep-draw]"); wait("document.querySelector('%s [data-slots=accepted] [role=status]').textContent.includes('%s')" % (S, word))
            pa.evaluate("() => { TPDraw.partial = window.__partial; }")
            assert st()["a"]["smiles"] == phe and len(ops()) == 3, st()
            # 390 px: the accepted structure and its buttons fit, no horizontal scroll; axe on the slot with a structure
            pn = fresh(width=390); pn.evaluate("([s, k]) => TPDEC.setStructure(s, k, { smiles: 'Oc1ccccc1', name: 'phenol', from: 'user' })", [series, K]); fill(pn)
            pn.wait_for_selector(S + " [data-slots=accepted-pic] svg")
            w = pn.evaluate("() => [document.documentElement.scrollWidth, document.documentElement.clientWidth]"); assert w[0] <= w[1], w
            small = pn.evaluate("s => [...document.querySelectorAll(s + ' button')].map(b => b.getBoundingClientRect()).filter(r => r.width < 24 || r.height < 24).length", S); assert small == 0, small
            if lib.axe_path():
                pn.add_script_tag(path=lib.axe_path())
                v = pn.evaluate("axe.run(document.getElementById('sl-panel'), {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => [v.id, v.nodes.length]))")
                assert not v, v
        step("ACCEPTED-STRUCTURE-SLOT: the slot shows the accepted structure with the assistant off, Remove and the Draw drawing are the user's and never touch the level", accepted)
        def dark():
            pd = fresh("dark"); show(pd); assert len(cards(pd)) == 9
            assert pd.evaluate("() => getComputedStyle(document.querySelector('#sl-panel .tpsl-card h4')).color") != "rgb(0, 0, 0)"
        step("dark theme draws the same tab", dark)
        AXE = lib.axe_path()
        def axe():
            if not pg.evaluate("!!window.axe"): pg.add_script_tag(path=AXE)
            v = pg.evaluate("axe.run(document.getElementById('sl-panel'), {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => [v.id, v.nodes.length]))")
            assert not v, v
        if AXE: step("axe: no serious or critical violation", axe)
        else: print("SKIP axe-core not available")
        b.close()
finally:
    srv.terminate()
for n, r in steps: print(("PASS " if r == "ok" else "FAIL ") + n + ("" if r == "ok" else " :: " + r))
if errs: print("pageerrors:", errs[:3])
sys.exit(1 if any(r != "ok" for _, r in steps) or errs else 0)
