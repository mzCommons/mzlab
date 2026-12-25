"""«Report a bug» and «Suggest an improvement» (two groups of the About panel, bug-report.js): one field, no header button, the two modes are a mutually exclusive toggle; Esc closes the panel and gives the focus
back to the Info button; the diagnostics are a list of fields the user can untick and hold NO name of a loaded file (a file with a recognisable name is loaded) nor of an error; «Copy» fills the clipboard;
«GitHub» has the expected link (form bug.yml / suggestion.yml, label, <= 6000 characters).
Run from the repo root: python3 tests_e2e/e2e_bug_report.py"""
# covers: mzlab/web/bug-report
import os, shutil, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth
from urllib.parse import urlparse, parse_qs
steps = []
def report(kind="bug"): return pg.evaluate("BUGREP.corpo(%r)" % kind)
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " | ".join(str(e).split("\n"))[:400])); import traceback; traceback.print_exc()
r = Run(port=8871, wd="/tmp/wd_bug")
SECRET = "ZZSegretoRossi_campione"
tmp = Path("/tmp/wd_bug_in"); shutil.rmtree(tmp, ignore_errors=True); tmp.mkdir()
src = synth("bugrep") / "B_FullMass-t0.mzML"; named = tmp / (SECRET + ".mzML"); shutil.copy(src, named)
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.context.grant_permissions(["clipboard-read", "clipboard-write"], origin=f"http://127.0.0.1:{r.port}")
        pg.reload(); pg.wait_for_function('window.qqReady===true', timeout=60000)
        def opengroup():
            if not pg.is_visible("#helppop"): pg.click("button.hq[data-help=header]")
            pg.wait_for_selector("#helppop")
            if pg.is_hidden("#uip-bugbtn"): pg.click(".hp-contact > summary")
            g = pg.locator("#uip-g-bug"); assert g.count() == 1 and g.locator("button svg").count() == 1, "plain button with the bug icon, no fold"
            if pg.locator("#uip-bug").is_hidden(): pg.click("#uip-bugbtn")      # a click on the other mode switches to this one
            pg.wait_for_selector("#bug-what", timeout=10000)
        def groups(): pg.evaluate("document.querySelectorAll('#bug-diagtxt details.bg-g').forEach(d => { d.open = true; })")      # the checkboxes of a closed group are hidden
        def opensug():
            if not pg.is_visible("#helppop"): pg.click("button.hq[data-help=header]")
            pg.wait_for_selector("#helppop")
            if pg.is_hidden("#uip-bugbtn"): pg.click(".hp-contact > summary")
            if pg.locator("#uip-sug").is_hidden(): pg.click("#uip-sugbtn")
            pg.wait_for_selector("#sug-what", timeout=10000)
        def closepanel():
            pg.focus("#uip-bugbtn")      # Esc goes to the focused document: in the drawing view the sketcher iframe can take the focus while the panel opens
            pg.keyboard.press("Escape")
            try: pg.wait_for_selector("#helppop", state="hidden", timeout=5000)
            except TimeoutError:
                st = pg.evaluate("JSON.stringify({n: document.querySelectorAll('#helppop').length, ae: document.activeElement && (document.activeElement.id || document.activeElement.tagName), view: S.view, dlg: !!document.querySelector('dialog[open]'), pal: !!document.querySelector('#paletta:not([hidden])')})")
                pg.keyboard.press("Escape"); late = pg.evaluate("document.querySelectorAll('#helppop').length")
                raise AssertionError(f"Escape did not close About: {st}; after a second Escape: {late}")
        def icon():
            assert pg.locator("#bug-btn").count() == 0, "no bug button in the header"
            assert pg.evaluate("typeof window.BUGREP") == "undefined", "the form is lazy: not loaded before the button opens it"
            pg.click("button.hq[data-help=header]"); pg.wait_for_selector("#helppop")
            if pg.is_hidden("#uip-bugbtn"): pg.click(".hp-contact > summary")
            assert pg.inner_text("#uip-bugbtn").strip() == "Report bug" and pg.locator("#bugdlg").count() == 0
            pg.keyboard.press("Escape")
        step("no header button; About have the «Report a bug» button with the insect; form not loaded at start", icon)
        pg.set_input_files("#pick", [str(named)]); pg.wait_for_selector("text=Load data"); pg.click("text=Load data"); ready(pg)
        def opens():
            pg.evaluate("window.ERRORI && ERRORI.segnala(new Error('Cannot read %s.mzML and %s'), 'test')" % (SECRET, SECRET))
            opengroup()
            assert pg.locator("#helppop #bug-what").count() == 1 and pg.locator("#helppop textarea").count() == 1, "ONE field, inside the About panel"
            assert pg.locator("#bug-prev").count() == 0 and pg.locator("#bug-exp").count() == 0 and pg.locator("#bug-diag").count() == 0
            assert pg.evaluate("document.querySelector('#helppop').getAttribute('role')") == "dialog"
            assert pg.get_attribute("#bug-what", "id") == "bug-what" and pg.locator("label[for=bug-what]").count() == 1, "the field has a label"
            pg.click("#uip-bug details > summary"); wait_for_js(pg, "document.querySelector('#bug-diagtxt').textContent !== ''"); groups()
            assert pg.is_visible("#bug-what"), "form still open"
            t = pg.inner_text("#bug-diagtxt")
            assert "- mzLab:" in t and "- Mode: web" in t and "- Loaded files: 1 (mzML" in t and "- Service worker:" in t and "Recent errors (last" in t, t[t.find("Loaded files") - 5:][:200]
            assert SECRET not in t and "ZZ" not in t, "no name of the loaded file in the report"
            assert "<file>" in t, "the error line is kept, without the name"
        step("the group opens the single field; the diagnostics hold no file name", opens)
        def field():
            pg.fill("#bug-what", "The chart " + SECRET + " does not open")
            assert "## What happened" in report() and "## Diagnostics" not in report()
        step("diagnostics are opt-in", field)
        def copy():
            pg.click("#bug-copy"); wait_for_js(pg, "document.querySelector('#bug-st').textContent !== ''")
            clip = pg.evaluate("navigator.clipboard.readText()"); assert clip == report() and "## What happened" in clip
            assert pg.inner_text("#bug-st") == "Report copied"
        step("Copy report puts the whole text on the clipboard", copy)
        def send():
            posts = []
            cors = {"access-control-allow-origin": "*", "access-control-allow-headers": "content-type", "access-control-allow-methods": "POST, OPTIONS"}
            def fake(route):
                if route.request.method == "OPTIONS": route.fulfill(status=204, headers=cors); return      # the preflight of a JSON POST
                posts.append(route.request.post_data_json); route.fulfill(status=201, content_type="application/json", headers=cors, body='{"number": 77}')
            pg.route("https://mzlab-feedback.*/**", fake)
            pg.fill("#bug-what", "Send test"); assert not posts, "nothing is sent before the press"
            prev = pg.text_content("#bug-out"); assert prev.startswith("[Bug] Send test") and "## Diagnostics" not in prev
            pg.click("#bug-send")
            assert pg.inner_text("#feedback-preview") == prev and "public" in pg.inner_text("#feedback-warning")
            pg.keyboard.press("Escape")
            pg.wait_for_selector("#feedback-preview", state="detached", timeout=3000)
            assert pg.is_visible("#bug-what")
            pg.click("#bug-send")
            pg.click("#askno")
            assert not posts and pg.input_value("#bug-what") == "Send test"
            assert not pg.locator("#feedback-preview").count()
            text = report()      # what the panel holds before the press: the field is emptied by the send, so it cannot be read after
            pg.click("#bug-send"); pg.click("#askok"); wait_for_js(pg, "document.querySelector('#bug-st').textContent.includes('#77')")
            assert len(posts) == 1 and set(posts[0]) == {"kind", "title", "body"} and posts[0]["kind"] == "bug" and posts[0]["body"] == text and prev == posts[0]["title"] + "\n\n" + posts[0]["body"]
            assert pg.input_value("#bug-what") == "", "the field is emptied after a send"
            pg.unroute("https://mzlab-feedback.*/**")
            pg.fill("#bug-what", "Fail test"); pg.route("https://mzlab-feedback.*/**", lambda r: r.abort())
            pg.click("#bug-send"); pg.click("#askok"); wait_for_js(pg, "document.querySelector('#bug-st').textContent.startsWith('Not sent')")
            assert pg.input_value("#bug-what") == "Fail test", "a failed send keeps the text"
            r.errs[:] = [e for e in r.errs if "mzlab-feedback" not in str(e) and e != ("console.error", "Failed to load resource: net::ERR_FAILED")]      # the aborted request above is the test itself, not a page error
            pg.unroute("https://mzlab-feedback.*/**"); pg.fill("#bug-what", "")
        step("Send: nothing before the press, one POST of exactly the preview, kind/title/body only; a failure keeps the text", send)
        def link():
            pg.fill("#bug-what", "The chart " + SECRET + " does not open")      # the send steps above empty the field: this step writes its own text
            a = pg.locator("#bug-go"); href = a.get_attribute("href"); u = urlparse(href); q = parse_qs(u.query)
            assert u.netloc == "github.com" and u.path == "/mzCommons/mzlab/issues/new" and q["template"] == ["bug.yml"] and q["labels"] == ["bug"], href
            assert set(q) == {"template", "labels"}
            assert a.get_attribute("target") == "_blank" and "noopener" in a.get_attribute("rel") and a.inner_text() == "GitHub"
            pg.fill("#bug-what", "x" * 20000); assert pg.get_attribute("#bug-go", "href") == href
            pg.fill("#bug-what", "")
        step("Open on GitHub: expected link, new tab, never more than 6000 characters", link)
        def fields():
            opengroup(); pg.click("#uip-bug details > summary") if pg.locator("#bug-diagtxt").is_hidden() else None
            groups()
            t = pg.inner_text("#bug-diagtxt")
            for need in ("- Language: en", "- Screen and window: screen ", "pixel ratio", "- Cross-origin isolated:", "- OPFS available:", "- Engine:", "- Active tool:", "- Open cards:", "- Changed settings:", "- Stored state:", "- Recent actions (oldest first):", "- Recent errors (last"):
                assert need in t, (need, t)
            assert SECRET not in t and "ZZ" not in t and ".mzML" not in t and "/tmp" not in t, t
            n = pg.locator("#bug-diagtxt input[type=checkbox]").count(); assert n >= 12 and pg.locator("#bug-diagtxt input:checked").count() == 0, "every field is optional and visible"
        step("the diagnostics list the new fields, all optional, with no name", fields)
        def untick():
            groups()
            for key in ("version", "errors", "actions"):
                pg.check(f"#bug-diagtxt input[data-k={key}]")
            pg.fill("#bug-what", "boom"); assert "Recent errors" in report() and "Recent actions" in report()
            pg.uncheck("#bug-diagtxt input[data-k=errors]"); pg.uncheck("#bug-diagtxt input[data-k=actions]")
            r = report(); assert "Recent errors" not in r and "Recent actions" not in r and "- mzLab:" in r
            pg.check("#bug-diagtxt input[data-k=errors]"); pg.check("#bug-diagtxt input[data-k=actions]")
        step("a field can be unticked: it leaves the text and the JSON", untick)
        def grouped():
            gs = pg.locator("#bug-diagtxt details.bg-g")
            assert 3 <= gs.count() <= 5, "the fields sit in a few groups"
            assert pg.locator("#bug-diagtxt .bg-f").count() >= 12
            pg.click("#bug-none"); assert pg.locator("#bug-diagtxt input:checked").count() == 0 and "## Diagnostics" not in report()
            assert pg.is_disabled("#bug-none") and not pg.is_disabled("#bug-all")
            pg.click("#bug-all"); n = pg.locator("#bug-diagtxt input[data-k]").count()
            assert pg.locator("#bug-diagtxt input[data-k]:checked").count() == n and pg.locator("#bug-diagtxt input[data-g]:checked").count() == gs.count()
            assert "- Language: en" in report() and "- Recent actions" in report() and pg.is_disabled("#bug-all")
            pg.uncheck("#bug-diagtxt input[data-k=lang]")
            assert pg.evaluate("[...document.querySelectorAll('#bug-diagtxt input[data-g]')].some(c => c.indeterminate)"), "a partly ticked group is shown as mixed"
            g = pg.locator("#bug-diagtxt input[data-g]").first; g.check(); assert "- Language: en" in report(), "a click on a mixed box ticks the whole group"; g.uncheck()
            assert pg.locator("#bug-diagtxt details.bg-g").first.locator("input[data-k]:checked").count() == 0 and "- mzLab:" not in report()
            g.check(); assert "- mzLab:" in report() and "- Language: en" in report()
            pg.click("#bug-none")
        step("diagnostics come in a few groups: a box per group (mixed when partly ticked) and All / None for the whole list", grouped)
        def toggle():
            opengroup()
            vis = lambda i: not pg.locator(i).is_hidden()
            pr = lambda i: pg.get_attribute(i, "aria-pressed")
            assert vis("#uip-bug") and not vis("#uip-sug") and pr("#uip-bugbtn") == "true" and pr("#uip-sugbtn") == "false", "bug mode: only its form, only its button marked"
            pg.click("#uip-sugbtn"); pg.wait_for_selector("#sug-what")
            assert vis("#uip-sug") and not vis("#uip-bug") and pr("#uip-sugbtn") == "true" and pr("#uip-bugbtn") == "false", "switching to suggest hides the bug form"
            assert pg.evaluate("document.querySelector('#uip-sugbtn').classList.contains('on') && !document.querySelector('#uip-bugbtn').classList.contains('on')"), "the active mode is visibly marked"
            pg.click("#uip-bugbtn"); assert vis("#uip-bug") and not vis("#uip-sug") and pr("#uip-bugbtn") == "true" and pr("#uip-sugbtn") == "false"
            pg.click("#uip-bugbtn"); assert not vis("#uip-bug") and not vis("#uip-sug") and pr("#uip-bugbtn") == "false", "pressing the active mode folds the form"
            assert pg.locator("#uip-tour").count() == 1 and pg.get_attribute("#uip-tour", "aria-pressed") is None, "Replay tour stays a plain button"
            pg.click("#uip-bugbtn")
            for i in ("#bug-mail", "#bug-dl", "#sug-mail", "#sug-dl", "#sug-doing"): assert pg.locator(i).count() == 0, i
            assert pg.evaluate("typeof BUGREP.mailUrl") == "undefined" and pg.evaluate("typeof BUGREP.json") == "undefined"
        step("Report a bug / Suggest: exactly one mode on (aria-pressed, marked), the other form hidden; email, download and «What I was doing» are gone", toggle)
        def sug_open():
            assert pg.inner_text("#uip-sugbtn").strip() == "Suggest" and pg.locator("#uip-g-sug svg").count() == 1
            assert pg.evaluate("document.querySelector('#uip-g-bug').compareDocumentPosition(document.querySelector('#uip-g-sug')) & Node.DOCUMENT_POSITION_FOLLOWING"), "next to «Report a bug»"
            pg.keyboard.press("Escape"); pg.wait_for_selector("#helppop", state="hidden")
            opensug()
            assert pg.locator("#sug-what").count() == 1 and pg.locator("#sug-doing").count() == 0 and pg.locator("label[for=sug-what]").count() == 1
            tip = lambda i: pg.get_attribute(i, "title") or pg.get_attribute(i, "data-tip") or ""
            bad = [i for i in ("#uip-sugbtn", "#sug-what", "#sug-go", "#sug-copy") if not tip(i) or len(tip(i)) > 60]
            assert not bad, "tooltips missing or over 60 characters: %s" % bad
            assert pg.get_attribute("#sug-st", "aria-live") == "polite"
        step("«Suggest an improvement» sits next to «Report a bug», same pattern, labelled fields, short tooltips", sug_open)
        def sug_text():
            pg.fill("#sug-what", "Add a dark palette for " + SECRET)
            assert "## Diagnostics" not in report("suggestion")
            pg.click("#uip-sug details > summary")
            assert pg.locator("#sug-diagtxt details").count() == 0 and pg.locator("#sug-all").count() == 0, "three fields stay a flat list"
            for key in ("version", "view", "lang"):
                pg.check(f"#sug-diagtxt input[data-k={key}]")
            t = report("suggestion")
            assert t.startswith("## Suggestion\n\nAdd a dark palette") and "What I was doing" not in t and "\n## Diagnostics\n" in t, t
            d = t.split("## Diagnostics")[1]
            assert "- mzLab:" in d and "- View:" in d and "- Language: en" in d, d
            for no in ("- Browser and system", "- Loaded files", "- Recent errors", "- Screen", "- Engine", "- Recent actions"): assert no not in d, (no, d)
            assert "ZZ" not in d, "minimal diagnostics: no file name"
            ids = pg.locator("#sug-diagtxt input[type=checkbox]").count(); assert ids == 3, ids
            assert sorted(f.get_attribute("data-k") for f in pg.locator("#sug-diagtxt input[type=checkbox]").element_handles()) == ["lang", "version", "view"]
        step("the suggestion has fixed headings and minimal diagnostics only (version, view, language)", sug_text)
        def sug_link():
            a = pg.locator("#sug-go"); href = a.get_attribute("href"); u = urlparse(href); q = parse_qs(u.query)
            assert u.netloc == "github.com" and u.path == "/mzCommons/mzlab/issues/new" and q["template"] == ["suggestion.yml"] and q["labels"] == ["suggestion"], href
            assert set(q) == {"template", "labels"}
            assert a.get_attribute("target") == "_blank" and "noopener" in a.get_attribute("rel") and a.inner_text() == "GitHub"
            pg.fill("#sug-what", "x" * 20000); assert pg.get_attribute("#sug-go", "href") == href
        step("Suggestion on GitHub: issue form suggestion.yml, label suggestion, nothing sent; long text stays local", sug_link)
        def sug_copy_dl():
            pg.fill("#sug-what", "Add a dark palette")
            pg.click("#sug-copy"); wait_for_js(pg, "document.querySelector('#sug-st').textContent !== ''")
            assert pg.evaluate("navigator.clipboard.readText()") == report("suggestion") and pg.inner_text("#sug-st") == "Report copied"
            pg.click("#uip-sug details > summary") if pg.locator("#sug-diagtxt").is_hidden() else None
            pg.uncheck("#sug-diagtxt input[data-k=lang]"); assert "- Language" not in report("suggestion")
        step("Suggestion: Copy works; a field can be unticked", sug_copy_dl)
        def sug_keys():
            pg.focus("#sug-what"); pg.keyboard.press("Tab"); assert pg.evaluate("document.querySelector('#helppop').contains(document.activeElement) && document.activeElement.id !== 'sug-what'")
            pg.keyboard.press("Escape"); pg.wait_for_selector("#helppop", state="hidden")
            assert pg.evaluate("document.activeElement.matches('button.hq[data-help=header]')")
        step("Suggestion keyboard: Tab leaves the field inside the panel, Esc closes and returns the focus", sug_keys)
        def keys():
            opengroup(); pg.focus("#bug-what"); pg.keyboard.press("Tab")
            assert pg.evaluate("document.querySelector('#helppop').contains(document.activeElement)")
            pg.keyboard.press("Escape"); pg.wait_for_selector("#helppop", state="hidden")
            assert pg.evaluate("document.activeElement.matches('button.hq[data-help=header]')"), "Esc closes About and gives the focus back to the Info button"
        step("keyboard: Tab moves through the panel, Esc closes it and returns the focus to the Info button", keys)
        def other_views():
            pg.click("#nav button[data-v=draw]"); wait_for_js(pg, "document.querySelector('#nav button[data-v=draw]').classList.contains('on')")
            assert pg.locator("#bug-btn").count() == 0
            # The editor takes focus as it starts. Open Info only after that handoff.
            pg.wait_for_function("() => !!window.TPDraw", timeout=60000)
            pg.evaluate("() => { TPDraw.when().then(() => { window.bugEditorReady = true; }); }")
            pg.wait_for_function("() => window.bugEditorReady === true", timeout=60000)
            opengroup()
            pg.click("#uip-bug details > summary")
            groups()
            pg.check("#bug-diagtxt input[data-k=view]")
            assert "draw" in report()
            closepanel()
            pg.click("#nav button[data-v=data]")
        step("the report is in About of Data and Drawing", other_views)
        def english():
            opengroup()
            assert pg.inner_text("#uip-bugbtn").strip() == "Report bug" and pg.inner_text("#bug-go") == "GitHub" and pg.inner_text("#bug-copy") == "Copy"
            assert pg.get_attribute("#bug-what", "placeholder") == "What happened?"
            assert "## What happened" in report(); closepanel()
        step("English", english)
        def narrow():
            pg.set_viewport_size({"width": 390, "height": 800}); wait_for_js(pg, "innerWidth === 390")
            try: wait_for_js(pg, "document.documentElement.scrollWidth <= innerWidth + 1", 5000)      # the header relayouts on the resize event
            except TimeoutError: raise AssertionError("no horizontal scroll: " + pg.evaluate("JSON.stringify({sw: document.documentElement.scrollWidth, iw: innerWidth, wide: [...document.querySelectorAll('body *')].filter(e => e.getBoundingClientRect().right > innerWidth + 1).slice(0, 5).map(e => e.id || e.className || e.tagName)})"))
            pg.set_viewport_size({"width": 1500, "height": 2200})
        step("narrow window: the header does not overflow", narrow)
finally:
    r.close(); r.report(); shutil.rmtree(tmp, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if any(not s[1].startswith("ok") for s in steps) else 0)
