"""Drawing, «Try again» leaves no doubles: after a failure and «Try again» there is one paste chip, one page-level Esc for the paste, one for the radical
tool, one for the variable bond tool, and the evidence colours listen to the edits of the new editor (not only of the first one). The service worker is blocked so that the routes decide what
the network answers. Run from the repo root: python3 tests_e2e/e2e_disegno_riprova_doppi.py"""
# covers: mzlab/web/draw.js, mzlab/web/disegno-appunti.js, mzlab/web/disegno-radicale.js, mzlab/web/disegno-evidenza.js, mzlab/web/disegno-variabile.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
r = Run(port=8959, wd="/tmp/wd_driprova")
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:400]))
# the page-level keydown listeners that are alive, by the text of their code: the paste Esc (disegno-appunti.js) and the radical Esc (disegno-radicale.js)
COUNT = """() => { const L = window.__kd || [], n = re => L.filter(f => re.test(f.toString())).length; return { paste: n(/armed/), radical: n(/\\bon\\s*&&\\s*e\\.key/), variable: n(/e\\.key\\s*===\\s*"Escape"\\s*&&\\s*on\\)\\s*set\\(false\\)/) }; }"""
INIT = """(() => { const add = document.addEventListener.bind(document), rem = document.removeEventListener.bind(document); window.__kd = [];
  document.addEventListener = (t, f, o) => { if (t === 'keydown' && typeof f === 'function') window.__kd.push(f); return add(t, f, o); };
  document.removeEventListener = (t, f, o) => { if (t === 'keydown') window.__kd = window.__kd.filter(x => x !== f); return rem(t, f, o); }; })()"""
# in the editor frame only: the first drop-zone of the import (mounted after the clipboard) throws once when the page asked for it: a start that fails after the editor was mounted
FRAME_INIT = """(() => { if (window.top === window) return; const add = EventTarget.prototype.addEventListener;
  EventTarget.prototype.addEventListener = function (t, ...r) { try { if (t === 'dragover' && this === document.body && top.sessionStorage.getItem('tp.failImport')) { top.sessionStorage.removeItem('tp.failImport'); throw new Error('test: the import did not mount'); } } catch (e) { if (/test:/.test(e.message)) throw e; } return add.call(this, t, ...r); }; })()"""
# a copy inside the editor fills the internal clipboard of disegno-appunti.js, then the paste is armed: its chip shows
ARM = """() => { const w = document.getElementById('kframe').contentWindow, dt = new w.DataTransfer(); dt.setData('text/plain', 'CCO');
  const e = new w.ClipboardEvent('copy', { bubbles: true }); Object.defineProperty(e, 'clipboardData', { value: dt });      // Firefox ignores it in the constructor
  w.document.dispatchEvent(e); const ap = w.__tpAppunti; return JSON.stringify([!!ap, ap && ap.has(), ap && ap.arm()]); }"""
# the evidence colours start to listen to the editor of the page (as after a first highlight): how many subscriptions the first and a second call made
WATCH = """async () => { const ev = await import('/static/disegno-evidenza.js'), K = document.getElementById('kframe').contentWindow.ketcher, ed = K.editor, sub = ed.subscribe; let c = 0;
  ed.subscribe = (...a) => { c++; return sub.apply(ed, a); }; ev.watchEdits(K); const first = c; ev.watchEdits(K); return [first, c]; }"""
READY = "!!(window.TPDraw && TPDraw.ready()) && !document.getElementById('kframe').classList.contains('kwait')"
FAILED = "(() => { const f = document.getElementById('kfail'); return !!f && !f.hidden; })()"
try:
    with sync_playwright() as p:
        pg = r.page(p, service_workers="block"); pg.set_viewport_size({"width": 1300, "height": 900}); pg.add_init_script(INIT); pg.add_init_script(FRAME_INIT); pg.reload(); pg.wait_for_selector("#nav [data-v=draw]")
        def retries():
            # a failure after the editor was mounted (its import zone throws once): «Try again» mounts it again on a new frame
            pg.evaluate("sessionStorage.setItem('tp.failImport', '1')")
            pg.click("#nav [data-v=draw]"); wait_for_js(pg, FAILED, timeout=60000)
            a = pg.evaluate(ARM); assert a == "[true,true,true]", ("first frame", a)
            assert pg.evaluate(WATCH) == [1, 1], "the first editor is not listened to exactly once"
            pg.click("#kfail-retry"); wait_for_js(pg, READY, timeout=60000)
            a = pg.evaluate(ARM); assert a == "[true,true,true]", ("new frame", a)
            assert pg.evaluate(WATCH) == [1, 1], "the new editor is not listened to exactly once"
        step("1 a failed start and «Try again»: the evidence colours listen to each new editor once", retries)
        def one_chip(): assert pg.evaluate("document.querySelectorAll('#tp-paste-chip').length") == 1, "more than one paste chip"
        step("2 one paste chip", one_chip)
        def one_esc():
            c = pg.evaluate(COUNT); assert c == {"paste": 1, "radical": 1, "variable": 1}, (c, pg.evaluate("(window.__kd||[]).map(f => f.toString().slice(0, 90))"))
        step("3 one page-level Esc for the paste, the radical tool and the variable bond tool", one_esc)
        def esc_disarms():
            pg.keyboard.press("Escape"); assert pg.evaluate("document.getElementById('tp-paste-chip').hidden"), "Esc left the paste armed"
        step("4 Esc disarms the paste", esc_disarms)
finally:
    r.close()
for s in steps: print(" ", s)
bad = [s for s in steps if s[1] != "ok"]
print("FAIL" if bad else "OK")
sys.exit(1 if bad else 0)
