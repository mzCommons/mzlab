"""The assistant uses the program (`ui_state`, `ui_commands`, `ui_run`): the state is short and holds no file name with «Hide file names»; a command added to the registry is there with no other
change; a command that cannot work gives its reason and does nothing; a command that sends data asks first, the others do not; each run is a line of the register with one Undo; on another
view a line says what the assistant does, stops it and leads back to the chat. A fake client answers with scripted turns; the files are invented.
Run from the repo root: python3 tests_e2e/e2e_llm_commands.py"""
import json, shutil, socket, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib import free_port, wait_for_js, stage, Steps; PORT = free_port()
TAB = '#nav button[data-v="flow"]'
NAMES = {"B_FullMass-t0.mzML": "Quillfeather-lot7-t0.mzML", "C_IDA-t0.mzML": "Quillfeather_20260102_t0.mzML"}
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

# a client that sends nothing: it keeps the text of each request and answers with the next scripted call; `hold` = a turn that waits until Stop
CLIENT = """async ({ turns }) => {
  Object.assign(window, { __sent: [], __turns: turns });
  if (window.__client) return;
  const { SiteClient } = await import('/static/llm/llm-clienti.js'), real = window.__client = new SiteClient();
  let free = () => {};
  window.MZLAB_LLM = { client: { needsKey: async () => false, providers: () => real.providers(), stop() { free(); }, close() {},
    send: async (conv, sink) => { __sent.push(JSON.stringify(await real.request(conv)));
      const t = __turns.shift();
      if (!t) return [{ ev: 'text_delta', text: 'Done.' }, { ev: 'stop', reason: 'end' }].forEach(e => sink(e));
      if (t[0] === 'hold') { await new Promise(r => { free = r; }); return; }
      const id = 'c' + __sent.length + 't' + Date.now(); [{ ev: 'tool_call_start', id, name: t[0] }, { ev: 'tool_call_delta', json: JSON.stringify(t[1]) }, { ev: 'tool_call_end', id }, { ev: 'stop', reason: 'tool' }].forEach(e => sink(e)); } } };
}"""
# what the tools answered, read from the last request (the whole conversation is in it)
RESULTS = """() => { const b = JSON.parse(__sent[__sent.length - 1]), body = typeof b.body === 'string' ? JSON.parse(b.body) : b.body || b, last = body.messages.map(m => m.role).lastIndexOf('user');
  const from = body.messages.map((m, i) => (m.role === 'user' && m.content.some(p => p.type === 'text') ? i : -1)).filter(i => i >= 0).pop();
  return body.messages.slice(from, last + 1).flatMap(m => m.content.filter(p => p.type === 'tool_result')).map(p => { const t = typeof p.content === 'string' ? p.content : p.content.map(x => x.text).join(''); return { ok: !p.is_error, bytes: t.length, text: t, v: JSON.parse(t) }; }); }"""

