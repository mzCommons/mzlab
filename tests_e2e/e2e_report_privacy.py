"""What leaves the page when a report is written, in every browser of the tests and with mouse, keyboard and finger (issue #4857).
A made-up mark is put in the text, in the name and the folder of a loaded file and in an error. Every request is recorded and none reaches a real service.
Nothing is sent by writing, preview, cancel or copy. One POST after the confirmation, with only the chosen fields. The mark is never in an address. Offline and refused sends keep the text.
What the browser holds at the end is on the page docs/users/stored-data.md.
Run from the repo root: python3 tests_e2e/e2e_report_privacy.py (MZLAB_BROWSER=webkit|firefox for the others)"""
# covers: mzlab/web/bug-report, mzlab/web/errore-rapporto
import json, os, re, shutil, sys
from fnmatch import fnmatch
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth
MARK, TYPED = "ZZinventedmark", "QQtypedmark"        # MARK: file, folder and error (never leaves); TYPED: the text of the user (only in the POST)
CORS = {"access-control-allow-origin": "*", "access-control-allow-headers": "content-type", "access-control-allow-methods": "POST, OPTIONS"}
VIEWS = {"desktop": dict(viewport={"width": 1440, "height": 900}), "tablet portrait": dict(viewport={"width": 820, "height": 1180}, touch=True),
         "tablet landscape": dict(viewport={"width": 1180, "height": 820}, touch=True)}
SEEDED = {"mzlab.bar.hint", "mzlab.panels.side_by_side.hint"}      # written by lib.py
steps = []
tmp = Path("/tmp/wd_report_privacy_in"); shutil.rmtree(tmp, ignore_errors=True); (tmp / MARK).mkdir(parents=True)
named = tmp / MARK / (MARK + ".mzML"); shutil.copy(synth("bugrep") / "B_FullMass-t0.mzML", named)


class View:
    def __init__(self, p, name, port):
        self.name, self.touch, self.status, self.out = name, bool(VIEWS[name].get("touch")), 201, []
        self.r = Run(port=port, wd=f"/tmp/wd_report_privacy_{port}")
        self.pg = self.r.page(p, service_workers="block", **VIEWS[name])
        self.home = f"http://127.0.0.1:{self.r.port}/"
        self.pg.context.route(lambda u: u.startswith("http") and not u.startswith(self.home), self.outside)
        self.pg.context.on("request", lambda q: self.urls.append(q.url)); self.urls = []
        self.pg.wait_for_function("window.qqReady===true", timeout=60000)

    def outside(self, route):
        """Records what would leave the computer and answers in its place."""
        q = route.request
        if q.method == "OPTIONS": route.fulfill(status=204, headers=CORS); return
        self.out.append((q.method, q.url, q.post_data or "", q.headers))
        route.fulfill(status=self.status if q.method == "POST" else 200, headers=CORS, content_type="application/json" if q.method == "POST" else "text/html", body='{"number": 7}')

    def press(self, sel):
        loc = self.pg.locator(sel).first; loc.scroll_into_view_if_needed()
        if self.touch: loc.tap()
        else: loc.click()

    def ask(self):
        self.press("#bug-send"); self.pg.wait_for_selector("#feedback-preview")

    def key(self, sel, key="Enter"):
        """The same press from the keyboard."""
        self.pg.focus(sel); self.pg.keyboard.press(key)

    def step(self, what, fn):
        name = f"{self.name}: {what}"
        try: fn(); steps.append((name, "ok"))
        except Exception as e: steps.append((name, "FAIL " + " | ".join(str(e).split("\n"))[:400])); import traceback; traceback.print_exc()

    def status_line(self, start, box="#bug-st"):
        self.pg.wait_for_function("([s, t]) => document.querySelector(s).textContent.startsWith(t)", arg=[box, start], timeout=10000)


