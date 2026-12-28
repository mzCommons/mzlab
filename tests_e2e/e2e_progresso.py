"""One bar for every loading: loading a .mzML series and a SCIEX .wiff pair together, the bar of the loading card (role=progressbar in #up) only goes forward, is not 100 before the end, and the
shares of the phases are printed (the weights of progresso.js); five small mzML: no row keeps the same percent for more than 400 ms unless it is queued. Synthetic data. Needs the site and the .wasm (python tools/build_site.py + the CI build). Run: python3 tests_e2e/e2e_progresso.py"""
# covers: mzlab/web/idx-worker.js, mzlab/web/conversione.js, mzlab/web/progresso.js
import os, shutil, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
from lib import ROOT, wait_for_js, Steps
import synth

from lib import free_port; PORT = free_port()
errs = []
step = Steps(show=True)

if not (ROOT / "site" / "index.html").exists() or not (ROOT / "site" / "static" / "wasm" / "mzlab_wasm.js").exists():
    print("  ", ("site", "FAIL site/ not built: python tools/build_site.py + the .wasm")); sys.exit(0)

D = Path(tempfile.mkdtemp(prefix="prog_e2e_"))
synth.make_series(str(D), [0, 5, 10], False, False)
D5 = D / "cinque"; FIVE = synth.make_series(str(D5), [0, 5, 10, 15, 20], False, False)
subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_riferimento.py"), str(D)], check=True, capture_output=True)
srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(ROOT / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
import urllib.request
for _ in range(50):
    try: urllib.request.urlopen(f"http://127.0.0.1:{PORT}/", timeout=1); break
    except Exception: __import__("threading").Event().wait(0.2)      # the server is starting
MZ = sorted(str(p) for p in D.glob("*.mzML"))[:3]
WIFF = [str(D / n) for n in ["serie.wiff", "serie.wiff.scan"]]
RECORD = """() => { window.__pc = {}; window.__over = false;
  const read = () => { for (const c of document.querySelectorAll('#fl-up [data-up]')) { const b = c.querySelector('[role=progressbar]'); if (b) (window.__pc[c.dataset.up] = window.__pc[c.dataset.up] || []).push(Number(b.getAttribute('aria-valuenow'))); } };
  new MutationObserver(read).observe(document.querySelector('#flst'), { subtree: true, attributes: true, attributeFilter: ['aria-valuenow'], childList: true });
  window.__tx = new Set(); window.__head = new Set(); window.__live = 0;
  new MutationObserver(() => { for (const x of document.querySelectorAll('#fl-up [data-up]')) window.__tx.add(x.title.trim());   /* the long text of a row is its title */ for (const h of document.querySelectorAll('#fl-up [data-cvhead]')) window.__head.add(h.textContent);
    window.__live += document.querySelectorAll('#flst [aria-live]').length; }).observe(document.querySelector('#flst'), { subtree: true, characterData: true, childList: true, attributes: true, attributeFilter: ['title'] });
  window.__ph = []; addEventListener('mzlab-index', e => window.__ph.push([e.detail.name, e.detail.phase || '', e.detail.frac, performance.now()])); }"""

# per row: [ms, percent, short text] at every change of percent or text, until the row goes (its file is listed)
STALL = """() => { const t0 = performance.now(); window.__st = {};
  const read = () => { const now = Math.round(performance.now() - t0), here = new Set();
    for (const c of document.querySelectorAll('#fl-up [data-up]')) { const b = c.querySelector('[role=progressbar]'), t = c.querySelector('[data-uptxt]'); if (!b || !t) continue;
      const n = c.dataset.up, pc = Number(b.getAttribute('aria-valuenow')), tx = t.textContent, a = (window.__st[n] = window.__st[n] || []); here.add(n);
      if (!a.length || a[a.length - 1][1] !== pc || a[a.length - 1][2] !== tx) a.push([now, pc, tx]); }
    for (const [n, a] of Object.entries(window.__st)) if (!here.has(n) && a[a.length - 1][1] !== -1) a.push([now, -1, 'gone']); };
  const mo = new MutationObserver(read); mo.observe(document.querySelector('#flst'), { subtree: true, attributes: true, characterData: true, childList: true });
  window.__stEnd = () => { read(); mo.disconnect(); }; }"""

try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
        c = b.new_context(viewport={"width": 1500, "height": 1400}); c.set_default_timeout(120000)
        pg = c.new_page()
        pg.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/")
        pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.MZLAB_LR !== undefined", timeout=60000)
        pg.evaluate(RECORD)
        pg.set_input_files("#pick", MZ + WIFF)
        wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length >= 4 && !PROGRESSO.busy()", 120000)
        pcs = pg.evaluate("window.__pc")
        print("   bar:", pcs)
        def forward():
            assert pcs, pcs
            for name, v in pcs.items():
                if not name.endswith('.mzML'): continue                                  # the row of a maker's pair is replaced by the rows of its samples
                assert v == sorted(v), (name, v)                                       # forward only
                first = v.index(100) if 100 in v else len(v)
                assert all(x <= 99 for x in v[:first]), (name, v)                         # never 100 before the end of the file (the last row to end is not painted again)
            assert any(len(v) >= 3 for v in pcs.values()), pcs
        step("the bar of each row only goes forward and is not 100 before the end of its file", forward)
        def one_bar():
            assert pg.evaluate("document.querySelectorAll('#up .loadbar').length") == 0, "the card has no bar of its own: the rows carry the progress"
            assert pg.evaluate("[...document.querySelectorAll('#up .prog')].filter(b => !b.closest('.convprog')).length") == 0, "a second bar is left"
        step("one system: no bar in the card", one_bar)
        def texts():
            tx = pg.evaluate("[...window.__tx]"); head = pg.evaluate("[...window.__head]"); print("   texts:", tx, "heads:", head[:3])
            import re
            assert any(t.startswith(("Loading",)) for t in tx), tx
            assert any(re.fullmatch(r"Reading [\d.,\u00a0\u202f ]+ of [\d.,\u00a0\u202f ]+ scans", t) for t in tx), tx      # the scans read of the sample, from the engine
            assert any(re.fullmatch(r"\d+ of \d+", h) for h in head) and all(":" not in h for h in head), head
        step("each row says what it does (Loading, Reading n of m scans) and the head says «k of n»", texts)
        def live():
            assert pg.evaluate("window.__live") == 0, "no aria-live inside the list: only the summary region speaks"
            assert pg.evaluate("document.querySelectorAll('#cvlive[role=status][aria-live=polite]').length") == 1
            assert pg.evaluate("document.getElementById('cvlive').textContent") != ""
        step("one polite region for the summary, none in the rows", live)
        ph = pg.evaluate("window.__ph")
        def weights():
            by = {}
            for name, phase, frac, t in ph: by.setdefault(name, []).append((phase, frac, t))
            for name, ev in by.items():
                fr = [e[1] for e in ev]
                print("   ", name, "events", len(ev), "phases", sorted({e[0] for e in ev}), "last frac", round(fr[-1], 3))
            assert by, "no mzlab-index event"
        step("the readers tell their phases (printed)", weights)
        # five files at once (more than the free builders): every row moves at least every 400 ms while it works; a queued row says so and shows no percent
        c5 = b.new_context(viewport={"width": 1500, "height": 1400}); c5.set_default_timeout(120000)
        p5 = c5.new_page()
        p5.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
        p5.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        p5.goto(f"http://127.0.0.1:{PORT}/")
        p5.wait_for_selector("#drop", timeout=120000); p5.wait_for_function("window.MZLAB_LR !== undefined", timeout=60000)
        p5.evaluate(STALL)
        p5.set_input_files("#pick", FIVE)
        wait_for_js(p5, "document.querySelectorAll('#flist input[data-k=use]').length >= 5 && !PROGRESSO.busy()", 120000)
        p5.evaluate("window.__stEnd()")
        seen = p5.evaluate("window.__st")
        def no_stall():
            assert len(seen) == 5, seen
            for name, v in seen.items():
                print("   ", name, [(t, pc, tx) for t, pc, tx in v])
                for (t, pc, tx), (t2, pc2, tx2) in zip(v, v[1:]):
                    # at 0 % before «Queued» the row was already waiting: the worker, busy with the other files, tells it when it reads the message
                    queued = tx.startswith("Queued") or (pc == 0 and tx2.startswith("Queued"))
                    if tx.startswith("Queued"): assert "%" not in tx, (name, tx)                      # queued: no percent
                    assert queued or pc == 100 or pc2 != pc or t2 - t <= 400, (name, t, pc, tx, t2 - t)      # 100: read, waiting to open
        step("five mzML: no row stays at the same percent for more than 400 ms unless queued", no_stall)
        def loading_views():
            p5.emulate_media(reduced_motion="reduce")
            values = p5.evaluate("""() => {
                const host = document.createElement("div");
                host.className = "tp";
                host.style.width = "280px";
                document.body.append(host);
                PROGRESSO.reset();
                const off = PROGRESSO.mount(host);
                const read = (bar, num) => [bar.getAttribute("aria-valuenow"), num.textContent,
                    !!num.closest('[role=status]')];
                const shared = () => read(host.querySelector(".prog"), host.querySelector("[data-r=pc]"));
                const out = [shared()];
                PROGRESSO.begin("Demo", 100);
                PROGRESSO.set("Demo", .42, "read");
                out.push(shared());
                PROGRESSO.end("Demo");
                out.push(shared());
                off();
                CONVROWS.add("Pending.mzML", "wait");
                host.innerHTML = UPROWS.html();
                const track = host.querySelector(".fl.up .prog");
                out.push(track.offsetWidth > 0 && track.offsetWidth === track.parentElement.clientWidth);
                host.remove();
                document.querySelector("#opening").hidden = false;
                OPEN.msg = "Reading";
                for (const value of [42, null]) {
                    OPEN.pct = value;
                    openingRender();
                    out.push(read(document.querySelector("#opn-bar"), document.querySelector("#opn-pc")));
                }
                return out;
            }""")
            unknown = [None, "", False]
            assert values == [unknown, ["42", "42%", False], ["100", "100%", False], True,
                              ["42", "42%", False], unknown], values
        step("loading indicators keep the full track and show only known percentages outside status", loading_views)
        c5.close()
        assert not errs, errs
        b.close()
finally:
    srv.terminate()
    shutil.rmtree(D, ignore_errors=True)