try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        def fresh(hide=True, size=(1400, 1000)):
            c = b.new_context(viewport={"width": size[0], "height": size[1]}); pg = c.new_page(); pg.on("pageerror", lambda e: errs.append(str(e)))
            settings = json.dumps({"on": True, "provider": "anthropic", "model": "claude-sonnet-5-6", "level": "L1", "hideNames": hide})
            pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');localStorage.setItem('mzlab.llm',%s);localStorage.setItem('mzlab.llm.consensus',%s);}catch(_){}"
                               % (json.dumps(settings), json.dumps(json.dumps({"anthropic": {"classes": ["plan", "summary", "names", "peaks"]}}))))
            pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
            stage(pg, FILES); wait_for_js(pg, "E.files.length >= 2 && E.panels.some(p => p._a)", 90000)
            pg.wait_for_selector(TAB, timeout=60000); pg.click(TAB); pg.wait_for_selector("#flx-root", timeout=30000); pg.evaluate("window.FLOW.whenLate")
            pg.wait_for_selector("#flx-assistant", timeout=30000); pg.click("#flx-assistant"); wait_for_js(pg, "!!window.MZLAB_LLM_AGENT")
            return pg
        def say(pg, turns, text="go"):
            pg.evaluate(CLIENT, {"turns": turns})
            if pg.evaluate("S.view") != "flow": pg.click(TAB)
            pg.fill("#flx-llm-input", text); pg.click("#flx-llm button[aria-label='Send message']")
        def ended(pg): wait_for_js(pg, "document.getElementById('flx-llm-stop').hidden", 60000)
        def ask(pg, *turns): say(pg, [list(t) for t in turns]); ended(pg); return pg.evaluate(RESULTS)
        pg = fresh()

        def state_is_short():
            r = ask(pg, ("ui_state", {}), ("ui_run", {"id": "view.data"}))
            assert r[0]["ok"] and r[0]["v"]["view"] == "flow" and r[1]["v"]["state"]["view"] == "data", r
            assert all(x["bytes"] < 1024 for x in r), [x["bytes"] for x in r]
            assert "quillfeather" not in json.dumps(r).lower() and r[0]["v"]["files"]["open"] == 2, r[0]["text"]
            assert r[0]["v"]["panels"] and all(isinstance(x["id"], int) for x in r[0]["v"]["panels"])
            assert "quillfeather" not in " ".join(pg.evaluate("__sent")).lower()
        step("the state is under 1 KB, with the panels and no file name", state_is_short)

        def new_command():
            pg.evaluate("() => { BARRA.commands.push({ id: 'zzprobe', run: () => { window.__ran = (window.__ran || 0) + 1; } }); }")
            r = ask(pg, ("ui_commands", {}), ("ui_run", {"id": "zzprobe"}))
            assert "zzprobe" in r[0]["v"]["ready"] and r[0]["bytes"] < 6000, (r[0]["bytes"], r[0]["text"][:300])
            assert r[1]["ok"] and pg.evaluate("__ran") == 1
            assert pg.locator("#flx-llm-log .flx-llm-card").count() == 0, "a command that can be undone asks nothing"
        step("a command added to the registry is there and runs, without a question", new_command)

        def refusal():
            n = pg.evaluate("E.panels.length")
            r = ask(pg, ("ui_run", {"id": "view.data"}), ("ui_commands", {}), ("ui_run", {"id": "mrm"}), ("ui_run", {"id": "nosuch"}), ("ui_run", {"id": "panel.close", "panel": 999}))[1:]
            assert "mrm" in [i for v in r[0]["v"]["not_now"].values() for i in v], r[0]["text"][:500]
            assert not r[1]["ok"] and "MRM" in r[1]["v"]["params"]["why"], r[1]
            assert [x["v"]["error_key"] for x in r[2:]] == ["err.llm.ui.unknown", "err.llm.ui.panel"]
            assert pg.evaluate("E.panels.length") == n
        step("a command that cannot work gives its reason and does nothing", refusal)

        def panel_actions():
            pid, n = pg.evaluate("[E.panels.find(p => p.type === 'chrom' && p._a).id, E.panels.length]")
            r = ask(pg, ("ui_run", {"id": "view.data"}), ("ui_commands", {"panel": pid}), ("ui_run", {"id": "chrom.specAtRt", "panel": pid, "at": 1.0}))[1:]
            assert r[0]["ok"], r
            assert "panel.smooth" in r[0]["v"]["ready"] and r[0]["bytes"] < 6000, (r[0]["bytes"], r[0]["text"][:400])
            assert r[1]["ok"] and pg.evaluate("E.panels.length") == n + 1, r[1]
            # one command = one step: Undo in the chat takes it back
            pg.click(TAB); pg.locator("#flx-llm .flx-llm-reg li").last.locator("button").click()
            wait_for_js(pg, f"E.panels.length === {n}", 10000)
        step("an action of a panel runs at a point and one Undo in the chat takes it back", panel_actions)

        def undo_all_at_once():
            n = pg.evaluate("E.panels.length"); pg.evaluate("() => { window.__h = HISTORY.stack.v.length; BARRA.commands.push({ id: 'zztwo', run: () => { const p = E.panels.find(q => q.type === 'chrom'); pushFields(p); p.smooth = !p.smooth; COMMANDS.run('spec.display', p, () => { p.dec = 5; p.mk = 3; }); } }); }")
            ask(pg, ("ui_run", {"id": "view.data"}), ("ui_run", {"id": "zztwo"}))
            made = pg.evaluate("HISTORY.stack.v.length - __h"); assert made >= 1 and pg.evaluate("E.panels.length") == n
            pg.evaluate("HISTORY.undo()"); assert pg.evaluate("HISTORY.stack.v.length === __h"), "one undo for the whole command"
        step("a command that records two steps is one undo", undo_all_at_once)

        def confirmation():
            pg.evaluate("() => { window.__opened = 0; BARRA.commands.push({ id: 'zzsend', asks: 'send', run: () => { __opened++; } }); setView('data'); }")
            pg.click(TAB)
            for label, want in (("Deny action", 0), ("Allow action", 1)):
                say(pg, [["ui_run", {"id": "view.data"}], ["ui_run", {"id": "zzsend"}]])
                pg.wait_for_selector(f"#flx-llm button[aria-label='{label}']:visible", timeout=30000).click(); ended(pg)
                assert pg.evaluate("__opened") == want, label
                assert pg.evaluate("S.view") == "data", "the answer brings back the view of before"
                pg.click(TAB)
        step("a command that sends data asks, at the chat, and goes on in the view it was", confirmation)

        def away():
            say(pg, [["ui_run", {"id": "view.data"}], ["hold"]])
            pg.wait_for_selector("#flx-llm-away button[aria-label='Stop assistant']:visible", timeout=30000)
            assert "Go to Data" in pg.inner_text("#flx-llm-away")
            box = pg.locator("#flx-llm-away").bounding_box(); assert box["x"] >= 0 and box["y"] + box["height"] <= 1000, box
            pg.click("#flx-llm-away button[aria-label='Stop assistant']"); ended(pg)
            assert "stopped" in pg.inner_text("#flx-llm-away") and not pg.locator("#flx-llm-away button[aria-label='Stop assistant']").is_visible()
            pg.click("#flx-llm-away button[aria-label='Open chat with assistant']")
            assert pg.evaluate("S.view") == "flow" and not pg.locator("#flx-llm-away").is_visible() and "Stopped." in pg.inner_text("#flx-llm-log")
        step("on another view a line says what it does, stops it and leads back to the chat", away)

        def window_open():
            pg.evaluate("() => { const d = document.createElement('dialog'); d.id = 'zzd'; d.setAttribute('aria-label', 'Probe window'); d.innerHTML = '<button>x</button>'; document.body.append(d); BARRA.commands.push({ id: 'zzopen', run: () => d.showModal() }); }")
            r = ask(pg, ("ui_run", {"id": "zzopen"}), ("ui_run", {"id": "zzprobe"}), ("ui_run", {"id": "window.close"}))
            assert r[0]["v"]["state"]["window"] == "Probe window" and r[1]["v"]["error_key"] == "err.llm.ui.window" and "window" not in r[2]["v"]["state"], [x["text"] for x in r]
        step("with a window open only that window can be closed", window_open)

        def one_question_per_request():
            pg.evaluate("window.__n0 = 0"); say(pg, [["flow_add_step", {"step": "table.pca@1"}], ["flow_add_step", {"step": "table.pca@1"}]])
            pg.wait_for_selector("#flx-llm button[aria-label='Allow action']:visible", timeout=30000)
            card = pg.inner_text("#flx-llm-log .flx-llm-card >> nth=-1"); assert "Add the step table.pca to the plan" in card and "goes on by itself" in card, card
            pg.click("#flx-llm button[aria-label='Allow action']"); ended(pg)
            assert all(x["ok"] for x in pg.evaluate(RESULTS))
        step("two changes of one request ask once", one_question_per_request)
        assert not errs, errs[:3]
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
bad = [s for s in steps if s[1] != "ok"]
for n, r in steps: print(("PASS " if r == "ok" else "FAIL ") + n + ("" if r == "ok" else " :: " + r))
sys.exit(1 if bad else 0)