def nothing_sent(v):
    """What must stay on the computer: writing, preview, cancel, copy, offline, a refused send."""
    pg, ask = v.pg, v.ask

    def write():
        pg.set_input_files("#pick", [str(named)]); pg.wait_for_selector("text=Load data"); pg.click("text=Load data"); ready(pg)
        pg.evaluate("m => ERRORI.segnala(new Error(`Cannot read /home/${m}/${m}.mzML`), 'test')", MARK)
        v.press("button.hq[data-help=header]"); pg.wait_for_selector("#helppop")
        if pg.is_hidden("#uip-bugbtn"): v.press(".hp-contact > summary")
        v.press("#uip-bugbtn"); pg.wait_for_selector("#bug-what")
        v.press("#bug-what"); pg.keyboard.type(TYPED + " the chart stays empty")
        v.press("#uip-bug details > summary"); wait_for_js(pg, "document.querySelectorAll('#bug-diagtxt input[data-k]').length > 5")
        v.press("#bug-all")
        text = pg.evaluate("BUGREP.corpo('bug')")
        assert TYPED in text and "## Diagnostics" in text and "Recent errors" in text and MARK not in text, text
        assert not v.out, v.out
    v.step("typing and ticking every diagnostic field sends nothing; the file, its folder and the error give no name", write)

    def preview():
        v.press("#uip-bug details:has(#bug-out) > summary"); assert TYPED in pg.inner_text("#bug-out")
        for leave in (lambda: v.press("#askno"), lambda: pg.keyboard.press("Escape")):
            ask(); shown = pg.inner_text("#feedback-preview")
            assert TYPED in shown and MARK not in shown and "public" in pg.inner_text("#feedback-warning")
            leave(); pg.wait_for_selector("#feedback-preview", state="detached")
            assert TYPED in pg.input_value("#bug-what"), "a cancel keeps the text"
        v.press("#bug-copy"); pg.wait_for_function("document.querySelector('#bug-st').textContent !== ''")
        assert not v.out, v.out
    v.step("preview, both ways to cancel and copy send nothing", preview)

    def offline():
        pg.context.set_offline(True)
        try:
            v.press("#bug-send")
            if pg.locator("#feedback-preview").count(): v.press("#askok")
            pg.wait_for_function("document.querySelector('#bug-st').textContent !== '' && !document.querySelector('#bug-send').disabled")
            assert "#7" not in pg.inner_text("#bug-st") and TYPED in pg.input_value("#bug-what") and not v.out, (pg.inner_text("#bug-st"), v.out)
        finally: pg.context.set_offline(False)
    v.step("offline: nothing goes, the page says it and keeps the text", offline)

    def refused():
        v.status = 500; ask(); v.press("#askok"); v.status_line("Not sent"); v.status = 201
        assert len(v.out) == 1 and TYPED in pg.input_value("#bug-what"), v.out
        v.out.clear()
    v.step("a refused send is one request, not repeated, and keeps the text", refused)


