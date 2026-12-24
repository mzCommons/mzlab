"""The policy of the editor frame (SEC-DRAW-FRAME-ORIGIN): markup or a script string that reaches Ketcher's document through a drawing file never runs.
A drawing whose names and texts are HTML opens as plain text, and the editor's own work (Indigo's worker, image export) goes under the policy. Then every way
to start a script from inside the frame is tried and must leave no mark, in the frame or in the window."""
# covers: mzlab/web/draw.js, mzlab/web/vendor/ketcher/, crates/mzlab-desktop/src/update_serve.rs
import json, sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
r = Run(port=8963, wd="/tmp/wd_drawframepolicy")
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:400]))
MARK = "try{parent.__hit=(parent.__hit||'')+' %s'}catch(e){};window.__hit=(window.__hit||'')+' %s'"
# each entry puts one attack in the document of the frame; `d` is that document, `w` its window, `code` the script that leaves the mark
ATTACKS = {
    "inline-script": "const s=d.createElement('script');s.textContent=code;d.body.append(s)",
    "event-attribute": "d.body.insertAdjacentHTML('beforeend','<img src=\"x:\" onerror=\"'+code.replace(/\"/g,'&quot;')+'\">')",
    "svg-onload": "d.body.insertAdjacentHTML('beforeend','<svg onload=\"'+code.replace(/\"/g,'&quot;')+'\"></svg>')",
    "blob-script": "const s=d.createElement('script');s.src=w.URL.createObjectURL(new w.Blob([code],{type:'text/javascript'}));d.body.append(s)",
    "data-script": "const s=d.createElement('script');s.src='data:text/javascript,'+encodeURIComponent(code);d.body.append(s)",
    "javascript-link": "const a=d.createElement('a');a.href='javascript:'+encodeURIComponent(code);d.body.append(a);a.click()",
    "srcdoc-frame": "const f=d.createElement('iframe');f.srcdoc='<script>parent.parent.__hit=\"srcdoc\"<\\/script>';d.body.append(f)",
    "eval": "w.eval(code)",
    "function": "new w.Function(code)()",
    "string-timer": "w.setTimeout(code,0)",
}
HTML_NAME = "<img src=x: onerror=parent.__hit=1>"
MOL = (HTML_NAME + "\n  test\n\n  2  1  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.0000 C   0  0  0  0  0  0  0  0  0  0  0  0\n"
       "    1.0000    0.0000    0.0000 O   0  0  0  0  0  0  0  0  0  0  0  0\n  1  2  1  0  0  0  0\nM  END\n")
TEXT = json.dumps({"blocks": [{"key": "a", "text": HTML_NAME, "type": "unstyled", "depth": 0, "inlineStyleRanges": [], "entityRanges": [], "data": {}}], "entityMap": {}})
KET = json.dumps({"root": {"nodes": [{"$ref": "mol0"}, {"type": "text", "data": {"content": TEXT, "position": {"x": 1, "y": -2, "z": 0}, "pos": [{"x": 1, "y": -2, "z": 0}]}}]},
                  "mol0": {"type": "molecule", "atoms": [{"label": "C", "location": [0, 0, 0]}, {"label": "N", "location": [1, 0, 0]}], "bonds": [{"type": 1, "atoms": [0, 1]}]}})
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1300, "height": 900})
        pg.click("#nav [data-v=draw]")
        wait_for_js(pg, "!!(window.TPDraw && TPDraw.ready()) && !document.getElementById('kframe').classList.contains('kwait')", timeout=60000)
        hits = "() => [window.__hit || '', document.getElementById('kframe').contentWindow.__hit || '']"
        def attack(name, js):
            def run():
                refused = pg.evaluate("""async ([name, js, code]) => {
                    const w = document.getElementById('kframe').contentWindow, d = w.document, seen = [];
                    d.addEventListener('securitypolicyviolation', e => seen.push(e.effectiveDirective));
                    let err = ''; try { ({ """ + ", ".join(f"{json.dumps(n)}(w,d,code){{{b}}}" for n, b in ATTACKS.items()) + """ })[name](w, d, code); } catch (e) { err = e.name; }
                    await new Promise(r => setTimeout(r, 500)); return [seen, err]; }""", [name, js, MARK % (name, name)])
                assert pg.evaluate(hits) == ["", ""], ("the script ran", pg.evaluate(hits))
                assert name == "srcdoc-frame" or refused[0] or refused[1] == "EvalError", ("nothing says the policy refused it", refused)
            return run
        def works():
            assert pg.evaluate("TPDraw.load('CCO')")
            smi = pg.evaluate("TPDraw.smiles()")
            assert smi in ("CCO", "OCC", "C(C)O"), smi
            size = pg.evaluate("async () => { const k = document.getElementById('kframe').contentWindow.ketcher; return (await k.generateImage(await k.getKet(), { outputFormat: 'svg' })).size; }")
            assert size > 200, size
        step("1 Indigo's worker converts and draws an image under the same policy", works)
        def hostile():
            K = "document.getElementById('kframe').contentWindow.ketcher"
            for text in (MOL, KET):
                pg.evaluate("t => document.getElementById('kframe').contentWindow.ketcher.setMolecule(t).then(() => 1)", text)   # not the result itself: a live structure cannot be copied out
                wait_for_js(pg, K + ".editor.struct().atoms.size === 2", timeout=10000); frames(pg, 5)
                assert pg.evaluate(hits) == ["", ""], pg.evaluate(hits)
                assert not pg.evaluate("document.getElementById('kframe').contentDocument.querySelectorAll('img[onerror]').length"), "the text of the file became markup"
        step("2 a molfile and a KET whose texts are HTML open as text", hostile)
        # last: what they leave in the frame's document is not the student's drawing any more
        for i, (name, js) in enumerate(ATTACKS.items(), 3): step(f"{i} {name}: refused, no mark in the frame or the window", attack(name, js))
finally:
    r.close()
for s in steps: print(" ", s)
bad = [s for s in steps if s[1] != "ok"]
print("FAIL" if bad else "OK")
sys.exit(1 if bad else 0)
