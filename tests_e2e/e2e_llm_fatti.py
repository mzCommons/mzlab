"""The facts of the open files without a model (flow/lazy/flow-llm-facts.js, docs/agenti/llm.md «Fatti senza modello»): in the profile «research» with the assistant off, three
synthetic files open, the Flow shows the «Files» card and the proposals of the parameters; the inspection and the proposal (with the measure of the open files) are the same bytes as
`mzlab-cli llm inspect` and `llm params DIR --estimate` (tests/data/llm/fatti/), and each quoted measure is shown on its card; «Apply» is one entry of Undo; the readers of the assistant get the inspection (accepted, not skipped); axe and target sizes; no request leaves the site.
Run from the repo root: python3 tests_e2e/e2e_llm_fatti.py"""
import base64, json, socket, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib import free_port, wait_for_js, axe_path, stage; PORT = free_port()
AXE = axe_path()
TAB = '#nav button[data-v="flow"]'
FACTS = ["B_FullMass-t0.mzML", "B_MRM-t0.mzML", "C_IDA-t0.mzML"]   # crates/mzlab-cli/src/llm_facts_tests.rs
GOLD = ROOT / "tests" / "data" / "llm" / "fatti"
steps = []; errs = []; reqs = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:700]))

tmp = Path(tempfile.mkdtemp())
subprocess.run([sys.executable, str(ROOT / "tools" / "dati_sintetici.py"), str(tmp / "dati")], check=True, stdout=subprocess.DEVNULL)
FILES = [tmp / "dati" / f for f in FACTS]
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(tmp / "site")], check=True)
from lib_sito import add_wasm; add_wasm(tmp / "site")
from lib import build_feat; build_feat(tmp / "site" / "static")   # the `hr` .wasm the page measures the open files with (features.estimate)
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(tmp / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(2000):
    try: socket.create_connection(("127.0.0.1", PORT), timeout=1).close(); break
    except OSError: pass
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        def fresh(on=False, coarse=False, files=FILES):
            c = b.new_context(viewport={"width": 1400, "height": 1000}, has_touch=coarse, is_mobile=coarse); pg = c.new_page()
            pg.on("pageerror", lambda e: errs.append(str(e))); pg.on("request", lambda r: reqs.append(r.url))
            settings = json.dumps({"on": on, "provider": "anthropic", "model": "claude-sonnet-5-5", "level": "L1"})
            consent = json.dumps({"anthropic": {"classes": ["plan", "summary", "names"]}}) if on else "{}"
            pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');localStorage.setItem('mzlab.llm',%s);localStorage.setItem('mzlab.llm.consensus',%s);}catch(_){}"
                               % (json.dumps(settings), json.dumps(consent)))
            pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
            if files:
                stage(pg, files)
                # a file with two parts (MS1, MS2) has two rows: wait for every file
                wait_for_js(pg, "new Set(E.files.map(f => String(f.file).split('#')[0])).size >= %d" % len(files), 90000)
            pg.wait_for_selector(TAB, timeout=60000); pg.click(TAB); pg.wait_for_selector("#flx-root", timeout=30000)
            if files: pg.wait_for_selector("#flx-facts .flx-facts-file", timeout=60000)
            return pg

        pg = fresh()
        def card():
            names = pg.eval_on_selector_all("#flx-facts .flx-facts-file h4", "e => e.map(x => x.textContent)")
            assert names == [f"f{i + 1}: {n}" for i, n in enumerate(FACTS)], names
            text = pg.inner_text("#flx-facts")
            for want in ("Polarity", "positive", "Resolution", "unit (mass_decimals:1)", "Acquisition", "mrm", "dda", "Isolation", "36 windows", "Role", "t0 (proposed)", "Proposed parameters"):
                assert want in text, want
            assert pg.locator("#flx-assistant").count() == 0, "the assistant is off: no button, no panel"
            assert pg.evaluate("!window.MZLAB_LR_MISS || !window.MZLAB_LR_MISS.length"), pg.evaluate("window.MZLAB_LR_MISS")
        step("assistant off: the «Files» card and the proposals come from Rust alone", card)

        def same_bytes():
            r = pg.evaluate("""async () => { const S = (() => { let n = document.querySelector('#flx-root'); while (n && !n.__flow) n = n.parentElement; return n.__flow; })();
              const f = await FLOW.llmFacts.facts(S, false); return [f.inspection, f.proposal]; }""")
            assert r[0] + "\n" == (GOLD / "inspection.json").read_text(), r[0][:600]
            # the page measures the open files (estimate/1) and passes them: the proposal is the bytes of `llm params DIR --estimate`
            assert r[1] + "\n" == (GOLD / "proposal_estimate.json").read_text(), r[1][:600]
            quoted = [p for p in json.loads(r[1])["proposals"] if "estimate" in p]
            assert quoted, "some proposal quotes the measure of the files"
            pg.wait_for_selector("#flx-facts-props .flx-facts-est", timeout=60000)
            notes = pg.eval_on_selector_all("#flx-facts-props .flx-facts-est", "e => e.map(x => x.textContent)")
            assert len(notes) == len(quoted) and all(n.startswith("Measured on the files (") and "Not applied." in n for n in notes), notes
        step("the inspection and the proposal are the bytes of `mzlab-cli llm inspect|params --estimate`", same_bytes)

        def apply_undo():
            S = "(() => { let n = document.querySelector('#flx-root'); while (n && !n.__flow) n = n.parentElement; return n.__flow; })()"
            # the canvas takes the plan the page makes for the open files; its first group (MRM) has no step the proposals name: one is added as the user would, with a value of the user
            wait_for_js(pg, f"{S}.plan.inputs.some(i => i.type === 'samples')", 60000)
            pg.evaluate(f"""() => {{ const S = {S}, i = S.plan.steps.find(s => s.step.startsWith('features.detect@')) || FLOW.addStep(S.plan, S.reg, 'features.detect');
              FLOW.setParam(i, S.reg.byId.get('features.detect'), 'max_gap', 4); S.refresh(null); }}""")
            pg.click("#flx-facts button:is([title='Read open files again'],[data-tip='Read open files again'])")
            card = pg.locator(".flx-facts-prop[aria-label*='features.detect'][aria-label*='max_gap = ']"); expect(card).to_have_count(1, timeout=30000)
            want = float(card.get_attribute("aria-label").split(" = ")[1])
            state = f"() => {{ const S = {S}, i = S.plan.steps.find(s => s.step.startsWith('features.detect@')); return [S.history.length, JSON.stringify(S.plan), i.params?.max_gap ?? FLOW.defaults(i, S.reg.byId.get('features.detect')).max_gap]; }}"
            before = pg.evaluate(state); assert before[2] == 4 != want, (before, want)
            card.get_by_role("button", name="Apply").click(); after = pg.evaluate(state)
            assert after[0] == before[0] + 1 and after[2] == want, (want, before, after); expect(card).to_contain_text("Applied (Undo restores it).")
            pg.evaluate(f"() => {S}.undo()")
            assert pg.evaluate(f"() => JSON.stringify({S}.plan)") == before[1], "Undo gives the plan back"
            if pg.locator("#flx-facts-props button[aria-label^='Discard']").count():
                pg.locator("#flx-facts-props button[aria-label^='Discard']").first.click()
        step("«Apply» sets the proposed value in one entry of Undo; «Discard» leaves the plan", apply_undo)

        def a11y():
            for coarse in (False, True):
                q = pg if not coarse else fresh(coarse=True)
                need = 40 if coarse else 24
                small = q.evaluate("n => [...document.querySelectorAll('#flx-facts button, #flx-facts summary')].filter(e => e.offsetParent).map(e => [e.getAttribute('aria-label') || e.textContent, e.getBoundingClientRect()]).filter(x => x[1].width < n || x[1].height < n).map(x => x[0] + ' ' + Math.round(x[1].width) + 'x' + Math.round(x[1].height))", need)
                assert not small, (coarse, small)
                if AXE and not coarse:
                    q.add_script_tag(path=AXE)
                    v = q.evaluate("axe.run(document.querySelector('#flx-facts'), {resultTypes: ['violations']}).then(r => r.violations.filter(x => ['serious', 'critical'].includes(x.impact)).map(x => x.id + ': ' + x.nodes.length))")
                    assert not v, v
                if coarse: q.context.close()
        step("axe 0 serious, targets of 24 px (40 on touch)", a11y)
        pg.context.close()

        def readers():
            q = fresh(on=True)
            q.wait_for_selector("#flx-assistant", timeout=30000); wait_for_js(q, "!!window.MZLAB_LLM_AGENT")
            route = json.dumps({"route": "inspect", "need_data": ["inspection"], "language": "en", "suspicious": False})
            ok = json.dumps({"schema": "reading/1", "kind": "acquisition", "findings": [{"id": "F1", "topic": "polarity", "statement": "f1 is ESI+ full scan at unit resolution",
                             "evidence": ["inspection.files.f1.polarity", "inspection.files.f1.class"], "confidence": "high", "action": {"type": "none"}}], "questions": [], "numbers": []})
            r = q.evaluate("""async ([route, ok]) => {
              const S = (() => { let n = document.querySelector('#flx-root'); while (n && !n.__flow) n = n.parentElement; return n.__flow; })();
              const { AgentRun } = await import('/static/llm/llm-agente.js');
              // the client of the page with no network: the router and the reader answer as ready requests, the orchestrator closes the turn
              const answers = [[{ ev: 'text_delta', text: route }], [{ ev: 'text_delta', text: ok }]];
              window.MZLAB_LLM = { client: { needsKey: async () => false, sendRaw: async (p, m, req, sink) => { for (const e of answers.shift()) sink(e); },
                send: async (c, sink) => { for (const e of [{ ev: 'text_delta', text: 'f1 is full scan.' }, { ev: 'stop', reason: 'end' }]) sink(e); } } };
              const seen = [], inputs = {};
              const host = { show() {}, log() {}, sending() {}, done() {}, call: async () => ({ ok: true, content: {} }), ask: async () => false,
                readerInput: async role => { const v = await FLOW.llmFacts.readerInput(S, role); inputs[role] = v ? Object.keys(v) : null; return v; }, reader: i => seen.push([i.role, i.status]) };
              const run = new AgentRun(host); await run.open(true); await run.enableAssist(S.reg.steps);
              const out = await run.user('What are the open files?');
              const par = await FLOW.llmFacts.readerInput(S, 'parametri');
              return { out, seen, inputs, par: par ? Object.keys(par) : null };
            }""", [route, ok])
            assert r["out"] == "end", r
            assert r["seen"] == [["metadati", "accepted"]], r["seen"]
            assert r["inputs"] == {"metadati": ["inspection/1"]}, r["inputs"]
            assert r["par"] == ["param-proposal/1"], r["par"]
            # the live run of the Flow leaves a table: the reader of the checks gets it, read at the resolution of the files
            wait_for_js(q, "(async () => { let n = document.querySelector('#flx-root'); while (n && !n.__flow) n = n.parentElement; return !!(window.__tab = await FLOW.llmFacts.readerInput(n.__flow, 'interprete')); })()")
            t = q.evaluate("window.__tab")
            assert t["tabcheck/1"]["schema"] == "tabcheck/1" and t["resolution"] == "unit" and t["tabcheck/1"]["table"]["high_resolution"] is False, t
            q.context.close()
        step("the readers get the inspection of the page and are accepted, not skipped", readers)

        def shows():
            """`ui_show` in the page as the user has it: the panels of Data and the table under the canvas, then the refusals with their reason."""
            show = """async calls => { let n = document.querySelector('#flx-root'); while (n && !n.__flow) n = n.parentElement;
              const S = n.__flow, results = FLOW.llmResults.make({ S, runs: { states: {} } }), T = FLOW.llmTools({ S, runs: { states: {} }, results, select() {} }), out = [];
              for (const [show, args] of calls) { const r = await T.call('ui_show', { show, args }); out.push(r.ok ? r.content : [r.content.error_key, r.content.params]); }
              return out; }"""
            panels = "E.panels.map(p => ({type: p.type, id: p.id, link: p.link, mz: p.traces?.[0]?.mz, r0: p.r0, r1: p.r1, files: (p._a?.sr || []).map(s => E.files[s.k].file), drawn: !!p._a}))"
            def ready(q): q.wait_for_selector("#flx-assistant", timeout=30000); wait_for_js(q, "!!(window.FLOW.llmShow && window.MZLAB_LLM_AGENT)")
            q = fresh(on=True); ready(q)
            had = {x["id"] for x in q.evaluate(panels)}
            r = q.evaluate(show, [["show_xic", {"mz": 200.1}]])[0]
            assert r["shown"] == "show_xic" and q.evaluate("S.view") == "data" and q.locator("#v-data").is_visible(), r
            new = [x for x in q.evaluate(panels) if x["id"] not in had]
            assert [x["type"] for x in new] == ["xic"] and abs(new[0]["mz"] - 200.1) < 0.5 and new[0]["drawn"] and len(set(new[0]["files"])) == r["files"] > 0, (r, new)
            span = q.evaluate("E.panels.find(p => p.type === 'xic')._a.full"); at = (span[0] + span[1]) / 2
            r = q.evaluate(show, [["show_spectrum_at_rt", {"rt_min": at}], ["show_spectrum_at_rt", {"rt_min": span[1] + 100}]])
            spec = [x for x in q.evaluate(panels) if x["id"] not in had and x["type"] == "spec"]
            assert r[0]["shown"] == "show_spectrum_at_rt" and len(spec) == 1 and spec[0]["r0"] <= r[0]["rt_min"] <= spec[0]["r1"] and abs(r[0]["rt_min"] - at) < 0.2, (r, spec, at)
            assert r[1][0] == "err.llm.show.rt" and r[1][1]["to"] < span[1] + 100, r[1]
            # a row of the table the last run left: the view opens in the Flow, at that row
            table = ROOT / "crates" / "mzlab-feat" / "tests" / "data" / "companions" / "table.mzfeat"
            q.evaluate("""b64 => { let n = document.querySelector('#flx-root'); while (n && !n.__flow) n = n.parentElement; const S = n.__flow;
              const i = FLOW.addStep(S.plan, S.reg, 'features.gapfill'); i.id = 'gap'; S.refresh(null);
              S.results = { gap: [{ type: 'table', label: 'series.mzfeat', load: async () => new File([Uint8Array.from(atob(b64), c => c.charCodeAt(0))], 'series.mzfeat') }] }; }""", base64.b64encode(table.read_bytes()).decode())
            r = q.evaluate(show, [["show_row", {"table": "gap", "row": 5}], ["show_row", {"table": "gap", "row": 2}], ["show_row", {"table": "gap", "row": 999}]])
            assert r[:2] == [{"shown": "show_row", "table": "gap", "row": 5}, {"shown": "show_row", "table": "gap", "row": 2}] and r[2] == ["err.llm.show.row", {"row": 999, "table": "gap"}], r
            assert q.evaluate("[S.view, FEATMAP.openId()]") == ["flow", 2] and q.locator(".flx-res").count() == 1
            expect(q.locator(".flx-res .tpt-head")).to_be_in_viewport(ratio=1)
            # with a blank in the sample list the view opens with «Not in blank» on: a row that filter hides is shown all the same
            hidden = q.evaluate("""async () => { let n = document.querySelector('#flx-root'); while (n && !n.__flow) n = n.parentElement; const S = n.__flow, item = S.results.gap[0];
              const names = FEATMAP.names, ids = FEATMAP.rows().map(r => r.id);
              // the page's own list when the canvas already took the plan of the page: a plan has one
              if (!S.plan.inputs.some(i => i.type === 'samples')) S.plan.inputs.push({ name: 'list', sha256: '', type: 'samples' });
              S.samples = { ...S.samples, [S.plan.inputs.find(i => i.type === 'samples').name]: { schema: 'samples/1', samples: names.map((file, i) => ({ file, kind: i ? 'sample' : 'blank', injection_order: i + 1, replicate: 1, series: '', matrix: '', time_unit: 'min' })) } };
              await FLOW.openResult(item);
              while (!/of [1-9]/.test(document.querySelector('.flx-res #ft-n').textContent)) await new Promise(r => setTimeout(r, 20));
              return [document.querySelector('.flx-res [data-fc=blank]').getAttribute('aria-pressed'), ids.filter(id => !FEATMAP.rows().some(r => r.id === id))]; }""")
            assert hidden[0] == "true" and hidden[1], hidden
            r = q.evaluate(show, [["show_row", {"table": "gap", "row": hidden[1][0]}]])
            assert r == [{"shown": "show_row", "table": "gap", "row": hidden[1][0]}] and q.evaluate("FEATMAP.openId()") == hidden[1][0], (hidden, r)
            assert q.locator(".flx-res [data-fc=blank]").get_attribute("aria-pressed") == "false"
            q.context.close()
            # nothing to show: each says why
            calls = [["show_xic", {"mz": 200.1}], ["show_spectrum_at_rt", {"rt_min": 1}], ["show_row", {"table": "gap", "row": 1}]]
            q = fresh(on=True, files=[]); ready(q)
            assert [x[0] for x in q.evaluate(show, calls)] == ["err.llm.show.files", "err.llm.show.files", "err.llm.result.none"]
            q.context.close()
            q = fresh(on=True, files=FILES[1:2]); ready(q)
            assert [x[0] for x in q.evaluate(show, calls[:2])] == ["err.llm.show.scans"] * 2
            q.context.close()
        step("the assistant shows an XIC, a spectrum and a row in the real page, or says why not", shows)

        def outside():
            ext = [u for u in reqs if not u.startswith(f"http://127.0.0.1:{PORT}/") and not u.startswith(("data:", "blob:"))]
            assert not ext, ext[:5]
            assert not errs, errs[:3]
        step("no request left the site and no script error", outside)
        b.close()
finally:
    srv.terminate()
bad = [s for s in steps if s[1] != "ok"]
for n, r in steps: print(("PASS " if r == "ok" else "FAIL ") + n + ("" if r == "ok" else " :: " + r))
sys.exit(1 if bad else 0)