def sent(v):
    """What leaves, and what stays afterwards."""
    pg, ask = v.pg, v.ask

    def long():
        kept = pg.input_value("#bug-what"); pg.fill("#bug-what", TYPED + " long " * 5000); ask()
        W, H = pg.viewport_size["width"], pg.viewport_size["height"]
        boxes = {s: pg.locator(s).bounding_box() for s in ("#askok", "#askno")}
        fits = pg.evaluate("(() => { const p = document.querySelector('#feedback-preview'); return p.scrollHeight > p.clientHeight && p.scrollWidth <= p.clientWidth + 1; })()")
        shown = pg.inner_text("#feedback-preview")
        v.press("#askno"); pg.fill("#bug-what", kept)      # closed before the checks: a red one here must not stop the next steps
        for s, b in boxes.items():
            assert b["x"] >= 0 and b["y"] >= 0 and b["x"] + b["width"] <= W and b["y"] + b["height"] <= H and b["height"] >= (44 if v.touch else 24), (s, b)
        assert fits, "the preview scrolls, only down"
        assert "text cut" in shown, "the cut is said before the send"
        assert not v.out, v.out
    v.step("a long text: the preview scrolls, says the cut, and both buttons stay on the screen", long)

    def send():
        v.press("#bug-none"); v.press("#uip-bug .bg-g > summary > span"); v.press("#bug-diagtxt input[data-k=version]")
        want = pg.evaluate("BUGREP.corpo('bug')")
        if v.touch: ask(); v.press("#askok")
        else: v.key("#bug-send"); pg.wait_for_selector("#feedback-preview"); v.key("#askok")
        v.status_line("Sent")
        assert len(v.out) == 1, v.out
        method, url, data, head = v.out[0]; sent = json.loads(data)
        assert method == "POST" and url.rstrip("/").endswith(".workers.dev") and head["content-type"] == "application/json", v.out[0]
        assert set(sent) == {"kind", "title", "body"} and sent["body"] == want and TYPED in want and MARK not in data, sent
        assert "- mzLab:" in want and "Recent errors" not in want and "- Loaded files" not in want, "only the ticked field"
        v.out.clear()
    v.step("one POST after the confirmation, only the ticked field, no attachment", send)

    def github():
        pg.fill("#bug-what", TYPED)
        with pg.context.expect_page() as other: v.press("#bug-go")
        other.value.wait_for_load_state(); url = other.value.url; other.value.close()
        assert url.startswith("https://github.com/mzCommons/mzlab/issues/new?") and TYPED not in url, url
        assert [o[0] for o in v.out] == ["GET"], v.out
        v.out.clear()
    v.step("GitHub opens an empty form", github)

    def crash():
        pg.keyboard.press("Escape"); pg.wait_for_selector("#helppop", state="hidden")
        pg.evaluate("import(new URL('static/errore-rapporto.js', document.baseURI).href).then(m => m.apri())"); pg.wait_for_selector("#errrep[open]")
        pg.fill("#errrep-note", TYPED); pg.wait_for_function("t => document.querySelector('#errrep-txt').value.includes(t)", arg=TYPED)
        text = pg.input_value("#errrep-txt"); assert "Recent errors" in text and MARK not in text, text
        href = pg.get_attribute("#errrep .er-open", "href"); assert TYPED not in href and MARK not in href, href
        v.press("#errrep .er-copy"); assert not v.out, v.out
        v.press("#errrep .er-send"); v.status_line("Sent", "#errrep .er-st")
        assert len(v.out) == 1 and MARK not in v.out[0][2] and json.loads(v.out[0][2])["body"] == text, v.out
        v.press("#errrep .er-close")
    v.step("the report of an error: same rules", crash)

    def addresses():
        bad = [u for u in v.urls + [pg.url] if TYPED in u or (MARK in u and not u.startswith(v.home))]
        assert v.urls and not bad, bad[:3]
        kept = pg.evaluate("JSON.stringify([history.state, document.title, document.cookie])")
        assert TYPED not in kept and MARK not in kept, kept
    v.step("no address, title or cookie holds a mark", addresses)

    def stored():
        names = pg.evaluate("""async () => {
          const out = [...Object.keys(localStorage), ...Object.keys(sessionStorage), ...(await caches.keys()), ...(indexedDB.databases ? (await indexedDB.databases()).map(d => d.name) : [])];
          const root = await navigator.storage.getDirectory();
          for await (const [n, h] of root.entries()) if (n !== 'mzlab') out.push(n); else for await (const m of h.keys()) out.push('mzlab/' + m);
          return out; }""")
        page = (ROOT / "docs" / "users" / "stored-data.md").read_text(encoding="utf-8")
        listed = re.findall(r"`([^`\s]+)`", page)
        extra = sorted(n for n in set(names) - SEEDED if not any(fnmatch(n, x) for x in listed))
        assert len(names) > 5 and "mzlab/files" in names and not extra, f"not in docs/users/stored-data.md: {extra}"
    v.step("everything found in the browser storage is on the page of the stored data", stored)


try:
    with sync_playwright() as p:
        for n, name in enumerate(VIEWS):
            v = View(p, name, 8874 + n)
            try: nothing_sent(v); sent(v)
            finally: v.r.close()
finally: shutil.rmtree(tmp, ignore_errors=True)
print(f"\nSTEPS ({BROWSER})"); [print(" ", s) for s in steps]
sys.exit(1 if len(steps) != 10 * len(VIEWS) or any(s[1] != "ok" for s in steps) else 0)
