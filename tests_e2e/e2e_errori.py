"""One way to show errors: an uncaught error and an unhandled rejection give a short role=alert message with «Copy details»;
the workflow messages use the program dialog, never alert()."""
# covers: mzlab/web/workflow.js, mzlab/web/workflow-files.js, mzlab/web/errori.js
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

r = Run(port=8998, wd="/tmp/wd_errori")
steps = []

try:
    with sync_playwright() as p:
        pg = r.page(p, service_workers="block")      # its cache, full after about 20 s, would serve the script this test keeps from arriving
        native = []
        pg.on("dialog", lambda d: (native.append(d.message), d.dismiss()))
        pg.wait_for_function("window.ERRORI")
        assert pg.locator("#errbox").count() == 0
        pg.evaluate("() => { setTimeout(() => { throw new Error('prova-errore-uno'); }, 0); }")
        pg.wait_for_selector("#errbox[role=alert]")
        txt = pg.inner_text("#errbox")
        assert "Something went wrong" in txt and "Copy details" in txt and "Send report" in txt, txt
        assert "prova-errore-uno" not in txt, "the message stays short: details only in the copy"
        steps.append(("error -> short alert box", "ok"))

        pg.evaluate("() => { window.__clip = ''; Object.defineProperty(navigator, 'clipboard', { value: { writeText: async t => { window.__clip = t; } }, configurable: true }); }")
        pg.evaluate("() => { Promise.reject(new Error('prova-rifiuto-due')); }")
        pg.wait_for_function("document.querySelector('#errbox .errmsg').textContent.includes('(2)')")
        pg.click("#errbox .errcopy")
        pg.wait_for_function("window.__clip")
        clip = pg.evaluate("window.__clip")
        assert "prova-errore-uno" in clip and "prova-rifiuto-due" in clip and "mzLab" in clip, clip
        steps.append(("copy details: version, route and stacks", "ok"))

        # voluntary report: the dialog shows the whole text first, the link is the public bug form, nothing is sent by the page
        sent = []
        pg.on("request", lambda rq: sent.append(rq.url) if "github.com" in rq.url else None)
        pg.click("#errbox .errsend"); pg.wait_for_selector("#errrep[open]")
        wait_for_js(pg, "document.querySelector('#errrep-txt').value.includes('prova-errore-uno')")
        rep = pg.input_value("#errrep-txt")
        assert "mzLab" in rep or "Version" in rep, rep
        assert "Loaded files" not in rep and "Recent actions" not in rep, rep
        pg.fill("#errrep-note", "opening a table")
        wait_for_js(pg, "document.querySelector('#errrep-txt').value.includes('opening a table')")
        href = pg.get_attribute("#errrep .er-open", "href")
        assert href.startswith("https://github.com/mzCommons/mzlab/issues/new?template=bug.yml") and "labels=bug" in href, href
        # «Send» is the one POST, only after the press, with exactly the text shown (no account, same Worker as the settings panel)
        posts = []
        cors = {"access-control-allow-origin": "*", "access-control-allow-headers": "content-type", "access-control-allow-methods": "POST, OPTIONS"}
        def fake(route):
            if route.request.method == "OPTIONS": route.fulfill(status=204, headers=cors); return
            posts.append(route.request.post_data_json); route.fulfill(status=201, content_type="application/json", headers=cors, body='{"number": 91}')
        pg.route("https://mzlab-feedback.*/**", fake)
        assert not posts, "nothing is sent before the press"
        shown = pg.input_value("#errrep-txt")
        pg.click("#errrep .er-send"); wait_for_js(pg, "document.querySelector('#errrep .er-st').textContent.includes('#91')")
        assert len(posts) == 1 and set(posts[0]) == {"kind", "title", "body"} and posts[0]["kind"] == "bug" and posts[0]["body"] == shown and posts[0]["title"].startswith("[Bug] "), posts
        assert pg.is_disabled("#errrep .er-send"), "a sent report cannot be sent twice"
        pg.unroute("https://mzlab-feedback.*/**")
        assert not sent, sent      # the page never talks to github.com itself
        pg.click("#errrep .er-close"); pg.wait_for_selector("#errrep", state="detached", timeout=5000)      # the dialog removes itself on its close event
        steps.append(("send report: text shown first, Send posts only that text, bug form link", "ok"))

        pg.click("#errbox .errx")
        assert pg.locator("#errbox").count() == 0
        steps.append(("close", "ok"))

        # Keyboard dismissal after a nested preview should return to the page control.
        pg.focus("#tb-search")
        pg.evaluate("() => ERRORI.segnala(new Error('keyboard'))")
        pg.press("#errbox .errsend", "Enter")
        pg.wait_for_selector("#errrep[open]")
        pg.keyboard.press("Escape")
        pg.wait_for_selector("#errrep", state="detached")
        pg.keyboard.press("Tab")
        pg.keyboard.press("Tab")
        assert pg.locator("#errbox .errx").evaluate("b => b === document.activeElement")
        pg.keyboard.press("Enter")
        assert pg.locator("#tb-search").evaluate("b => b === document.activeElement")
        steps.append(("keyboard focus after error dismissal", "ok"))

        # a tool whose script does not arrive: its own sentence, no report to send, again after the box was closed; it opens once the connection is back
        gone = lambda route: route.abort()
        pg.context.route("**/static/paletta.js*", gone)
        for n in (1, 2):
            pg.click("#tb-search")
            pg.wait_for_selector("#errbox")
            txt = pg.inner_text("#errbox")
            assert "did not download" in txt and "Copy details" in txt, (n, txt)
            assert "Something went wrong" not in txt and "Send report" not in txt and "paletta" not in txt, (n, txt)
            pg.click("#errbox .errx")
        pg.evaluate("() => { ERRORI.segnala(new TypeError('Importing a module script failed.')); ERRORI.segnala(new Error('prova-errore-tre')); }")
        txt = pg.inner_text("#errbox")
        assert "Something went wrong." in txt and "did not download" in txt and "Send report" in txt, txt
        pg.click("#errbox .errx")
        pg.context.unroute("**/static/paletta.js*", gone)
        pg.click("#tb-search")
        pg.wait_for_selector("#pal-in")
        assert pg.locator("#errbox").count() == 0
        pg.keyboard.press("Escape")
        steps.append(("a part of the program that did not download: said as such, and tried again", "ok"))

        # workflow messages: program dialog, not alert()
        pg.evaluate("() => WORKFLOW.export()")
        pg.wait_for_selector("#askdlg[open]")
        assert "No open files" in pg.inner_text("#asktxt")
        pg.click("#askok")
        pg.evaluate("() => WORKFLOW.applyWorkflow({format: 'x'})")
        pg.wait_for_selector("#askdlg[open]")
        assert "Invalid" in pg.inner_text("#asktxt")
        assert not native, native
        steps.append(("workflow messages in the program dialog", "ok"))

        print("OK: all checks passed")
        for desc, res in steps:
            print(f"  ✓ {desc}: {res}")
finally:
    r.close()
