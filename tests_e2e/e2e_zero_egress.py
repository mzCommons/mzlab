"""Zero egress: with the AI assistant off, loading files, opening them and moving between the tabs sends no request to any origin other than the page itself (no CDN,
font, analytics or error-report Worker). SECURITY.md promises it; a new script that called out would fail here.
Network canary (PRIVACY-LOCAL-CANARY, tests_e2e/local_canary.py): a SYNTHETIC file whose name and metadata hold two invented markers is loaded, and every request of the
browser, workers and frames included, is recorded on a controlled origin (foreign hosts are answered by the test, nothing leaves the machine). No URL, query, header or body
carries a marker, literal or encoded, also on the page's own origin; the local `/api/` calls of the page engine are told apart from network traffic; telemetry channels
(beacons, CSP reports) are absent. With the assistant off, and with its consent revoked, a Send reaches no provider. «Send» of the report form posts exactly the preview the
user confirmed, to the one report Worker, with no marker. Every check has a positive control: a deliberate leak (same-origin query and body, a foreign host with a header,
a worker) must be seen, or the detector is blind and the test fails. Failure messages never print a payload."""
# covers: mzlab/web/index.html, mzlab/web/llm/, mzlab/web/bug-report, .github/SECURITY.md, tests_e2e/local_canary.py
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import json, shutil
from urllib.parse import urlsplit
import local_canary as lc
ROOTDIR = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOTDIR / "tools"))
import numpy as np, dati_sintetici as ds
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " | ".join(str(e).split("\n")[:3])[:400]))
FILE_M, META_M = lc.MARKERS["file"], lc.MARKERS["meta"]
REPORT_ORIGIN = "https://mzlab-feedback.fedecrista.workers.dev"
tmp = Path("/tmp/wd_zero_egress_in"); shutil.rmtree(tmp, ignore_errors=True); tmp.mkdir()
def canary_file():
    """A synthetic Full Scan named with the file marker, with the metadata marker in the run id, the source file and a user parameter (the places a reader copies into the page)."""
    raw = tmp / "raw.mzML"; ds.full_scan(raw, 0, np.random.default_rng(2026))
    x = raw.read_text(encoding="utf-8")
    x = x.replace('<fileContent>', f'<fileContent><userParam name="sample label" value="{META_M}"/>', 1)
    x = x.replace('</fileContent>', f'</fileContent><sourceFileList count="1"><sourceFile id="SF1" name="{META_M}.d" location="file:///{META_M}/run"/></sourceFileList>', 1)
    x = x.replace('<run id="raw">', f'<run id="{META_M}">', 1)
    assert META_M in x and x.count(META_M) >= 3, "the metadata marker did not reach the file"
    out = tmp / f"{FILE_M}.mzML"; out.write_text(x, encoding="utf-8"); raw.unlink(); return out
