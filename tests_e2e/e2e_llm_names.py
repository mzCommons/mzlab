"""«Hide file names» in the real page: whatever tool the assistant calls, no request to the provider holds the name of a file, of a sample or of a folder of this computer. The
open files, the plan, the sample list and the error of a run all carry one invented word; a fake client keeps the exact text of every request (built by the module as it would leave)
and the word must not be in any. What the user types is theirs and leaves as typed, alone. Then: a plan proposed with the aliases is applied with the real names and the card shows
the real names; an alias stays when another file opens; the switch turned on in the middle of a conversation cleans what was said before; with the names not hidden nothing changes.
The same for the readers and for the public demo, whose settings are fixed.
Run from the repo root: python3 tests_e2e/e2e_llm_names.py"""
import json, shutil, socket, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib import free_port, wait_for_js, stage, Steps; PORT = free_port()
TAB = '#nav button[data-v="flow"]'
WORD = "quillfeather"      # invented; in every name below, in no word of mzLab
NAMES = {"B_FullMass-t0.mzML": "Quillfeather-lot7-t0.mzML", "B_MRM-t0.mzML": "Quillfeather (2) t0.mzML", "C_IDA-t0.mzML": "Quillfeather_20260102_t0.mzML"}
step = steps = Steps(); errs = []

