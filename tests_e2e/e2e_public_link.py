# e2e_public_link: «Open link» on the start page (public-link.js, public-link-worker.js, the .wasm `publink`, mzlab_core::publink; docs/agenti/public-link.md).
# An invented Zenodo record answered by the test: nothing is asked before the button is pressed; the list shows the files mzLab opens, with their sizes; the file opens like a dropped one;
# a file that is not whole is refused; Cancel stops; an archive a browser cannot read says so without a request; no temporary file is left; the dialog fits a tablet.
# «Look inside» lists a .zip and takes one file out of it with a small part of its bytes; a USI goes on to its MS2 scan; ?open= fills the field and asks nothing.
# Needs the built site: python3 tools/prepara_sito.py
# covers: mzlab/web/public-link, mzlab/web/zip-open, mzlab/web/carica.js, mzlab/web/ricerca.js, crates/mzlab-publink-wasm, crates/mzlab-core/src/publink
import hashlib, io, json, os, shutil, sys, tempfile, zipfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mzml_grande   # before lib: lib puts tools/ first on the path, where a script of the same name lives
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:400]))

TEMPS = """async () => { try { const c = await (await (await navigator.storage.getDirectory()).getDirectoryHandle("mzlab")).getDirectoryHandle("conv");
  for await (const [n] of c.entries()) if (/^gz~.*\\.zip$/.test(n)) return false; return true; } catch (_) { return true; } }"""
d = Path(tempfile.mkdtemp(prefix="e2e_publink_"))
mz = d / "s.mzML"; mzml_grande.write(str(mz), n_ms1=60, n_ms2=0, peaks=40, seed=7, minutes=2.0)
body = mz.read_bytes(); md5 = "md5:" + hashlib.md5(body).hexdigest()
dda = d / "dda.mzML"; mzml_grande.write(str(dda), n_ms1=30, n_ms2=90, peaks=40, seed=9, minutes=3.0); dda = dda.read_bytes()
z = io.BytesIO()
with zipfile.ZipFile(z, "w", zipfile.ZIP_DEFLATED) as f:
    f.writestr("day 1/big.raw", os.urandom(6 << 20)); f.writestr("day 1/inside.mzML", body); f.writestr("readme.txt", "x")
z = z.getvalue()
BASE = "https://zenodo.org/api/records/7000001"
RECORD = json.dumps({"id": 7000001, "metadata": {"title": "Invented runs", "license": {"id": "cc-zero"}, "access_right": "open"}, "files": [
    {"key": "s.mzML", "size": len(body), "checksum": md5}, {"key": "bad.mzML", "size": len(body), "checksum": "md5:" + "0" * 32}, {"key": "slow.mzML", "size": len(body)}, {"key": "notes.pdf", "size": 4}]})
TWO = "https://zenodo.org/api/records/7000002"
SECOND = json.dumps({"id": 7000002, "metadata": {"title": "Invented archive"}, "files": [{"key": "dda.mzML", "size": len(dda)}, {"key": "runs.zip", "size": len(z)}]})
taken = []
asked, held = [], []

def archive(route):
    u = route.request.url; asked.append(u)
    head = {"access-control-allow-origin": "*"}
    if u == BASE: route.fulfill(body=RECORD, headers=head, content_type="application/json")
    elif u == TWO: route.fulfill(body=SECOND, headers=head, content_type="application/json")
    elif u.endswith("/dda.mzML/content"): route.fulfill(body=dda, headers=head, content_type="application/octet-stream")
    elif u.endswith("/runs.zip/content"):
        if route.request.method == "OPTIONS": route.fulfill(status=204, headers={**head, "access-control-allow-headers": "range"}); return
        a, b = map(int, route.request.headers["range"].removeprefix("bytes=").split("-")); taken.append(b + 1 - a)
        route.fulfill(status=206, body=z[a:b + 1], headers=head, content_type="application/octet-stream")
    elif u.endswith("/slow.mzML/content"): held.append(route)
    elif u.startswith(BASE + "/files/"): route.fulfill(body=body, headers=head, content_type="application/octet-stream")
    else: route.fulfill(status=404, headers=head)

