"""A file of a format version no real file verified: the notice opens once per version, shows the very text it sends, and nothing leaves before «Share».
The engine's answer is a stand-in (the fields of `method/1.warnings[].version`, tested on real bytes in version_guess_cli.rs and rpc_metodo_tests.rs) and so is the feedback Worker."""
# covers: mzlab/web/new-file.js, mzlab/web/new-file-watch.js
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
# the method of every open file says `found`; the POSTs to the Worker are kept, and answered with `status`
STAND_IN = """(found) => { window.__nf = { found, head: "", status: 500, sent: [], opened: [] }; const f = window.fetch;
  const json = (x, status = 200) => Promise.resolve(new Response(JSON.stringify(x), { status, headers: { "content-type": "application/json" } }));
  window.fetch = (u, o) => { const s = String(u);
    if (/api\\/metodo\\?/.test(s)) return json({ method: { instrument: { model: "Invented MS2 5000" }, warnings: __nf.found ? [{ key: "meta.versionGuessed", version: { format: "thermo-raw", mark: "version", found: __nf.found, read_as: "57", ...(__nf.head && { head: __nf.head }) } }] : [] } });
    if (/workers\\.dev/.test(s)) { __nf.sent.push(JSON.parse(o.body)); return json({ number: 12 }, __nf.status); }
    return f(u, o); };
  window.open = u => { __nf.opened.push(String(u)); return null; }; }"""
LOOK = "async (found) => { __nf.found = found; localStorage.removeItem('x'); const M = await import('/static/new-file-watch.js?t=' + Math.random()); }"
D = synth("newfile"); F = D / "HR_DDA-Exploris-t30.mzML"
r = Run(port=9037, wd="/tmp/wd_newfile")
def dialog(pg, n=1): wait_for_js(pg, f"() => document.querySelectorAll('#newfile[open]').length === {n}", 15000)
def quiet(pg): hold(pg, 2500); assert pg.locator("#newfile").count() == 0, "a notice opened"
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1280, "height": 900})
        errors = []; pg.on("pageerror", lambda e: errors.append(str(e)))
        load(pg, [F], 4000, 1); ready(pg)
        assert not pg.evaluate("performance.getEntriesByType('resource').some(e => /new-file/.test(e.name))"), "an mzML loads neither module"
        pg.evaluate(STAND_IN, "")
        def known(): pg.evaluate(LOOK, ""); quiet(pg)
        step("a known version asks nothing", known)
        def shown():
            pg.evaluate(LOOK, "58"); dialog(pg)
            assert pg.locator("#newfile input[type=radio]").count() == 2, "no header to share yet: two choices"
            pg.locator("#newfile summary").click(); text = pg.locator("#newfile pre").text_content()
            assert "Invented MS2 5000" in text and "thermo-raw version 58" in text and "Exploris-t30" not in text, text
            assert pg.locator("#newfile pre sup").count() == 0 and pg.evaluate("__nf.sent.length") == 0
        step("a new version: the text is shown, nothing has left", shown)
        def failed():
            pg.locator("#newfile .nf-go").click(); wait_for_js(pg, "() => /Not sent/.test(document.querySelector('#newfile .nf-st').textContent)")
            assert pg.locator("#newfile .nf-go").is_enabled(), "it can be tried again"
        step("a failed send says so and stays open", failed)
        def sent():
            text = pg.locator("#newfile pre").text_content(); pg.evaluate("__nf.status = 200"); pg.locator("#newfile .nf-go").click()
            wait_for_js(pg, "() => /#12/.test(document.querySelector('#newfile').textContent)")
            got = pg.evaluate("__nf.sent.at(-1)"); assert got["kind"] == "suggestion" and got["title"] + "\n\n" + got["body"] == text, got
            pg.keyboard.press("Escape"); dialog(pg, 0)
        step("what is sent is the text shown", sent)
        step("the same version is not asked about again", lambda: (pg.evaluate(LOOK, "58"), quiet(pg)))
        def whole():
            pg.evaluate(LOOK, "59"); dialog(pg); n = pg.evaluate("__nf.sent.length")
            pg.locator("#newfile label", has_text="Whole file").click(); pg.locator("#newfile .nf-go").click()
            wait_for_js(pg, "() => __nf.opened.length === 1"); u = pg.evaluate("__nf.opened[0]")
            assert "template=file-offer.yml" in u and "thermo-raw%20version%2059" in u and "Exploris-t30" not in u and pg.evaluate("__nf.sent.length") == n, u
            pg.keyboard.press("Escape"); dialog(pg, 0)
        step("the whole file goes through the public form", whole)
        def header():
            pg.evaluate("() => { __nf.head = '0000 01a1----\\n0020 0300'; }"); pg.evaluate(LOOK, "60"); dialog(pg)
            pg.locator("#newfile label", has_text="Header").click(); pg.locator("#newfile summary").click(); text = pg.locator("#newfile pre").text_content()
            assert text.endswith("\n\n0000 01a1----\n0020 0300"), text
            pg.locator("#newfile .nf-go").click(); wait_for_js(pg, "() => /#12/.test(document.querySelector('#newfile').textContent)")
            got = pg.evaluate("__nf.sent.at(-1)"); assert got["title"] + "\n\n" + got["body"] == text, got
            pg.keyboard.press("Escape"); dialog(pg, 0); pg.evaluate("() => { __nf.head = ''; }")
        step("the header is a third choice when the engine made one", header)
        def batch():
            pg.evaluate(LOOK, "61"); dialog(pg); pg.evaluate(LOOK, "62"); hold(pg, 3000)
            assert pg.locator("#newfile").count() == 1 and "thermo-raw version 61" in pg.locator("#newfile").text_content(), "one dialog at a time, the first version first"
            pg.keyboard.press("Escape"); wait_for_js(pg, "() => /thermo-raw version 62/.test(document.querySelector('#newfile[open] pre')?.textContent || '')", 15000)
            pg.keyboard.press("Escape"); dialog(pg, 0); quiet(pg)
        step("a version met while a notice is open is asked about next, once", batch)
        def refused():
            pg.evaluate("NEWFILE.refused({ version: 70, read_as: 66, check: 'scan index', head: '0000 01a1' }, 3e6)"); dialog(pg)
            assert pg.locator("#newfile input[type=radio]").count() == 3, "a refused file has a header too"
            assert "can’t open it yet" in pg.locator("#newfile").text_content(); pg.keyboard.press("Escape"); dialog(pg, 0)
        step("a refused file has its own words", refused)
        for w, h in ((1440, 900), (1180, 820), (820, 1180), (390, 700)):
            def fits():
                pg.set_viewport_size({"width": w, "height": h}); pg.evaluate("v => NEWFILE.refused({ version: v }, 0)", 100 + w); dialog(pg)
                b = pg.locator("#newfile").bounding_box(); assert b["x"] >= 0 and b["x"] + b["width"] <= w and b["y"] + b["height"] <= h, b
                pg.keyboard.press("Escape"); dialog(pg, 0)
            step(f"it fits {w}x{h}", fits)
        step("no page errors", lambda: (_ for _ in ()).throw(AssertionError(errors)) if errors else None)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