tmp = Path(tempfile.mkdtemp())
subprocess.run([sys.executable, str(ROOT / "tools" / "dati_sintetici.py"), str(tmp / "data")], check=True, stdout=subprocess.DEVNULL)
FILES = []
for old, new in NAMES.items():
    shutil.copy(tmp / "data" / old, tmp / new); FILES.append(tmp / new)
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(tmp / "site")], check=True)
from lib_sito import add_wasm; add_wasm(tmp / "site")
from lib import build_feat; build_feat(tmp / "site" / "static")
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(tmp / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(2000):
    try: socket.create_connection(("127.0.0.1", PORT), timeout=1).close(); break
    except OSError: pass

# the page of the user: a plan on the open files, a list that is not open, a parameter that selects files by name, a label, a sample list and a run that fails naming a folder
SETUP = """() => {
  const S = window.__S = (() => { let n = document.querySelector('#flx-root'); while (n && !n.__flow) n = n.parentElement; return n.__flow; })();
  const names = [...new Set(E.files.map(f => String(f.file).split('#')[0]))].sort();
  S.plan.inputs = [];
  for (const name of names) S.plan.inputs.push({ name, sha256: '', type: 'mzml' });
  S.plan.inputs.push({ name: 'quillfeather targets.csv', sha256: '', type: 'samples' });
  const add = id => FLOW.addStep(S.plan, S.reg, id);
  S.plan.steps = [];
  const index = add('index.mzidx'), detect = add('features.detect'), align = add('features.align'), cmp = add('table.compare');
  detect.in = { index: index.id + '.index' }; align.in = { peaks: detect.id + '.peaks' }; cmp.in = { table: align.id + '.table' };
  index.label = 'Quillfeather-lot7-t0 only'; index.in = { source: names.map(n => 'file:' + n) };
  cmp.params = { ...(cmp.params || {}), ref: 'quillfeather-lot7*, Quillfeather (2) t0', blank: 'MQ-Quillfeather' };
  S.samples = { 'quillfeather targets.csv': { schema: 'samples/1', columns: [], samples: names.map((file, i) => ({ file, sample_id: 'Quillfeather patient ' + (i + 1), group: 'MQ-Quillfeather', series: 'Quillfeather', matrix: 'MQ', extra: { site: 'riverbank' } })) } };
  FLOW.runners.web = { kit: (FLOW.runners.web || {}).kit, available: () => true, preflight: async () => null, run: async () => { throw { key: 'err.flow.run', params: { file: '/data/quillfeather/study 4/' + names[0], out: 'D:\\\\Work\\\\Quillfeather\\\\runs\\\\last', sample: 'Quillfeather patient 2', reason: "cannot read '" + names[1] + "': the index of Quillfeather_20260102_t0 is damaged" } }; } };
  if (FLOW.runners.desktop) FLOW.runners.desktop = { available: () => false };
  S.refresh(null);
  return names;
}"""
# a client that sends nothing: it builds each request as the module would and answers with the next scripted turn
CLIENT = """async ({ turns, sub }) => {
  Object.assign(window, { __sent: [], __turns: turns, __sub: sub });
  if (window.__client) return;      // the conversation keeps its client: only the script is new
  const { SiteClient } = await import('/static/llm/llm-clienti.js'), real = window.__client = new SiteClient();
  const answer = (sink, ev) => { for (const e of ev) sink(e); };
  window.MZLAB_LLM = { client: { needsKey: async () => false, providers: () => real.providers(), stop() {}, close() {},
    sendRaw: async (p, m, req, sink) => { __sent.push(typeof req === 'string' ? req : JSON.stringify(req)); answer(sink, [{ ev: 'text_delta', text: __sub }]); },
    send: async (conv, sink) => { __sent.push(JSON.stringify(await real.request(conv)));
      const t = __turns.shift();
      if (!t) return answer(sink, [{ ev: 'text_delta', text: 'Done.' }, { ev: 'stop', reason: 'end' }]);
      const n = 'c' + __sent.length + 't' + Date.now(); answer(sink, [{ ev: 'tool_call_start', id: n, name: t[0] }, { ev: 'tool_call_delta', json: JSON.stringify(t[1]) }, { ev: 'tool_call_end', id: n }, { ev: 'stop', reason: 'tool' }]); } } };
}"""
CALLS = {      # one call or more of every tool of the catalog (checked below)
    "flow_list_steps": [{}], "flow_describe_step": [{"step": "table.compare@1"}], "flow_get_plan": [{}], "flow_add_step": [{"step": "table.pca@1", "label": "PCA of f1"}],
    "flow_set_param": [], "flow_remove_step": [], "flow_run": [{}], "flow_status": [{}], "flow_read_result": [], "data_summary": [{}], "data_inspect": [{"files": ["f1", "f3"]}],
    "params_propose": [{"steps": ["features.detect@3"]}], "table_check": [{}], "table_rows": [{}], "table_ms2": [{"id": 1}], "table_row": [{"id": 1}], "table_xic": [{"id": 1}], "row_evidence": [{"ids": [1]}], "row_shortlist": [{}], "series_qc": [{}], "methods_text": [{}, {"text": "The files were read with mzLab."}], "ask_user": [], "chart_make": [{"spec": {"schema": "grafico/1", "view": "none"}}],
    "code_export": [{"language": "python", "goal": "f1"}], "ui_show": [{"show": "select_node", "args": {"instance": "INDEX"}}], "flow_check": [], "flow_propose_plan": [],
    "library_list": [{}], "library_download": [{}], "library_use": [],
    "ui_state": [{}], "ui_commands": [{}], "ui_run": [{"id": "view.data"}, {"id": "view.flow"}]}

def leaks(texts, typed="\0"):
    out = []
    for i, t in enumerate(texts):
        t = t.replace(typed, ""); k = t.lower().find(WORD)
        if k >= 0: out.append(f"request {i}: …{t[max(0, k - 60):k + 60]}…")
    return out

def talk(pg, text):
    """One message in the panel; every card gets its first answer and its first button («Allow», «Apply»); the methods text is no question, its button only saves."""
    pg.fill("#flx-llm-input", text); pg.click("#flx-llm button[aria-label='Send message']")
    pg.evaluate("""() => new Promise((ok, no) => { const end = Date.now() + 90000, t = setInterval(() => {
      const b = document.querySelector(`#flx-llm-log .flx-llm-card:not([aria-label='Methods text']) .row button`); if (b) { if (b.disabled) b.closest('.flx-llm-card').querySelector('input')?.click(); b.click(); }
      else if (document.getElementById('flx-llm-stop').hidden) { clearInterval(t); ok(); } else if (Date.now() > end) { clearInterval(t); no(new Error('the turn did not end')); } }, 60); })""")

try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        def fresh(hide=True, demo=False, live=False):
            c = b.new_context(viewport={"width": 1400, "height": 1000}); pg = c.new_page(); pg.on("pageerror", lambda e: errs.append(str(e)))
            settings = json.dumps({"on": True, "provider": "anthropic", "model": "claude-sonnet-5-6", "level": "L1", "hideNames": hide})
            if not demo:
                pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');localStorage.setItem('mzlab.llm',%s);localStorage.setItem('mzlab.llm.consensus',%s);}catch(_){}"
                                   % (json.dumps(settings), json.dumps(json.dumps({"anthropic": {"classes": ["plan", "summary", "names", "peaks"]}}))))
            pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
            stage(pg, FILES)
            wait_for_js(pg, "new Set(E.files.map(f => String(f.file).split('#')[0])).size >= 3", 90000)
            pg.wait_for_selector(TAB, timeout=60000); pg.click(TAB); pg.wait_for_selector("#flx-root", timeout=30000); pg.evaluate("window.FLOW.whenLate")
            if demo:
                pg.click("#flx-assistant-try"); pg.wait_for_selector("#llm-c-ok", timeout=60000)
                pg.check("#llm-c-adult"); pg.click("#llm-c-ok"); pg.wait_for_selector("#flx-llm:not([hidden])", timeout=30000)
            else:
                pg.wait_for_selector("#flx-assistant", timeout=30000); pg.click("#flx-assistant")
            wait_for_js(pg, "!!window.MZLAB_LLM_AGENT")
            if live: wait_for_js(pg, "(async () => !!(window.__item = await FLOW.webTableItem()))()", 60000)      # the table of the live run
            assert sorted(pg.evaluate(SETUP)) == sorted(NAMES.values())
            return pg
        def script(pg, turns, sub=""): pg.evaluate(CLIENT, {"turns": turns, "sub": sub})
        def plan(pg): return pg.evaluate("() => JSON.parse(FLOW.exportText(__S.plan))")

        def every_tool():
            pg = fresh()
            catalog = pg.evaluate("async () => (await (await fetch('/static/llm/tools-1.json')).json()).tools.map(t => t.name)")
            assert set(catalog) <= set(CALLS), ("a new tool: add its call here", sorted(set(catalog) - set(CALLS)))
            ids = {s["step"].split("@")[0]: s["id"] for s in plan(pg)["steps"]}
            calls = json.loads(json.dumps(CALLS).replace("INDEX", ids["index.mzidx"]))
            calls["flow_read_result"] = [{"instance": ids["index.mzidx"], "port": "index"}]
            calls["flow_set_param"] = [{"instance": ids["table.compare"], "step": "table.compare@1", "name": "blank", "value": "f2_stem"}]
            calls["library_use"] = [{"instance": ids["table.compare"]}]
            calls["ask_user"] = [{"questions": [{"id": "q1", "text": "Is f1 a blank?", "options": ["yes", "no"]}]}]
            wrong = {"format": "mzflow/2", "program": {"name": "mzLab", "version": "1"}, "inputs": [{"name": "f1", "sha256": ""}], "steps": [{"id": "x", "step": "table.compare@1", "in": {"table": "file:f1"}, "params": {"ref": "f1"}}]}
            calls["flow_check"] = [{"plan": wrong}]; calls["flow_propose_plan"] = [{"plan": wrong}]
            order = ["flow_run", *[c for c in catalog if c not in ("flow_run", "flow_remove_step")], "flow_get_plan"]
            turns = [[n, a] for n in order for a in calls[n]] + [["flow_remove_step", {"instance": ids["table.compare"]}], ["flow_get_plan", {}]]
            script(pg, turns)
            talk(pg, "Try every tool")
            sent = pg.evaluate("window.__sent")
            assert {t[0] for t in turns} == set(catalog) and len(sent) == len(turns) + 1, (len(sent), len(turns), pg.inner_text("#flx-llm-log")[-300:])
            assert not leaks(sent), leaks(sent)[:3]
            assert WORD not in pg.evaluate("document.getElementById('flx-llm-sent').textContent.toLowerCase()"), "«What will be sent»"
            pg.context.close()
        step("names hidden: no request holds a name of a file, a sample or a folder, whatever tool is called", every_tool)

        def tables():
            pg = fresh(live=True)
            ids = {s["step"].split("@")[0]: s["id"] for s in plan(pg)["steps"]}
            pg.evaluate("id => { __S.samples = {}; __S.results = { [id]: [{ ...__item, type: FLOW.ports(__S.reg.byId.get('features.align').out).find(p => p.name === 'table').type }] }; }", ids["features.align"])
            turns = [["table_rows", {"limit": 5}], ["table_ms2", {"id": 1}], ["table_row", {"id": 1}], ["table_xic", {"id": 1}], ["table_check", {}], ["series_qc", {"control": 1}], ["flow_read_result", {"instance": ids["features.align"], "port": "table"}]]
            script(pg, turns); talk(pg, "Read the table")
            sent = pg.evaluate("window.__sent")
            said = sent[-1][:sent[-1].index("input_schema")] if "input_schema" in sent[-1] else sent[-1]
            said = said[said.index("Read the table"):] if "Read the table" in said else said[-3000:]
            assert "max_area" in said and "tabcheck/1" in said and "f1" in said, said[-900:]
            assert not leaks(sent), leaks(sent)[:3]
            pg.context.close()
        step("names hidden: the table of the last run and its checks show aliases", tables)

        def quality():
            """The quality of the series and the methods text, by the engine of the page: a text with a number the run does not have is refused, the right one is a card with its file."""
            pg = fresh(live=True); ids = {s["step"].split("@")[0]: s["id"] for s in plan(pg)["steps"]}
            pg.evaluate("""([id, run]) => { __S.samples = {}; __S.results = { [id]: [{ ...__item, type: FLOW.ports(__S.reg.byId.get('features.align').out).find(p => p.name === 'table').type }] };
              FLOW.lastRunReport = async () => new Blob([run]); }""", [ids["features.align"], (ROOT / "tests/golden/feat/methods-run-report.json").read_text()])
            good, wrong = "Peaks need a minimum S/N of 3.", "Peaks need a minimum S/N of 8642."      # 3 is in the record of this invented run
            script(pg, [["series_qc", {"control": 1}], ["methods_text", {}], ["methods_text", {"text": wrong}], ["methods_text", {"text": good}]]); talk(pg, "Write the methods")
            last = pg.evaluate("window.__sent")[-1]
            for part in ("series-qc/1", "change_limit", "show_row", "err.methods.numbers", "8642"): assert part in last, (part, last[-2500:])
            card = pg.locator(".flx-llm-card[aria-label='Methods text']"); text = card.inner_text()
            assert card.count() == 1 and good in text and "8642" not in text, text
            box = card.bounding_box(); panel = pg.locator("#flx-llm").bounding_box(); assert box["x"] + box["width"] <= panel["x"] + panel["width"] + 1, (box, panel)
            with pg.expect_download() as d: card.get_by_role("button", name="Save .md").click()
            assert d.value.suggested_filename == "methods.md" and Path(d.value.path()).read_text() == good
            if len(sys.argv) > 1: pg.screenshot(path=sys.argv[1])
            pg.context.close()
        step("the quality of the series and a methods text with only the numbers of the run", quality)

        def proposed():
            pg = fresh(); real = plan(pg)
            script(pg, [["flow_get_plan", {}]]); talk(pg, "What is the plan?")
            body = json.loads(pg.evaluate("window.__sent")[-1])["body"]; body = json.loads(body) if isinstance(body, str) else body
            seen = [x for m in body["messages"] for x in m["content"] if isinstance(x, dict) and x.get("type") == "tool_result"][-1]["content"]
            seen = seen if isinstance(seen, str) else seen[0]["text"]
            got = json.loads(seen)["plan"]
            assert [i["name"] for i in got["inputs"]] == ["f1", "f2", "f3", "in1"], got["inputs"]
            cmp = [s for s in got["steps"] if s["step"].startswith("table.compare")][0]
            assert cmp["params"]["blank"].startswith("group"), cmp["params"]     # a group that mzLab read in the names of the files
            for s in got["steps"]:
                if s["step"].startswith("table.compare"): s["params"]["blank"] = "f3_stem"
            script(pg, [["flow_check", {"plan": got}], ["flow_propose_plan", {"plan": got, "note": "f3 is the blank"}]])
            talk(pg, "Use the third file as the blank")
            sent = pg.evaluate("window.__sent"); assert not leaks(sent), "the second message"
            assert pg.evaluate("__S.history.length") and "Applied plan" in pg.inner_text("#flx-llm"), (sent[-1][-900:], pg.inner_text("#flx-llm-log")[-500:])
            now = plan(pg)
            assert now["inputs"] == real["inputs"], now["inputs"]
            assert [s["in"] for s in now["steps"]] == [s["in"] for s in real["steps"]], now["steps"]
            cmp = [s for s in now["steps"] if s["step"].startswith("table.compare")][0]
            assert cmp["params"]["blank"] == "Quillfeather_20260102_t0" and cmp["params"]["ref"] == "quillfeather-lot7*, Quillfeather (2) t0", cmp["params"]
            card = pg.inner_text("#flx-llm-log")
            assert "Quillfeather_20260102_t0" in card and "f3_stem" not in card and "Add input" not in card and "Remove input" not in card, card[-900:]
            pg.context.close()
        step("a plan proposed with the aliases is checked, shown and applied with the real names", proposed)

        def readers(demo=False):
            pg = fresh(demo=demo)
            script(pg, [["data_summary", {}], ["flow_get_plan", {}]], json.dumps({"route": "inspect", "need_data": ["inspection"], "language": "en", "suspicious": False}))
            if demo: talk(pg, "Explain Quillfeather-lot7-t0.mzML")
            else:
                pg.evaluate("""async () => { const { AgentRun } = await import('/static/llm/llm-agente.js');
                  const run = new AgentRun({ show() {}, log() {}, sending() {}, done() {}, ask: async () => false, call: async () => ({ ok: true, content: { file: 'Quillfeather-lot7-t0.mzML' } }),
                    names: () => FLOW.llmFacts.names ? FLOW.llmFacts.names(__S) : null, readerInput: () => ({ 'inspection/1': { files: [{ alias: 'f1', name: 'Quillfeather-lot7-t0.mzML', polarity: 'positive' }] } }) });
                  await run.open(true); await run.enableAssist(__S.reg.steps); await run.user('Explain Quillfeather-lot7-t0.mzML'); }""")
            sent = pg.evaluate("window.__sent")
            assert len(sent) >= 4, len(sent)
            typed = "Explain Quillfeather-lot7-t0.mzML"
            assert typed in sent[0] and not leaks(sent, typed), leaks(sent, typed)[:3]
            pg.context.close()
        step("names hidden: the router and the readers see no name", readers)
        step("public demo: no request holds a name", lambda: readers(True))

        def stable():
            pg = fresh(); ask = [["data_inspect", {}], ["flow_get_plan", {}]]
            script(pg, ask); talk(pg, "Look at the files")
            first = pg.evaluate("async () => (await FLOW.llmFacts.names(__S)).files")
            shutil.copy(tmp / "data" / "B_FullMass-t0.mzML", tmp / "A quillfeather.mzML"); pg.set_input_files("#pick", [str(tmp / "A quillfeather.mzML")])
            wait_for_js(pg, "new Set(E.files.map(f => String(f.file).split('#')[0])).size >= 4", 90000)
            pg.evaluate("__S.plan.inputs.push({ name: 'A quillfeather.mzML', sha256: '', type: 'mzml' })")
            script(pg, ask); talk(pg, "And now?")
            now = {f["name"]: f["alias"] for f in pg.evaluate("async () => (await FLOW.llmFacts.names(__S)).files")}
            assert all(now[f["name"]] == f["alias"] for f in first) and now["A quillfeather.mzML"] == "f4", (first, now)
            sent = pg.evaluate("window.__sent")
            assert not leaks(sent) and '"f4' in sent[-1].replace("\\", ""), leaks(sent)[:3]
            pg.context.close()
        step("an alias stays when another file opens", stable)

        def switched():
            pg = fresh(hide=False); typed = "What is in Quillfeather-lot7-t0.mzML?"
            script(pg, [["flow_get_plan", {}], ["data_summary", {}], ["flow_run", {}]]); talk(pg, typed)
            assert leaks(pg.evaluate("window.__sent"), typed), "the names were not hidden yet"
            pg.evaluate("localStorage.setItem('mzlab.llm', JSON.stringify({ ...JSON.parse(localStorage.getItem('mzlab.llm')), hideNames: true }))")
            script(pg, [["flow_get_plan", {}]]); talk(pg, "Again")
            sent = pg.evaluate("window.__sent")
            assert len(sent) == 2 and typed in sent[0] and not leaks(sent, typed), leaks(sent, typed)[:3]
            pg.context.close()
        step("the switch turned on in the middle of a conversation cleans what was said before", switched)

        def shown():
            pg = fresh(hide=False); script(pg, [["flow_get_plan", {}]])
            talk(pg, "What is in Quillfeather-lot7-t0.mzML?")
            sent = pg.evaluate("window.__sent")
            assert "in Quillfeather-lot7-t0.mzML?" in sent[0] and "Quillfeather (2) t0.mzML" in sent[-1] and "quillfeather-lot7*" in sent[-1], sent[-1][-600:]
            pg.context.close()
        step("names not hidden: the requests are as before", shown)
        step("no script error", lambda: (_ for _ in ()).throw(AssertionError(errs[:3])) if errs else None)
        b.close()
finally:
    srv.terminate()
bad = [s for s in steps if s[1] != "ok"]
for n, r in steps: print(("PASS " if r == "ok" else "FAIL ") + n + ("" if r == "ok" else " :: " + r))
sys.exit(1 if bad else 0)
