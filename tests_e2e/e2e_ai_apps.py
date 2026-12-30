"""The window «Use mzLab in an AI app» of the settings (mzlab/web/ai-apps.js) with a simulated Tauri: one row per app with its state, no connection before a folder is chosen, connect and
disconnect with what to do next, an error in words, focus and names; on the site the button is grey with the reason and nothing is downloaded. The native side has its own tests (`mcp::apps`)."""
# covers: mzlab/web/ai-apps.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
FAKE = """window.MZLAB_DESKTOP = true; window.__calls = []; window.__fail = null;
window.__st = { root: null, apps: [
  { id: 'claude', name: 'Claude Desktop', found: true, connected: null, args: [], last_used: null, problem: '' },
  { id: 'codex', name: 'ChatGPT and Codex', found: true, connected: false, args: [], last_used: null, problem: '' },
  { id: 'lmstudio', name: 'LM Studio', found: false, connected: false, args: [], last_used: null, problem: '' }] };
window.__TAURI__ = { core: { invoke: async (c, a) => {
    if (!c.startsWith('mcp_')) return JSON.stringify({});
    window.__calls.push([c, a || {}]);
    if (c === 'mcp_choose_dir') __st.root = '/data/ai work';
    if (c === 'mcp_connect') { if (__fail) throw __fail; const x = __st.apps.find(q => q.id === a.id); if (x.connected !== null) { x.connected = a.on; x.args = a.on ? ['cli', 'mcp', '--root', __st.root] : []; } }
    return JSON.parse(JSON.stringify(__st)); } }, event: { listen: async () => () => {} } };"""
SET = "try{localStorage.setItem('mzlab.admin','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.set.uip-g-llm','1')}catch(e){}"
r = Run(port=8931, wd="/tmp/wd_ai_apps")
try:
    with sync_playwright() as p:
        r.b = p.chromium.launch()
        def fresh(app, **kw):
            pg = r.b.new_context(viewport={"width": 1280, "height": 900}, **kw).new_page(); pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
            pg.add_init_script(SET + (FAKE if app else "")); pg.goto(f"http://127.0.0.1:{r.port}/"); pg.wait_for_function("window.FEATURES && typeof uipOpen === 'function'", timeout=20000)
            pg.click("#np-set"); pg.wait_for_selector("#uip-aiapps"); return pg
        pg = fresh(True); reqs = []; pg.on("request", lambda q: reqs.append(q.url))
        btn = lambda i: pg.locator(f"#aiapps button[data-app={i}]")
        row = lambda i: pg.locator("#aiapps li", has=pg.locator(f"button[data-app={i}]")).inner_text()
        said = lambda: pg.inner_text("#aiapps [role=status]")
        def opens():
            pg.click("#uip-aiapps"); pg.wait_for_selector("#aiapps[open] li >> nth=2")
            assert "Not connected" in row("codex") and "Not found" in row("lmstudio") and "Extensions" in row("claude")
            assert all(btn(i).is_disabled() for i in ("claude", "codex", "lmstudio")), "no folder, no connection"
            assert "none chosen" in pg.inner_text("#aiapps")
        step("one row per app; nothing connects before a folder is chosen", opens)
        def connects():
            pg.click("#aiapps button:has-text('Choose folder')"); pg.wait_for_function("!document.querySelector('#aiapps button[data-app=codex]').disabled")
            assert "/data/ai work" in pg.inner_text("#aiapps") and btn("lmstudio").is_disabled()
            assert btn("codex").get_attribute("aria-label") == "Connect ChatGPT and Codex"
            btn("codex").click(); pg.wait_for_function("document.querySelector('#aiapps [role=status]').textContent.includes('is connected')")
            assert "open it again" in said() and "Connected, never used" in row("codex") and btn("codex").inner_text() == "Disconnect"
            assert pg.evaluate("document.activeElement.dataset.app") == "codex", "the focus stays on the same app"
            assert pg.evaluate("__calls[__calls.length - 1]") == ["mcp_connect", {"id": "codex", "on": True}]
            btn("codex").click(); pg.wait_for_function("document.querySelector('#aiapps [role=status]').textContent.includes('removed')")
            assert "Not connected" in row("codex")
        step("connect and disconnect say what to do next and keep the focus", connects)
        def claude():
            btn("claude").click(); pg.wait_for_function("document.querySelector('#aiapps [role=status]').textContent.includes('Choose Install')")
            pg.evaluate("__st.apps[0].last_used = 1780000000"); pg.click("#aiapps button:has-text('Choose folder')")
            pg.wait_for_function("document.querySelector('#aiapps ul').textContent.includes('Last used')")
        step("Claude Desktop asks by itself; the last use shows", claude)
        def failure():
            pg.evaluate("window.__fail = { key: 'err.mcp.apps.file', params: { file: '/h/.codex/config.toml', why: 'it is not UTF-8 text' } }")
            btn("codex").click(); pg.wait_for_function("document.querySelector('#aiapps [role=status]').textContent.includes('left as they are')")
            assert "Not connected" in row("codex") and not btn("codex").is_disabled()
        step("an error is said in words and nothing looks connected", failure)
        def closes():
            axe = pg.evaluate("() => [...document.querySelectorAll('#aiapps button')].filter(b => b.getBoundingClientRect().height < 24 || !(b.getAttribute('aria-label') || b.textContent)).length"); assert axe == 0
            pg.keyboard.press("Escape"); pg.wait_for_selector("#aiapps", state="detached")
            assert pg.evaluate("document.activeElement.id") == "uip-aiapps"
        step("Esc closes it and the focus goes back", closes)
        def site():
            s = fresh(False); got = []; s.on("request", lambda q: got.append(q.url)); b = s.locator("#uip-aiapps")
            assert b.get_attribute("aria-disabled") == "true" and "desktop app" in b.get_attribute("title")
            b.click(force=True); frames(s, 3); assert s.locator("#aiapps").count() == 0 and not [u for u in got if "ai-apps" in u]
        step("on the site the button is grey with the reason", site)
        def touch():
            s = fresh(True, has_touch=True, is_mobile=True); s.set_viewport_size({"width": 390, "height": 760}); s.click("#uip-aiapps"); s.wait_for_selector("#aiapps li >> nth=2")
            s.wait_for_function("document.querySelector('#aiapps').getAnimations().every(a => a.playState === 'finished')")      # it opens slightly smaller
            assert s.evaluate("[...document.querySelectorAll('#aiapps button')].every(b => b.offsetHeight >= 44)") and s.evaluate("document.querySelector('#aiapps').getBoundingClientRect().right <= innerWidth")
            s.screenshot(path="/tmp/aiapps_touch.png") if os.environ.get("SHOT") else None
        step("44 px targets on touch, inside a narrow window", touch)
        assert not r.errs, r.errs[:3]
finally:
    pass
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n, "" if s == "ok" else s)
r.close()
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