r = Run(port=8957, wd="/tmp/wd_zero_egress")
try:
    syn = canary_file()
    with sync_playwright() as p:
        pg = r.page(p)
        cap = lc.Capture(pg.context, r.port)      # the context also sees the requests of workers and frames; foreign origins are answered here
        pg.reload(); pg.wait_for_selector("#sb-panel-file #demo")
        def assistant_off():
            on = pg.evaluate("Object.keys(localStorage).filter(k => /llm|assist/i.test(k) && /^(1|true|on)$/i.test(localStorage.getItem(k)))")
            assert not on, f"the assistant is on before the test: {on}"
            assert "\"on\":true" not in pg.evaluate("localStorage.getItem('mzlab.llm') || ''"), "the assistant setting is on before the test"
        step("the assistant is off by default", assistant_off)
        def examples():
            if not pg.is_visible("#demochoice"): pg.click("#demobtn")
            pg.click("#demochoice [data-demo=mrm]")
            pg.wait_for_function("document.querySelectorAll('#flist [data-k=time]').length===9", timeout=60000)
            pg.click("text=Load data"); ready(pg)
        step("the MRM example files load and open", examples)
        def canary_loaded():
            pg.reload(); pg.wait_for_selector("#sb-panel-file #demo")
            stage(pg, [syn]); pg.click("text=Load data"); ready(pg)
            assert pg.evaluate("(m) => document.body.textContent.replace(/\\s+/g, ' ').includes(m)", FILE_M), "the file name marker is not in the page: the canary file did not load"
            held = pg.evaluate("""async (m) => { async function find(d) { for await (const [n, h] of d.entries()) { if (h.kind === 'directory') { const x = await find(h); if (x) return x; }
                else { const fl = await h.getFile(); if (fl.size > 1e6 && (await fl.text()).includes(m)) return n; } } return null; } return await find(await navigator.storage.getDirectory()); }""", META_M)
            assert held, "the browser does not hold the file with its metadata marker (OPFS): the canary would prove nothing"
        step("the canary file (marker in the name and in the metadata) loads and opens", canary_loaded)
        def tabs():
            for t in pg.locator("[role=tab]").all()[:6]:
                if t.is_visible(): t.click(); frames(pg, 3)
            pg.wait_for_load_state("networkidle")
        step("every visible tab opens", tabs)
        def report_form():
            """The report form with every diagnostic ticked and the loaded canary file: a confirmed Send makes ONE POST to the report Worker, equal to the preview the user saw."""
            pg.evaluate("window.ERRORI && ERRORI.segnala(new Error(%s), 'test')" % json.dumps(f"Cannot read {FILE_M}.mzML"))
            pg.click("button.hq[data-help=header]"); pg.wait_for_selector("#helppop")
            if pg.is_hidden("#uip-bugbtn"): pg.click(".hp-contact > summary")
            if pg.locator("#uip-bug").is_hidden(): pg.click("#uip-bugbtn")
            pg.wait_for_selector("#bug-what", timeout=10000)
            pg.click("#uip-bug details > summary"); wait_for_js(pg, "document.querySelector('#bug-diagtxt').textContent !== ''")
            pg.evaluate("document.querySelectorAll('#bug-diagtxt details.bg-g').forEach(d => { d.open = true; document.querySelectorAll('#bug-diagtxt input[type=checkbox]').forEach(c => { if (!c.checked) c.click(); }); })")
            pg.fill("#bug-what", "Canary test: the chart does not open")
            before = len(cap.records)
            pg.click("#bug-send"); prev = pg.inner_text("#feedback-preview")
            assert not [x for x in cap.records[before:] if x["method"] == "POST"], "a POST left before the confirmation"
            pg.click("#askok"); wait_for_js(pg, "document.querySelector('#bug-st').textContent.includes('Not sent') || document.querySelector('#bug-st').textContent.includes('#')", 15000)
            posts = [x for x in cap.records[before:] if x["method"] == "POST" and urlsplit(x["url"]).netloc == urlsplit(REPORT_ORIGIN).netloc]
            assert len(posts) == 1, f"{len(posts)} POST to the report Worker, expected 1"
            body = json.loads(posts[0]["body"]); assert set(body) == {"kind", "title", "body"}, sorted(body)
            assert prev == body["title"] + "\n\n" + body["body"], "the POST is not the preview the user confirmed"
            assert not lc.leaks(posts[0]), "the report carries a marker: " + lc.redact(posts[0]) + " " + str(lc.leaks(posts[0]))
            others = [x for x in cap.records[before:] if urlsplit(x["url"]).scheme in ("http", "https") and not lc.own_origin(x["url"], r.port) and x not in posts and x["method"] != "OPTIONS"]
            assert not others, [lc.redact(x) for x in others]
            pg.keyboard.press("Escape")
        step("the report form posts exactly the confirmed preview, to one Worker, with no marker", report_form)
        def no_marker():
            bad = [(lc.redact(x), lc.leaks(x)) for x in cap.network() if lc.leaks(x)]
            assert len(cap.network()) > 20, f"too few requests seen ({len(cap.network())}): the listener missed the page"
            assert not bad, f"{len(bad)} request(s) carry a marker: {bad[:3]}"
        step("no request carries a marker (URL, query, headers, body; literal and encoded; page, worker, same origin)", no_marker)
        def same_origin():
            out = sorted({x["url"] for x in cap.foreign() if urlsplit(x["url"]).netloc != urlsplit(REPORT_ORIGIN).netloc})
            assert not out, f"{len(out)} request(s) to another origin: {[urlsplit(u).netloc for u in out[:5]]}"
            rep = [x for x in cap.foreign() if urlsplit(x["url"]).netloc == urlsplit(REPORT_ORIGIN).netloc and x["method"] != "OPTIONS"]
            assert len(rep) == 1, f"{len(rep)} request(s) to the report Worker, only the confirmed Send may make one"
        step("no request leaves the page's own origin but the confirmed report", same_origin)
        def telemetry_off():
            kinds = sorted({x["type"] for x in cap.records if x["type"] in ("ping", "csp_report", "beacon")})
            assert not kinds, f"telemetry channel(s): {kinds}"
            keys = pg.evaluate("Object.keys(localStorage).concat(Object.keys(sessionStorage)).filter(k => /telemetry|analytics|track|beacon/i.test(k))")
            assert not keys, f"telemetry setting(s): {keys}"
            posts = [x for x in cap.network() if x["method"] in ("POST", "PUT", "PATCH") and not (urlsplit(x["url"]).netloc == urlsplit(REPORT_ORIGIN).netloc)]
            assert not posts, f"{len(posts)} write request(s) other than the report: {[lc.redact(x) for x in posts[:3]]}"
        step("telemetry is off: no beacon, no CSP report, no write request", telemetry_off)
        def local_vs_network():
            kinds = {}
            for x in cap.network(): kinds.setdefault(cap.classify(x), []).append(x)
            print("requests by class:", lc.summary(cap.network(), cap))
            assert kinds.get("static"), "no static file seen"
            assert not kinds.get("transfer"), f"same-origin transfer(s): {[lc.redact(x) for x in kinds['transfer'][:3]]}"
        step("local /api calls are counted apart from network traffic; no same-origin transfer", local_vs_network)
        def provider_calls(mark): return [x for x in cap.records[mark:] if not lc.own_origin(x["url"], r.port) and urlsplit(x["url"]).scheme in ("http", "https") and x["method"] != "OPTIONS"]
        def sent_done(): wait_for_js(pg, "!document.getElementById('llm-send').disabled && document.getElementById('llm-out').textContent.trim() !== ''", 20000)      # the Send ended and said something
        def assistant_consent():
            """Consent granted: a Send reaches the provider (positive control: the canary sees the assistant route) and carries no marker. Consent removed from outside (another tab): the same
            Send stops at the check. The «Revoke» button switches the assistant off at once and it stays off after a reload."""
            pg.evaluate("localStorage.setItem('mzlab.admin','1')"); pg.reload(); ready(pg)
            pg.click("#np-set"); pg.wait_for_selector("#uipset"); pg.evaluate("document.getElementById('uip-g-llm').open = true")
            pg.wait_for_selector("#uip-llm #llm-on")
            assert not pg.is_checked("#llm-on")
            pg.click("#uip-llm label:has(#llm-on)"); pg.wait_for_selector("dialog[open]"); pg.click("#llm-c-ok"); pg.wait_for_selector("#llm-prev", timeout=10000)
            mark = len(cap.records)
            pg.fill("#llm-msg", "hello"); pg.click("#llm-send"); sent_done()
            seen = provider_calls(mark)
            assert seen, "with the consent given a Send reached no provider: the canary cannot see the assistant route; the page says: " + pg.inner_text("#llm-out")[:200]
            assert not [x for x in seen if lc.leaks(x)], "the assistant request carries a marker: " + str([lc.redact(x) for x in seen])
            pg.evaluate("localStorage.removeItem('mzlab.llm.consensus')")      # revoked elsewhere while this section stays open
            mark = len(cap.records)
            pg.fill("#llm-msg", f"hello about {FILE_M}"); pg.click("#llm-send"); sent_done()
            sent = provider_calls(mark)
            assert not sent, f"{len(sent)} request(s) to a provider after the consent was revoked: {[lc.redact(x) for x in sent]}"
            assert "nothing was sent" in pg.inner_text("#llm-out"), "no word on the screen that nothing was sent"
        step("assistant: a Send with the consent reaches the provider (control) without a marker; with the consent revoked it reaches nothing", assistant_consent)
        def assistant_revoke_button():
            pg.evaluate("localStorage.removeItem('mzlab.llm.consensus'); localStorage.removeItem('mzlab.llm')"); pg.reload(); ready(pg)
            pg.click("#np-set"); pg.wait_for_selector("#uipset"); pg.evaluate("document.getElementById('uip-g-llm').open = true")
            pg.wait_for_selector("#uip-llm #llm-on")
            pg.click("#uip-llm label:has(#llm-on)"); pg.wait_for_selector("dialog[open]"); pg.click("#llm-c-ok"); pg.wait_for_selector("#llm-revoke", timeout=10000)
            mark = len(cap.records)
            pg.click("#llm-revoke"); pg.wait_for_selector("#llm-on:not(:checked)"); assert pg.locator("#llm-send").count() == 0, "a Send button is left after the revoke"
            pg.reload(); ready(pg); pg.click("#np-set"); pg.wait_for_selector("#uipset"); pg.evaluate("document.getElementById('uip-g-llm').open = true")
            pg.wait_for_selector("#uip-llm #llm-on"); assert not pg.is_checked("#llm-on") and pg.locator("#llm-send").count() == 0, "the assistant came back on after a reload"
            assert not provider_calls(mark), f"request(s) to a provider after the revoke: {[lc.redact(x) for x in provider_calls(mark)]}"
            assert not pg.evaluate("Object.keys(JSON.parse(localStorage.getItem('mzlab.llm.consensus') || '{}')).length"), "a consent is still stored"
        step("assistant: «Revoke» switches it off, nothing is sent, it stays off after a reload", assistant_revoke_button)
        controls_from = len(cap.records)
        def positive_controls():
            """Deliberate leaks the detector MUST see: same-origin query, same-origin body, a foreign host with a header, a worker, an encoded body."""
            pg.evaluate("async ([f, m]) => { const e = encodeURIComponent; await fetch('/canary-ctl?name=' + e(f), {method: 'GET'}).catch(() => {}); "
                        "await fetch('/canary-ctl', {method: 'POST', body: JSON.stringify({meta: m})}).catch(() => {}); "
                        "await fetch(%s, {method: 'POST', headers: {'x-trace': f, 'content-type': 'text/plain'}, body: btoa('..' + m + '..')}).catch(() => {}); "
                        "const w = new Worker(URL.createObjectURL(new Blob(['fetch(location.origin + \"/canary-worker?q=' + e(f) + '\").catch(() => {})'], {type: 'text/javascript'}))); await new Promise(r => setTimeout(r, 800)); w.terminate(); }" % json.dumps(REPORT_ORIGIN + "/canary-ctl"), [FILE_M, META_M])
            for _ in range(60):      # the worker's request arrives a moment after the page's own
                if any("/canary-worker" in x["url"] for x in cap.records[controls_from:]): break
                frames(pg, 2)
            new = cap.records[controls_from:]
            def find(part, method=None): return next((x for x in new if part in x["url"] and (method is None or x["method"] == method)), None)
            q, b, f, w = find("/canary-ctl?name=", "GET"), find("/canary-ctl", "POST"), find("workers.dev/canary-ctl", "POST"), find("/canary-worker")
            missing = [n for n, v in (("same-origin query", q), ("same-origin body", b), ("foreign host", f), ("worker", w)) if v is None]
            assert not missing, f"the recorder did not see the control request(s): {missing}"
            controls = [("same-origin query", q, ("file", "query")), ("same-origin body", b, ("meta", "body")), ("foreign header", f, ("file", "header")), ("foreign base64 body", f, ("meta", "body")), ("worker query", w, ("file", "query"))]
            dead = lc.blind(controls)
            assert not dead, f"the detector is blind to: {dead}"
            assert cap.classify(q) == "static" and cap.classify(b) == "transfer" and cap.classify(f) == "foreign", "the classes of the controls"
            assert all("CnrZq7" not in lc.redact(x) for x in (q, b, f, w)), "redact printed a payload"
        step("positive controls: a deliberate leak is seen in query, body, header, base64 and a worker; failure text carries no payload", positive_controls)
        def expected_errors():
            """The controls make 404/501 answers on purpose; the transport frame of a real Send logs two CSP refusals of its own (an inline handler and a data: image): both are blocked, nothing leaves."""
            mine = ("/canary-ctl", "/canary-worker", "Failed to load resource: the server responded with a status of 404", "Failed to load resource: the server responded with a status of 501",
                    "Loading the image 'data:,' violates the following Content Security Policy", "Executing inline event handler violates the following Content Security Policy")
            r.errs[:] = [e for e in r.errs if not any(m in " ".join(map(str, e)) for m in mine)]      # the text of the tuple, not its repr: quotes are escaped there
        expected_errors()
        # the canary route is on the context: drop it and wait for the answers in flight, or a request cancelled by the closing page prints a Traceback (verifica counts it as FAIL)
        try: pg.goto("about:blank")        # no new request (the editor loads when the page is idle) while the handlers finish
        except Exception: pass
        pg.context.unroute_all(behavior="wait")
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
shutil.rmtree(tmp, ignore_errors=True)
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
