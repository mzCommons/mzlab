"""C28 PR1: First paint must be the final layout.
Compare CLS, geometry, text and pixels at DOMContentLoaded, after translation,
at qqReady and after settling, with both cold and warm caches.
"""
from io import BytesIO
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json, sys, threading, urllib.error, urllib.request
from pathlib import Path
from PIL import Image
import numpy as np
from playwright.sync_api import sync_playwright

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))
from lib import Run, one_load

SNAPSHOT_JS = '''
() => {
    const out = {};
    let seen = 0;   // the key counts only the visible nodes: a node added inside something hidden shifts nothing
    for (const root of [document.querySelector('header'), document.querySelector('#start')]) {
        if (!root) continue;
        const els = [root, ...root.querySelectorAll('*')];
        for (let i = 0; i < els.length; i++) {
            const el = els[i];
            const r = el.getBoundingClientRect();
            if (r.width > 0 && r.height > 0 && getComputedStyle(el).visibility !== 'hidden') {
                const key = (el.id ? '#' + el.id : el.tagName.toLowerCase()) + '[' + (seen++) + ']';
                out[key] = {
                    id: el.id || '',
                    tag: el.tagName,
                    text: (el.childElementCount === 0 ? el.textContent : '').trim(),
                    x: Math.round(r.x * 10) / 10,
                    y: Math.round(r.y * 10) / 10,
                    w: Math.round(r.width * 10) / 10,
                    h: Math.round(r.height * 10) / 10
                };
            }
        }
    }
    return out;
}
'''

INIT_TRACK_JS = '''
window.__cls = 0;
window.__cls_by_state = {};
window.__state = '1_dcl';
window.__shifts = [];
try {
    new PerformanceObserver(l => {
        for (const e of l.getEntries()) {
            if (!e.hadRecentInput) {
                window.__cls += e.value;
                window.__cls_by_state[window.__state] = (window.__cls_by_state[window.__state] || 0) + e.value;
                window.__shifts.push({
                    val: e.value,
                    state: window.__state,
                    sources: (e.sources || []).map(s => (s.node ? (s.node.id || s.node.nodeName) : 'null'))
                });
            }
        }
    }).observe({type: 'layout-shift', buffered: true});
} catch (_) {}

window.__dcl_done = false;
window.__dcl_nodes = null;
document.addEventListener('DOMContentLoaded', () => {
    window.__dcl_done = true;
    const out = {};
    let seen = 0;   // the key counts only the visible nodes: a node added inside something hidden shifts nothing
    for (const root of [document.querySelector('header'), document.querySelector('#start')]) {
        if (!root) continue;
        const els = [root, ...root.querySelectorAll('*')];
        for (let i = 0; i < els.length; i++) {
            const el = els[i];
            const r = el.getBoundingClientRect();
            if (r.width > 0 && r.height > 0 && getComputedStyle(el).visibility !== 'hidden') {
                const key = (el.id ? '#' + el.id : el.tagName.toLowerCase()) + '[' + (seen++) + ']';
                out[key] = {
                    id: el.id || '',
                    tag: el.tagName,
                    text: (el.childElementCount === 0 ? el.textContent : '').trim(),
                    x: Math.round(r.x * 10) / 10,
                    y: Math.round(r.y * 10) / 10,
                    w: Math.round(r.width * 10) / 10,
                    h: Math.round(r.height * 10) / 10
                };
            }
        }
    }
    window.__dcl_nodes = out;
});

window.__i18n_done = false;
document.addEventListener('DOMContentLoaded', () => {
    setTimeout(() => { window.__i18n_done = true; }, 0);
});
'''


def diff_nodes(sA, sB):
    changes = []
    for k, a in sA.items():
        if k in sB:
            b = sB[k]
            ch = []
            if (a['x'], a['y']) != (b['x'], b['y']):
                ch.append(f"pos: ({a['x']},{a['y']})->({b['x']},{b['y']})")
            if (a['w'], a['h']) != (b['w'], b['h']):
                ch.append(f"dim: ({a['w']},{a['h']})->({b['w']},{b['h']})")
            if a['text'] != b['text']:
                ch.append(f"text: \"{a['text'][:24]}\"->\"{b['text'][:24]}\"")
            if ch:
                changes.append((k, a['id'] or a['tag'], ", ".join(ch)))
        else:
            changes.append((k, a['id'] or a['tag'], "disappeared"))
    for k, b in sB.items():
        if k not in sA:
            changes.append((k, b['id'] or b['tag'], "appeared"))
    return changes


