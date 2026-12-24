"""Measure the first rendered frame of each provisional plot and its handoff to the session.
Run on the built site with FILE [COMPANION] or FOLDER. Add --cursor in a separate run:
moving the cursor can cancel the first survey's child. Times are milliseconds from input change.
"""
import argparse
from collections import Counter
import json
import math
import os
from pathlib import Path
import statistics
import tempfile

COMPLETED = {"preview", "tic_only", "indexed_only"}

# Only the application's validated product gets a panel. A worker reply alone is not a draw.
WATCH = """({selector, cursor}) => {
  const t = window.__t = {};
  document.querySelector(selector).addEventListener('change', () => {
    const start = performance.now();
    let tic, survey, product, target, original;
    const visible = cv => cv && cv.isConnected && cv.width && cv.height && cv.clientWidth && cv.clientHeight;
    const overflow = () => Math.max(0, document.documentElement.scrollWidth - innerWidth);
    const frame = () => {
      const now = Math.round(performance.now() - start);
      const tp = window.TICPROV, p = tp?.panel(), h = tp?.scan();
      const states = CONVROWS.rows.map(r => r.state);
      const stop = states.find(s => ['fail', 'cancel', 'choose'].includes(s));
      if (stop) { t.status = stop; return; }
      const idle = !UPBUSY && !OPENNOW.busy() && !PROGRESSO.busy();
      t.loadedWithoutSession = !S.sess && idle && states.length > 0 && states.every(s => s === "done");
      if (!S.sess && p) {
        const s = p._a?.sr?.[0], [, sp, s2] = tp.panels().filter(q => q.type !== 'xic'), cv = sp?._a?.data?.length ? sp.cv : null;
        if (visible(p.cv) && s?.x.length && s.y?.length === s.x.length) {
          if (!tic) {
            tic = p.cv;
            original = p.cur;
            t.tic = now;
            t.positive = s.y.some(y => Number.isFinite(y) && y > 0);
          }
          t.earlyOverflow = Math.max(t.earlyOverflow || 0, overflow());
        }
        if (h?.level === 1 && h.n > 0 && visible(cv)) {
          if (!survey) { t.scan = now; t.scanK = h.k; t.scanN = h.n; }
          survey = cv;
          const child = s2?._a?.data?.length ? s2.cv : null;
          if (visible(child) && t.asked == null) { product = child; t.child ??= now; }
          if (t.asked != null && h.k !== t.scanK && h.rt === target) t.click ??= now - t.asked;
          if (cursor && tic === p.cv && t.asked == null && s?.x.length > 1) {
            const third = s.x[Math.floor(s.x.length / 3)];
            target = third !== h.rt ? third : s.x.find(x => x !== h.rt);
            if (Number.isFinite(target)) {
              t.asked = now;
              const r = p.cv.getBoundingClientRect(), at = {bubbles: true, button: 0, clientX: r.left + p._a.X(target), clientY: r.top + r.height / 2};
              for (const type of ['mousedown', 'mouseup']) p.cv.dispatchEvent(new MouseEvent(type, at));
            }
          }
        }
      }
      if (S.sess) {
        t.sess ??= now;
        if (idle && E.panels.some(q => visible(q.cv))) {
          t.ready = now;
          t.finalOverflow = overflow();
          const adopted = cv => E.panels.find(q => q.cv === cv);
          if (tic) t.ticReused = !!adopted(tic);
          if (survey) t.scanReused = !!adopted(survey);
          if (product && t.asked == null) t.childReused = !!adopted(product);
          const expected = t.asked != null ? target : original;
          if (tic && Number.isFinite(expected)) {
            const current = adopted(tic)?.cur;
            t.cursorHeld = Number.isFinite(current) && Math.abs(current - expected) < 0.000051;
          }
          t.status = survey ? 'preview' : tic ? 'tic_only' : 'indexed_only';
          return;
        }
      }
      requestAnimationFrame(frame);
    };
    requestAnimationFrame(frame);
  }, {capture:true, once:true});
}"""


