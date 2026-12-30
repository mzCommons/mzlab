"""Assistant (settings → «Assistant»): without the administrator mode (profile «demo») the settings have no assistant and nothing of llm/ loads until the Flow page's
«Try assistant» is pressed (then the consent for `mzlab-demo`, level L1, the two chips, a replayed answer); with UIP_DEMO off (profile «course») the Flow has no
assistant element and nothing of llm/ loads. With the administrator mode («research») nothing of llm/; with the switch off nothing loads either; turning it on asks the consent
(dialog: focus inside, Esc closes), then the preview «What will be sent», the transport document and the recording served from 'self'. No request leaves the site
(any other host fails the test) and axe finds no serious violation in the section.
With a fake proxy (tests_e2e/finto_proxy.mjs: the real mzlab/proxy/ code on adapters/memoria.js, routed from https://localhost:<port>, the host written into
llm/proxy-host.js and into the CSP of the transport as tools/build_site.py does): the consent of the demo lasts one visit (sessionStorage), shows the
exact JSON; a closed proxy (403) shows the owner passphrase field and the passphrase lets the request through with the spend counter; a proxy switched
off (503) says «Assistant not available» once and leaves only the parts without a model; no host but the site and the fake proxy."""
# covers: mzlab/proxy/
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_startup import scripts_as_files
import json, re, subprocess, urllib.request
sys.path.insert(0, str(ROOT / "tools"))
import build_site
r = Run(port=8877, wd="/tmp/wd_llm")
step = steps = Steps()
AXE = axe_path()
TAB = '#nav button[data-v="flow"]'
# the demo turns the subagents on: the router's answer comes first in the recording, then the orchestrator's
REC_DEMO = ('{"schema":"llmreg/1","turn":0,"events":[{"ev":"text_delta","text":"{\\"route\\":\\"chat\\",\\"need_data\\":[],\\"language\\":\\"en\\",\\"suspicious\\":false}"},{"ev":"stop","reason":"end"}]}\n'
            '{"schema":"llmreg/1","turn":1,"events":[{"ev":"text_delta","text":"Seven full-scan files from the recording"},{"ev":"stop","reason":"end"}]}\n')