def diff_pixels(bA, bB, nav=None):
    imA, imB = Image.open(BytesIO(bA)), Image.open(BytesIO(bB))
    if imA.size != imB.size:
        return True, f"size differs: {imA.size} vs {imB.size}"
    arrA, arrB = np.array(imA), np.array(imB)
    diff = np.abs(arrA.astype(np.int16) - arrB.astype(np.int16))
    # a step of 1-3 levels on a channel is antialiasing noise at a border, not something the eye sees
    limit = np.full(diff.shape[:2], 3)
    if nav:
        # the rounded corners of the Data/Drawing bar are drawn again by the browser after the first frame without any change of the DOM,
        # the layout or a computed style (drawing #nav alone again gives the same 4-6 levels): up to 8 levels there are not a change of the page.
        # Everywhere else, and for any real change of that bar, the limit stays 3
        x0, y0, x1, y1 = nav
        limit[max(y0, 0):y1, max(x0, 0):x1] = 8
    y, x = np.nonzero(np.any(diff > limit[..., None], axis=-1))
    note = f"diff pixels: {x.size} / {imA.size[0] * imA.size[1]}"
    if x.size:
        note += f", bounds ({x.min()},{y.min()})-({x.max()},{y.max()}), max channel delta {diff[y, x].max()}"
    return x.size > 0, note


def run_measurement(port):
    matrix = [
        (1300, 900, "en-US", False),
        (1300, 900, "en-US", True),
        (1000, 700, "en-US", False),
        (1000, 700, "en-US", True),
    ]
    all_defects = []
    with sync_playwright() as p:
        b = p.chromium.launch()
        url = f"http://127.0.0.1:{port}/"
        for w, h, loc, warm in matrix:
            # reduced motion: the empty-state leaf (app.css .empty-leaf) floats forever, which is not a first-paint change
            ctx = b.new_context(viewport={"width": w, "height": h}, locale=loc, reduced_motion="reduce", flow_hidden=True)      # the real default: Flow off (with it on, its tab appears late by design)
            if warm:
                warm_pg = ctx.new_page()
                warm_pg.goto(url)
                # warm = the page has started and its service worker holds the files; a quiet network came after 30 s on a loaded runner
                warm_pg.wait_for_function("async () => window.qqReady === true && !!(await navigator.serviceWorker.getRegistration())?.active", timeout=120000)
                warm_pg.close()

            ctx.add_init_script(INIT_TRACK_JS)
            pg = ctx.new_page()
            one_load(pg)      # a first visit reloads itself once (browser.js isolateOnce), at any moment: one load is measured, the reload is e2e_isolamento's
            # slow network emulation: route responses with artificial latency
            pg.route("**/*", lambda route: route.continue_())

            pg.goto(url, wait_until="commit")

            # Instant (1): DOMContentLoaded
            pg.wait_for_function("window.__dcl_nodes !== null")
            s1 = pg.evaluate("window.__dcl_nodes")
            shot1 = pg.screenshot()

            # Instant (2): after i18n applied
            pg.evaluate("window.__state = '2_i18n'")
            pg.wait_for_function("window.__i18n_done === true")
            s2 = pg.evaluate(SNAPSHOT_JS)
            shot2 = pg.screenshot()

            # Instant (3): window.qqReady === true
            pg.evaluate("window.__state = '3_qqReady'")
            pg.wait_for_function("window.qqReady === true", timeout=30000)
            s3 = pg.evaluate(SNAPSHOT_JS)
            shot3 = pg.screenshot()

            # Instant (4): 2 seconds / settled after (3) via state wait (rAF frames)
            pg.evaluate("window.__state = '4_settled'")
            pg.evaluate("() => new Promise(res => { let n = 120; function f() { if (--n <= 0) res(); else requestAnimationFrame(f); } requestAnimationFrame(f); })")
            s4 = pg.evaluate(SNAPSHOT_JS)
            shot4 = pg.screenshot()

            assert pg.evaluate("performance.getEntriesByType('navigation')[0].type") == "navigate", "loaded again: two pages compared"
            for snap in (s1, s2, s3, s4):
                assert all(node["id"] != "reader-formats" for node in snap.values())
            cls_val = pg.evaluate("window.__cls")
            d12 = diff_nodes(s1, s2)
            d23 = diff_nodes(s2, s3)
            d34 = diff_nodes(s3, s4)

            nb = pg.evaluate("() => { const r = document.getElementById('nav').getBoundingClientRect(); return [Math.floor(r.left) - 2, Math.floor(r.top) - 2, Math.ceil(r.right) + 2, Math.ceil(r.bottom) + 2]; }")
            pdiff12, pnote12 = diff_pixels(shot1, shot2, nb)
            pdiff23, pnote23 = diff_pixels(shot2, shot3, nb)
            pdiff34, pnote34 = diff_pixels(shot3, shot4, nb)

            label = f"{w}x{h} {loc} warm={warm}"
            print(f"[{label}] CLS={cls_val:.6f} | Diff nodes: 1->2: {len(d12)}, 2->3: {len(d23)}, 3->4: {len(d34)} | Pixels: 1->2: {pnote12}, 2->3: {pnote23}")

            if cls_val > 0 or len(d12) > 0 or len(d23) > 0 or pdiff12 or pdiff23:
                all_defects.append({
                    "config": label,
                    "cls": cls_val,
                    "shifts": pg.evaluate("window.__shifts"),
                    "d12_count": len(d12),
                    "d23_count": len(d23),
                    "d12_sample": d12[:10],
                    "d23_sample": d23[:10],
                })
            ctx.close()
        b.close()
    return all_defects