r = Run(port=free_port(), wd="/tmp/wd_e2e_public_link")
SHOTS = os.environ.get("MZLAB_SHOTS")
def shot(pg, name):
    if SHOTS: pg.screenshot(path=f"{SHOTS}/{name}.png")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.context.route("https://zenodo.org/**", archive)
        msg = "document.querySelector('#pl-msg').textContent"

        pick = lambda n: pg.evaluate("n => { document.querySelectorAll('#pl-list input').forEach(i => { i.checked = i.closest('li').querySelector('span').textContent === n; }); document.querySelector('#pl-list').dispatchEvent(new Event('change')); }", n)

        def opens():
            pg.wait_for_function("!!document.querySelector('#linkpick').onclick", timeout=60000); shot(pg, "start")
            pg.click("#linkpick"); pg.wait_for_selector("#publinkdlg[open]")
            assert pg.evaluate("document.activeElement.id") == "pl-in" and not asked, asked
        step("the button opens the dialog on its field and asks nothing", opens)

        def unread():
            pg.fill("#pl-in", "aspirin"); pg.keyboard.press("Enter")
            pg.wait_for_function("document.querySelector('#pl-in').getAttribute('aria-invalid') === 'true'", timeout=60000)
            assert "aspirin" in pg.evaluate(msg) and "err." not in pg.evaluate(msg) and not asked, (pg.evaluate(msg), asked)
            shot(pg, "error")
            pg.fill("#pl-in", "MSV000999999"); pg.click("#pl-go")
            pg.wait_for_function(msg + ".includes('MassIVE')", timeout=60000)
            assert not asked, asked
        step("a text that is no link, and an archive a browser cannot read, are told without a request", unread)

        def listed():
            pg.fill("#pl-in", "https://zenodo.org/records/7000001/files/s.mzML"); pg.keyboard.press("Enter")
            pg.wait_for_selector("#pl-list li", timeout=60000)
            assert pg.locator("#pl-list li").count() == 3 and "Invented runs" in pg.inner_text("#pl-title") and "1 other file" in pg.evaluate(msg)
            assert pg.evaluate("[...document.querySelectorAll('#pl-list input:checked')].map(i => i.closest('li').querySelector('span').textContent)") == ["s.mzML"], "the file of the link is not the one ticked"
            assert "Open 1 file (" in pg.inner_text("#pl-go") and asked == [BASE], (pg.inner_text("#pl-go"), asked)
            shot(pg, "list")
        step("the list: the files mzLab opens, the one of the link ticked, the others counted", listed)

        def fits():
            for w, h in ((1280, 800), (1440, 900), (1180, 820), (820, 1180)):
                pg.set_viewport_size({"width": w, "height": h}); frames(pg, 3)
                b = pg.locator("#publinkdlg").bounding_box()
                assert b["x"] >= 0 and b["x"] + b["width"] <= w and b["y"] >= 0 and b["y"] + b["height"] <= h, (w, h, b)
                assert pg.evaluate("(d => d.scrollWidth <= d.clientWidth)(document.querySelector('#publinkdlg'))"), w
                shot(pg, f"list-{w}")
            pg.set_viewport_size({"width": 1280, "height": 800})
        step("the dialog fits 1280, 1440 and a tablet both ways", fits)

        def damaged():
            pick("bad.mzML")
            pg.click("#pl-go"); pg.wait_for_function("document.querySelector('#pl-msg').classList.contains('bad')", timeout=60000)
            assert "bad.mzML" in pg.evaluate(msg) and not pg.evaluate("ST.files.length"), pg.evaluate(msg)
        step("a file whose checksum is not the archive's is refused and nothing opens", damaged)

        def retried():      # the keyboard stays on the button after a failed download
            pick("bad.mzML"); pg.focus("#pl-go"); pg.keyboard.press("Enter")
            pg.wait_for_function("document.querySelector('#pl-msg').classList.contains('bad') && !document.querySelector('#publinkdlg').hasAttribute('aria-busy')", timeout=60000)
            assert pg.evaluate("document.activeElement.id") == "pl-go", pg.evaluate("document.activeElement.outerHTML.slice(0, 80)")
        step("a failed download gives the keyboard back to the button", retried)

        def stopped():
            pick("slow.mzML"); pg.click("#pl-go")
            pg.wait_for_selector("#pl-bar:not([hidden])"); shot(pg, "download")
            assert pg.get_attribute("#publinkdlg", "aria-busy") == "true" and pg.get_by_role("progressbar", name="Progress of the link").count() == 1
            pg.click("#pl-no"); pg.wait_for_selector("#publinkdlg", state="hidden")
            assert not pg.evaluate("ST.files.length")
        step("Cancel stops a download", stopped)

        def loaded():
            pg.click("#linkpick"); pg.fill("#pl-in", "10.5281/zenodo.7000001"); pg.keyboard.press("Enter")
            pg.wait_for_selector("#pl-list li", timeout=60000); pick("s.mzML"); pg.click("#pl-go")
            pg.wait_for_function("UPBUSY === 0 && ST.files.some(f => f.name === 's.mzML')", timeout=240000)
            assert not pg.evaluate("document.querySelector('#publinkdlg').open")
            open_first(pg, timeout=240000); ready(pg, timeout=240000)
        step("a DOI gives the same record, and the file opens like a dropped one", loaded)
        step("no temporary file is left", lambda: wait_for_js(pg, TEMPS, timeout=60000))

        def inside():
            pg.click("#linkpick") if pg.is_visible("#linkpick") else pg.evaluate("PUBLINK.show()")
            pg.fill("#pl-in", "zenodo:7000002"); pg.keyboard.press("Enter"); pg.wait_for_selector("#pl-list button", timeout=60000); shot(pg, "zip")
            pg.focus("#pl-list button"); pg.keyboard.press("Enter"); pg.wait_for_selector("#pl-list ul li", timeout=60000); shot(pg, "inside")
            assert pg.evaluate("[...document.querySelectorAll('#pl-list ul span')].map(x => x.textContent)") == ["day 1/big.raw", "day 1/inside.mzML"]
            assert pg.evaluate("document.activeElement.closest('ul').getAttribute('aria-label')") == "runs.zip" and sum(taken) < 70000, taken
            pg.check("#pl-list > li:nth-child(2) > label input"); pick("day 1/inside.mzML"); assert "Open 1 file (" in pg.inner_text("#pl-go")
            pg.set_viewport_size({"width": 820, "height": 1180}); frames(pg, 3); shot(pg, "inside-820")
            assert pg.evaluate("(l => l.scrollWidth <= l.clientWidth)(document.querySelector('#pl-list'))"); pg.set_viewport_size({"width": 1280, "height": 800})
            pg.click("#pl-go"); pg.wait_for_function("UPBUSY === 0 && ST.files.some(f => f.name === 'inside.mzML')", timeout=240000); ready(pg, timeout=240000)
            assert sum(taken) < 70000 + len(body), (taken, len(z))
        step("Look inside lists a .zip and one file of it opens; the big one beside it is never downloaded", inside)

        def usi():
            pg.evaluate("PUBLINK.show()"); pg.fill("#pl-in", "mzspec:ZENODO-7000002:dda.mzML:scan:43"); pg.keyboard.press("Enter")
            pg.wait_for_selector("#pl-list li", timeout=60000); pg.wait_for_function("!document.querySelector('#pl-go').disabled"); pg.click("#pl-go")
            pg.wait_for_function("E.files.some(f => f.file.startsWith('dda.mzML') && f.vis)", timeout=60000)
            wait_for_js(pg, "E.panels.some(q => q.type === 'spec' && q.dda && q.sid != null && E.files[q.k].file.startsWith('dda.mzML') && q.sid === 42)", timeout=60000); ready(pg, timeout=240000); shot(pg, "usi")
        step("a USI opens its file and shows its MS2 scan", usi)
        step("only the archive of the link was asked", lambda: (_ for _ in ()).throw(AssertionError(asked)) if any(not u.startswith((BASE, TWO)) for u in asked) else None)

        def address():
            n = len(asked); pg.goto(pg.url.split("?")[0].split("#")[0] + "?open=zenodo%3A7000002")
            pg.wait_for_selector("#publinkdlg[open]", timeout=60000)
            assert pg.input_value("#pl-in") == "zenodo:7000002" and pg.evaluate("document.activeElement.id") == "pl-go" and len(asked) == n, asked[n:]
            pg.keyboard.press("Enter"); pg.wait_for_selector("#pl-list li", timeout=60000); pg.keyboard.press("Escape")
            pg.wait_for_selector("#publinkdlg", state="hidden"); wait_for_js(pg, "!location.search.includes('open=')", timeout=10000)
        step("?open= opens the dialog with the code in the field, asks nothing by itself and leaves the address after", address)

        def cancelled_listing():
            pg.add_init_script("""window.MZLAB_PUBLIC = {
              list: () => new Promise((resolve, reject) => { window.rejectListing = reject; }),
              stop: () => { window.stopped = true; }
            }""")
            pg.goto(pg.url.split("?")[0].split("#")[0] + "?open=zenodo%3A7000001")
            pg.wait_for_selector("#publinkdlg[open]", timeout=60000)
            pg.click("#pl-go")
            pg.wait_for_function("!!window.rejectListing")
            pg.click("#pl-no")
            pg.wait_for_function("window.stopped === true")
            pg.evaluate("window.PUBLINK.show()")
            pg.fill("#pl-in", "zenodo:7000002")
            pg.evaluate("() => window.rejectListing(new Error('old listing'))")
            assert pg.get_attribute("#pl-in", "aria-invalid") != "true"
            assert "old listing" not in pg.inner_text("#pl-msg")
            pg.click("#pl-go")
            pg.evaluate("() => window.rejectListing(new Error('current listing'))")
            pg.wait_for_function("document.querySelector('#pl-msg').textContent === 'current listing'")
        step("only the current desktop listing can report errors after Cancel", cancelled_listing)

finally:
    for h in held:
        try: h.abort()
        except Exception: pass
    r.close(); shutil.rmtree(d, ignore_errors=True)
for s in steps: print("  ", s)
fails = [s for s in steps if s[1] != "ok"]
print(("FAIL " if fails else "OK ") + "e2e_public_link"); sys.exit(1 if fails else 0)