def inputs(paths):
    paths = [Path(p).resolve(strict=True) for p in paths]
    folder = len(paths) == 1 and paths[0].is_dir()
    if not folder and not all(p.is_file() for p in paths):
        raise ValueError("Supply a folder alone or files together")
    files = paths[0].rglob("*") if folder else paths
    size = sum(p.stat().st_size for p in files if p.is_file())
    return ("#pickdir", str(paths[0]), size) if folder else ("#pick", list(map(str, paths)), size)


def summary(runs, size):
    out = {"file_bytes": size, "n": len(runs), "outcomes": dict(Counter(r["status"] for r in runs))}
    for key in ("tic", "scan", "child", "click", "sess", "ready"):
        times = sorted(r[key] for r in runs if r["status"] in COMPLETED and r.get(key) is not None)
        out[key + "_n"] = len(times)
        out[key + "_ms"] = statistics.median(times) if times else None
        out[key + "_p95_ms"] = times[math.ceil(0.95 * len(times)) - 1] if times else None
    return out


def measure(pg, url, selector, files, cursor, timeout):
    from playwright.sync_api import Error, TimeoutError as PlaywrightTimeout

    stage = "reset"
    try:
        if pg.url != "about:blank":
            pg.evaluate("removeAllFiles()")
            pg.wait_for_function("ST.files.length === 0 && !UPBUSY", timeout=timeout)
        stage = "startup"
        pg.goto(url, timeout=timeout)
        pg.wait_for_function("window.qqReady === true && !S.sess", timeout=timeout)
        pg.evaluate(WATCH, {"selector": selector, "cursor": cursor})
        stage = "input"
        # Page.set_input_files in lib also fills in sample metadata. Measure the actual picker.
        pg.locator(selector).set_input_files(files, timeout=timeout)
        stage = "open"
        pg.wait_for_function("window.__t.status", timeout=timeout)
        return pg.evaluate("window.__t")
    except (TimeoutError, PlaywrightTimeout, Error) as exc:
        status = "timeout" if isinstance(exc, (TimeoutError, PlaywrightTimeout)) else "browser_error"
        partial = {}
        if stage == "open" and status == "timeout":
            try:
                partial = pg.evaluate("window.__t || {}")
            except Error:
                pass
        return {**partial, "status": status, "stage": stage}


def main():
    from lib import Run, sync_playwright

    ap = argparse.ArgumentParser()
    ap.add_argument("files", nargs="+")
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--timeout", type=int, default=120, help="Seconds per stage")
    ap.add_argument("--cursor", action="store_true")
    ap.add_argument("--width", type=int, default=1500)
    ap.add_argument("--height", type=int, default=1200)
    ap.add_argument("--out", type=Path)
    a = ap.parse_args()
    if min(a.rounds, a.timeout, a.width, a.height) < 1:
        ap.error("Rounds, timeout and viewport dimensions must be positive")
    selector, files, size = inputs(a.files)
    viewport = {"width": a.width, "height": a.height}
    timeout = a.timeout * 1000
    runs = []
    chrome = os.environ.get("MZLAB_CHROMIUM", "/opt/pw-browsers/chromium")
    options = {"executable_path": chrome, "args": ["--headless=new"]} if os.path.isfile(chrome) else {}
    with tempfile.TemporaryDirectory(prefix="mzlab-first-") as work, sync_playwright() as pw:
        server = Run(port=8983, wd=str(Path(work) / "server"))
        try:
            ctx = pw.chromium.launch_persistent_context(work, viewport=viewport, reduced_motion="reduce", **options)
            pg = ctx.new_page()
            pg.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));}catch(_){}")
            url = f"http://127.0.0.1:{server.port}/"
            for _ in range(a.rounds):
                run = measure(pg, url, selector, files, a.cursor, timeout)
                runs.append(run)
                print(json.dumps(run), flush=True)
                if run["status"] not in COMPLETED:
                    break
            ctx.close()
        finally:
            server.close()
    out = {**summary(runs, size), "viewport": viewport, "cursor": a.cursor}
    print(json.dumps(out, indent=1))
    if a.out:
        a.out.write_text(json.dumps({"summary": out, "runs": runs}, indent=1), encoding="utf-8")
    return int(any(run["status"] not in COMPLETED for run in runs))


if __name__ == "__main__":
    raise SystemExit(main())