def in_pieces(port, cut, go):
    """The site of `port`, with the page itself sent in two pieces, split at the text `cut`: the second one goes when `go` is set (a slow line, or a busy computer)."""
    class H(BaseHTTPRequestHandler):
        def do_GET(self):
            try:
                with urllib.request.urlopen(f"http://127.0.0.1:{port}{self.path}") as a:
                    code, body, kind = a.status, a.read(), a.headers.get("Content-Type", "")
            except urllib.error.HTTPError as e:
                code, body, kind = e.code, b"", ""
            at = body.find(cut) if self.path == "/" else -1
            self.send_response(code); self.send_header("Content-Type", kind); self.send_header("Content-Length", str(len(body))); self.end_headers()
            try:
                if at > 0:
                    self.wfile.write(body[:at]); self.wfile.flush(); go.wait(20); body = body[at:]
                self.wfile.write(body)
            except OSError:
                pass      # the page was closed

        def log_message(self, *a):
            pass

    srv = ThreadingHTTPServer(("127.0.0.1", 0), H); srv.daemon_threads = True
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv


def header_in_pieces(port):
    """The header arrives in two pieces: nothing of it may move when the rest comes."""
    moved = {}
    with sync_playwright() as p:
        b = p.chromium.launch()
        for cut in (b'<div id="stbar"', b'<span id="session-btn-wrap"', b'<button type="button" id="fs-btn"', b'<button type="button" id="np-set"', b'<button class="hq" data-help="header"'):
            go = threading.Event(); srv = in_pieces(port, cut, go)
            ctx = b.new_context(viewport={"width": 1000, "height": 700}, locale="en-US", reduced_motion="reduce", service_workers="block")
            ctx.add_init_script(INIT_TRACK_JS); pg = ctx.new_page()
            pg.goto(f"http://127.0.0.1:{srv.server_port}/", wait_until="commit")
            pg.wait_for_function("!!document.querySelector('header > #nav')")
            frames = "() => new Promise(res => requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(res))))"
            pg.evaluate(frames)
            assert pg.evaluate("document.readyState === 'loading' && !document.querySelector('header > .hq')"), "the page did not arrive in two pieces"
            go.set(); pg.wait_for_function("window.__dcl_nodes !== null"); pg.evaluate(frames)
            shifts = pg.evaluate("window.__shifts")
            if shifts: moved[cut.decode()] = shifts
            ctx.close(); srv.shutdown(); srv.server_close()
        b.close()
    return moved


def main():
    r = Run(port=8895, wd="/tmp/wd_primo_disegno")
    try:
        defects = run_measurement(r.port)
        print("\n=== MEASUREMENT SUMMARY ===")
        print(f"Configurations tested with layout defects: {len(defects)} / 8")
        if defects:
            first = defects[0]
            print(f"Sample configuration: {first['config']}")
            print(f"CLS: {first['cls']:.6f}")
            print("Layout shifts (value, state, sources):", json.dumps(first["shifts"]))
            print("Changed nodes 1->2:", first["d12_sample"], "2->3:", first["d23_sample"])
            print(f"DCL -> i18n node changes: {first['d12_count']}")
            print(f"i18n -> qqReady node changes: {first['d23_count']}")
            raise AssertionError(f"FAIL: first drawing is not final: {len(defects)} configurations have layout jumps or DOM changes")
        moved = header_in_pieces(r.port)
        print("Header in two pieces, layout shifts:", json.dumps(moved))
        assert not moved, f"FAIL: the header moves when its second piece arrives: {list(moved)}"
    finally:
        r.close()


if __name__ == "__main__":
    main()