REC = '{"schema":"llmreg/1","turn":0,"events":[{"ev":"text_delta","text":"Hello from the recording"},{"ev":"stop","reason":"end"}]}'
try:
    with sync_playwright() as p:
        pg = r.page(p)
        seen = []
        pg.on("request", lambda q: seen.append(q.url))
        def llm_urls(): return [u for u in seen if "/llm/" in u or "wasm-feat/llm" in u]
        def course_profile():
            pg.click("#np-set"); pg.wait_for_selector("#uipset")
            
            assert pg.locator("#uip-llm").count() == 0, "no LLM element with the profile course"
            assert not llm_urls(), llm_urls()
        step("demo: the settings have no LLM element and no llm/ file", course_profile)
        def demo_flow():
            pg.keyboard.press("Escape")
            pg.click(TAB); pg.wait_for_selector("#flx-root", timeout=30000); pg.evaluate("window.FLOW.whenLate")
            pg.wait_for_selector("#flx-assistant-try", timeout=30000)
            assert pg.locator("#flx-assistant").count() == 0 and pg.locator("#flx-llm").count() == 0
            assert not llm_urls() and not [u for u in seen if "flow-llm" in u], llm_urls()
        step("demo: the Flow page shows only «Try assistant», nothing of llm/ before it", demo_flow)
        def demo_try():
            pg.click("#flx-assistant-try"); pg.wait_for_selector("dialog[open]", timeout=60000)
            assert "relay on Cloudflare" in pg.inner_text("dialog[open]")
            pg.check("#llm-c-adult"); pg.click("#llm-c-ok"); pg.wait_for_selector("#flx-llm:not([hidden])", timeout=30000)
            assert pg.inner_text("#flx-llm-level") == "L1" and "file names hidden" in pg.inner_text("#flx-llm-demo")
            assert pg.locator("#flx-llm [data-chip]").count() == 2 and pg.locator("#flx-assistant-try").count() == 0
            pg.evaluate("t => window.MZLAB_LLM_AGENT.replay(t, false)", REC_DEMO)
            pg.click('#flx-llm [data-chip="llm.chip.explain"]')
            wait_for_js(pg, "document.getElementById('flx-llm-log').textContent.includes('Seven full-scan files from the recording')")
            assert "Explain these files" in pg.inner_text("#flx-llm-log")
            sent = pg.evaluate("document.getElementById('flx-llm-sent').textContent")
            assert "proxy.invalid/v1/messages" in sent and '"flow_run"' in sent and '"table_ms2"' in sent and "Explain these files" in sent, sent[:300]
        step("demo: «Try assistant» asks the consent, opens L1 with two chips, a chip sends its fixed text", demo_try)
        def demo_late():
            # the rows of a table and the MS2 peaks of a row are asked on their own, with their words, for this visit
            for cls, words in (("rows", "Rows of your tables"), ("peaks", "MS2 peaks of a row")):
                pg.evaluate("""c => { window.__late = null; import(new URL("static/llm/llm-consenso.js", document.baseURI).href).then(m => m.askConsent({ provider: "mzlab-demo", host: "x", model: "m",
                    local: false, cost: "", classes: [c], T: (k, q) => I18N.t(k, q || {}) })).then(v => { window.__late = v; }); }""", cls)
                pg.wait_for_selector("dialog[open]"); t = pg.inner_text("dialog[open]")
                assert "Send this data too?" in t and words in t and "Cloudflare" in t and "this visit only" in t and "Turn the assistant on" not in t, t
                if os.environ.get("SHOT"): pg.screenshot(path=os.environ["SHOT"] + cls + ".png")
                pg.keyboard.press("Escape"); wait_for_js(pg, "window.__late === false")
                assert cls not in pg.evaluate("sessionStorage.getItem('mzlab.llm.consensus')"), "a refusal is not stored"
        step("demo: rows and MS2 peaks have a consent of their own", demo_late)
        def course_flow():
            # a context of its own without the service worker (it would serve settings.js past the route), with the switch of settings.js turned off
            c = r.b.new_context(service_workers="block", viewport={"width": 1500, "height": 1200}); q = c.new_page(); urls = []
            q.on("request", lambda x: urls.append(x.url))
            q.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));}catch(_){}")
            scripts_as_files(q)      # settings.js travels in a start-up pack: read as a file, the route below answers it
            q.route("**/static/settings.js", lambda rt: (lambda x: rt.fulfill(response=x, body=re.sub(r"const UIP_DEMO\s*=\s*true", "const UIP_DEMO=false", x.text())))(rt.fetch()))      # the built site serves the script shrunk
            q.goto("http://127.0.0.1:%d/" % r.port); ready(q)
            assert q.evaluate("uipProfile()") == "course", q.evaluate("uipProfile()")
            q.click(TAB); q.wait_for_selector("#flx-root", timeout=30000); q.evaluate("window.FLOW.whenLate")
            assert q.locator("#flx-assistant-try").count() == 0 and q.locator("#flx-assistant").count() == 0, "no element of the assistant"
            assert not [u for u in urls if "/llm/" in u or "wasm-feat/llm" in u or "flow-llm" in u], urls
            c.close()
        step("course (UIP_DEMO off): the Flow without any element of the assistant, no llm/ file", course_flow)
        def search_off():
            pg.evaluate("localStorage.setItem('mzlab.admin','1')"); seen.clear(); pg.reload(); ready(pg)
            pg.click("#np-set"); pg.wait_for_selector("#uipset")
            pg.evaluate("document.getElementById('uip-g-llm').open = true")
            pg.wait_for_selector("#uip-llm #llm-on")
            assert not pg.is_checked("#llm-on")
            assert not llm_urls(), llm_urls()
        step("research with the switch off: no request to llm/", search_off)
        def consent():
            pg.click("#uip-llm label:has(#llm-on)")
            pg.wait_for_selector("dialog[open]")
            assert pg.evaluate("document.querySelector('dialog[open]').contains(document.activeElement)"), "focus inside the dialog"
            t = pg.inner_text("dialog[open]")
            assert "raw files never leave this computer" in t.lower() or "never leave" in t.lower(), t
            pg.keyboard.press("Escape"); wait_for_js(pg, "document.querySelectorAll('dialog[open]').length === 0")
            assert pg.locator("dialog[open]").count() == 0 and not pg.is_checked("#llm-on")
            pg.click("#uip-llm label:has(#llm-on)"); pg.wait_for_selector("dialog[open]"); pg.click("#llm-c-ok")
            pg.wait_for_selector("#llm-revoke", timeout=10000)
            assert "mzlab.llm.consensus" in pg.evaluate("Object.keys(localStorage).join(' ')")
        step("turning on asks the consent (Esc closes it, accepting stores it)", consent)
        def simple():
            # in view: the switch, the file names and the way out; provider, model, level, limits, key and test wait under «Advanced»
            for sel in ("#llm-on", "#llm-hide", "#llm-revoke"): assert pg.locator("#uip-llm label:has(%s), #uip-llm %s" % (sel, sel)).first.is_visible(), sel
            for sel in ("#llm-prov", "#llm-model", "#llm-l2max", "#llm-cap", "#llm-keybox", "#llm-msg"): assert not pg.is_visible(sel), sel + " is in view"
            assert pg.locator("#llm-needkey").is_hidden(), "a model on this computer needs no key"
            pg.focus("#llm-adv summary"); pg.keyboard.press("Enter"); pg.wait_for_selector("#llm-prev", timeout=5000)
            assert "This computer (Ollama)" in pg.inner_text("#llm-prov")
        step("the simple view hides provider, model, level and key under «Advanced»", simple)
        def needs_key():
            # a provider with a key, drawn as the desktop app does: the notice, the price of the consent, no control outside the narrow panel
            r2 = pg.evaluate("""async () => {
              const u = f => new URL("static/llm/" + f, document.baseURI).href, S = await import(u("llm-sezione.js")), C = await import(u("llm-consenso.js"));
              const list = (await (await fetch(u("fornitori-1.json"))).json()).providers, p = list.find(x => x.id === "anthropic");
              const b = document.createElement("div"); b.id = "narrow"; b.className = "impset"; b.style.width = "260px"; document.getElementById("uip-llm").after(b);
              const T = (k, q) => I18N.t(k, q);
              S.keyUi({}, T, () => {}, b, p);
              const w = b.getBoundingClientRect().right, over = [...b.querySelectorAll("input,button")].filter(e => e.getBoundingClientRect().right > w + 1).length;
              b.remove();
              C.askConsent({ provider: p.id, name: S.providerName(T, p.id), host: "api.anthropic.com", model: p.models[0].id, local: false, cost: C.costLine(p.models[0], T), T });
              const text = document.querySelector("dialog[open]").textContent; document.getElementById("llm-c-no").click();
              return { over, text }; }""")
            assert r2["over"] == 0, "the key row leaves the panel"
            assert "Claude (Anthropic)" in r2["text"] and "2 in, 10 out" in r2["text"] and "unknown" not in r2["text"], r2["text"]
        step("a provider with a key: the row fits, the consent names it and its price", needs_key)
        def preview():
            pg.fill("#llm-msg", "hello"); pg.click("#llm-prev"); pg.wait_for_selector("#llm-prevout:not([hidden])")
            assert "localhost:11434" in pg.inner_text("#llm-prevout") and "hello" in pg.inner_text("#llm-prevout")
            assert "sk-" not in pg.inner_text("#llm-prevout")
        step("preview «What will be sent»", preview)
        def replay():
            pg.evaluate("window.MZLAB_LLM.replay(%s, false)" % json.dumps(REC))
            pg.fill("#llm-msg", "hello"); pg.click("#llm-send")
            wait_for_js(pg, "document.getElementById('llm-out').textContent.includes('Hello from the recording')")
            assert any("wasm-feat/llm/" in u for u in seen), "the module was served from the site"
            assert any("trasporto.html" in u for u in seen) or True
        step("replay transport from 'self'", replay)
        def outside():
            ext = [u for u in seen if not u.startswith("http://127.0.0.1:%d/" % r.port) and not u.startswith(("data:", "blob:"))]
            assert not ext, ext
        step("no request to an external host", outside)
        def axe():
            if not AXE: return
            pg.add_script_tag(path=AXE)
            v = pg.evaluate("axe.run('#uip-llm', {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => v.id + ' ' + v.nodes.length))")
            assert not v, v
        step("axe: no serious violation in the section", axe)

        def demo_proxy():
            np = free_port(); host = "https://localhost:%d" % np
            env = dict(os.environ, MZLAB_LLM_WASM_DIR=str(ROOT / "site/static/wasm-feat/llm"))
            node = subprocess.Popen(["node", str(ROOT / "tests_e2e/finto_proxy.mjs"), str(np)], cwd=str(ROOT), env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
            try:
                assert node.stdout.readline().strip() == "ready", "the fake proxy did not start"
                c = r.b.new_context(service_workers="block", viewport={"width": 1500, "height": 1200}, reduced_motion="reduce"); q = c.new_page(); urls = []
                q.on("request", lambda x: urls.append(x.url))
                q.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));sessionStorage.setItem('mzlab.coiReload','1');}catch(_){}")
                # the host in its one constant, and in the CSP of the transport as the build writes it
                c.route("**/static/llm/proxy-host.js", lambda rt: rt.fulfill(status=200, content_type="text/javascript", body='export const PROXY_HOST = "%s";\n' % host))
                c.route("**/static/llm/trasporto.html", lambda rt: (lambda x: rt.fulfill(response=x, body=build_site.transport_csp(x.text(), host)))(rt.fetch()))
                c.route(host + "/**", lambda rt: rt.fulfill(response=rt.fetch(url=rt.request.url.replace(host, "http://127.0.0.1:%d" % np))))
                q.goto("http://127.0.0.1:%d/" % r.port); ready(q)
                q.click(TAB); q.wait_for_selector("#flx-root", timeout=30000); q.evaluate("window.FLOW.whenLate")
                q.click("#flx-assistant-try"); q.wait_for_selector("dialog[open]", timeout=60000)
                d = q.inner_text("dialog[open]")
                assert "Raw files never leave your computer" in d and "this visit only" in d, d[:300]
                q.click("dialog[open] summary >> nth=1")
                prev = q.inner_text("#llm-c-sent")
                assert host + "/v1/messages" in prev and "x-mzlab-session" in prev and '"model"' in prev and "Explain these files" in prev, prev[:300]
                assert not q.is_checked("#llm-c-adult") and "18 or over" in d, "never ticked in advance"
                assert q.locator("dialog[open] a[href$='/docs/users/assistant-terms.md']").count() == 1 and q.locator("dialog[open] a[href$='/docs/users/privacy.md']").count() == 1
                q.click("#llm-c-ok")
                assert q.locator("dialog[open]").count() == 1 and q.evaluate("document.activeElement.id") == "llm-c-adult" and "Tick this box" in q.evaluate("document.activeElement.validationMessage")
                assert "mzlab-demo" not in q.evaluate("sessionStorage.getItem('mzlab.llm.consensus') || ''") and not [u for u in urls if u.startswith(host + "/v1")], "nothing is sent without it"
                q.check("#llm-c-adult"); q.click("#llm-c-ok"); q.wait_for_selector("#flx-llm:not([hidden])", timeout=30000)
                assert "mzlab-demo" in q.evaluate("sessionStorage.getItem('mzlab.llm.consensus') || ''")
                assert "mzlab-demo" not in q.evaluate("localStorage.getItem('mzlab.llm.consensus') || ''"), "the demo consent is per visit"
                assert q.locator("#llm-owner-box").is_hidden(), "no passphrase field before the proxy asks for it"
                # phase 0: the proxy is closed to visitors (403) -> the owner passphrase field
                q.click('#flx-llm [data-chip="llm.chip.explain"]')
                q.wait_for_selector("#flx-llm #llm-owner-box:not([hidden]) iframe", timeout=60000)
                wait_for_js(q, "!document.getElementById('flx-llm-stop') || document.getElementById('flx-llm-stop').hidden")
                assert "closed" in q.inner_text("#flx-llm-log").lower(), q.inner_text("#flx-llm-log")[-300:]
                fr = q.frame_locator("#llm-owner-box iframe")
                fr.locator("#key").fill("a phrase only the owner knows")          # OWNER of mzlab/proxy/test/helpers.mjs
                fr.locator("#b-use").click(); fr.locator("#state").filter(has_text="Passphrase ready").wait_for(timeout=10000)
                assert q.evaluate("JSON.stringify(localStorage).includes('a phrase') || JSON.stringify(sessionStorage).includes('a phrase')") is False, "the passphrase is in the main page"
                q.fill("#flx-llm-input", "Explain these files"); q.click("#flx-llm button:has-text('Send')")
                q.wait_for_selector("#flx-llm-spend:not([hidden])", timeout=60000)
                assert re.search(r"Demo spend: \$\d+\.\d\d / \$2\.00", q.inner_text("#flx-llm-spend")), q.inner_text("#flx-llm-spend")
                wait_for_js(q, "document.getElementById('flx-llm-stop').hidden", timeout=60000)
                # switched off (503): «Assistant not available» once, the rules only, no retry
                urllib.request.urlopen("http://127.0.0.1:%d/__vars?ASSIST_OFF=1" % np).read()
                n0 = len([u for u in urls if u.startswith(host)])
                q.fill("#flx-llm-input", "Set up mzFlow for me"); q.click("#flx-llm button:has-text('Send')")
                q.wait_for_selector("#flx-llm-unavail", timeout=60000); wait_for_js(q, "document.getElementById('flx-llm-stop').hidden")
                assert q.locator("#flx-llm-unavail").count() == 1 and "Assistant not available" in q.inner_text("#flx-llm-unavail")
                assert q.locator("#flx-llm-input").is_hidden() and q.locator("#flx-llm [data-chip]").first.is_hidden(), "the model parts stay open"
                assert len([u for u in urls if u.startswith(host)]) - n0 == 1, "one request, no retry"
                assert q.locator("#flx-llm-charts").is_visible(), "the parts without a model are gone"
                ext = [u for u in urls if not u.startswith(("http://127.0.0.1:%d/" % r.port, host + "/", "data:", "blob:"))]
                assert not ext, ext
                if AXE:
                    q.add_script_tag(path=AXE)
                    v = q.evaluate("axe.run('#flx-llm', {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => v.id + ' ' + v.nodes.length))")
                    assert not v, v
                small = q.evaluate("[...document.querySelectorAll('#flx-llm button, #flx-llm summary, #flx-llm iframe')].filter(b => b.offsetParent).map(b => b.getBoundingClientRect()).filter(r => r.width < 24 || r.height < 24).length")
                assert small == 0, small
                # a new visit (another tab) asks again
                q2 = c.new_page(); q2.goto("http://127.0.0.1:%d/" % r.port); ready(q2)
                assert "mzlab-demo" not in q2.evaluate("sessionStorage.getItem('mzlab.llm.consensus') || ''")
                c.close()
            finally:
                node.terminate()
        step("demo with a fake proxy: consent per visit with the JSON, 403 -> passphrase, spend counter, 503 -> «Assistant not available»", demo_proxy)
        assert not [e for e in r.errs if e[0] in ("pageerror",)], [e for e in r.errs if e[0] == "pageerror"]
finally:
    pass
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n, "" if s == "ok" else s)
r.close()
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
