"""Step of e2e_shim.py: the first window on a maker's file. While the index of a picked sample (a synthetic full-scan .wiff pair) is still being built (an engine of its own, whose index
build waits after the provisional TIC: MZLAB_SERVE_INDEX_PAUSE_MS), the page shows the TIC and, in the linked spectrum panel under it, the scan at its
apex, read straight from the file (`natscan`, early.rs); a click on the TIC shows the scan there. When the index arrives the same two panels stay, on the
scan clicked, and only their tools change. The browser reaches the engine directly (no route handler: one would answer a request at a time and hold `natscan` behind `lr_index`)."""
import json, math, os, subprocess, tempfile
from pathlib import Path


def run(p, root, dist_port, port, wr, fake_tauri, ua):
    # a full-scan sample with one TIC peak (invented numbers): the first layout of such a file is chromatogram + linked spectrum
    d = Path(tempfile.mkdtemp(prefix="mzlab-first-wiff-")); w = wr.Writer()
    w.sample(1, [("scan", [(100 + k, 50 + k)], 1000.0 * k + 5000.0 * math.exp(-((k - 25) / 4) ** 2), 50.0 + k) for k in range(40)], {"Experiment0/ExperimentHeader": wr.header(15, 30.0)}); w.save(d, "fs")
    serve = root / "target" / "debug" / "examples" / "serve"
    env = {**os.environ, "MZLAB_APP_DIR": tempfile.mkdtemp(prefix="mzlab-first-"), "MZLAB_SERVE_INDEX_PAUSE_MS": "6000"}
    eng = subprocess.Popen([str(serve), str(port), str(d / "fs.wiff"), str(d / "fs.wiff.scan")], stdout=subprocess.PIPE, text=True, env=env)
    pick = []
    for line in eng.stdout:
        if line.startswith("FILE "):
            _, i, name, size = line.split(); pick.append({"id": int(i), "name": name, "size": int(size)})
        if line.startswith("READY"): break
    b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None, args=[f"--host-resolver-rules=MAP mzlab.localhost 127.0.0.1:{port}", "--disable-web-security"])
    try:
        ctx = b.new_context(user_agent=ua, viewport={"width": 1400, "height": 900})
        ctx.add_init_script("window.__NEWRUN = true; window.__PICK = %s;\n" % json.dumps(pick) + fake_tauri)
        q = ctx.new_page(); errs = []; q.on("pageerror", lambda e: errs.append(str(e)[:200]))
        q.goto(f"http://127.0.0.1:{dist_port}/index.html"); q.wait_for_selector("#drop", timeout=120000)
        q.wait_for_function("window.MZLAB_RUST !== undefined && window.MZLAB_DESKTOP === true && typeof E !== 'undefined'", timeout=30000)
        q.evaluate("document.getElementById('drop').click()")
        q.wait_for_function("!!(window.TICPROV && TICPROV.scan() && TICPROV.panels()[1]?._a && TICPROV.panel()._a?.sr)", timeout=60000)      # the scan can arrive before the panel is first drawn
        first = q.evaluate("""(() => { const [p, sp] = TICPROV.panels(), s = p._a.sr[0], h = TICPROV.scan(); window.__early = [p, sp, sp.cv]; let b = 0; for (let i = 1; i < s.y.length; i++) if (s.y[i] > s.y[b]) b = i;
          return { sess: !!S.sess, h, apex: s.x[b], cur: p.cur, type: sp.type, link: sp.link === p.id, wait: sp.el.classList.contains('pre') && sp.el.querySelector('.tbs').inert,
            x: [...s.x] }; })()""")
        assert not first["sess"] and first["type"] == "spec" and first["link"] and first["wait"], f"the scan must be shown before the index, in the linked spectrum panel whose tools wait: {first}"
        assert first["h"]["schema"] == "early_scan/1" and first["h"]["rt"] == first["apex"] == first["cur"], f"the first scan is the one at the apex of the provisional TIC: {first}"
        # a click on the TIC at one third of the trace. The survey changes the panel geometry
        # as it opens, so read both the live canvas bounds and its current axis before each try.
        for _ in range(8):
            q.wait_for_timeout(400)
            at = q.evaluate("""() => {
              const p = TICPROV.panel(), a = p?._a, x = a?.sr?.[0]?.x;
              if (!x?.length) return null;
              const r = p.cv.getBoundingClientRect(), left = a.X(x[0]), right = a.X(x[x.length - 1]);
              return [r.left + left + (right - left) / 3, r.top + r.height / 2];
            }""")
            if not at:
                continue
            q.mouse.click(*at)
            if q.evaluate(f"TICPROV.panel() && TICPROV.panel().cur !== {first['cur']!r}"):
                break
        else:
            raise AssertionError("The provisional WIFF TIC cursor never moved before indexing finished")
        q.wait_for_function(f"TICPROV.scan() && TICPROV.scan().k !== {first['h']['k']}", timeout=30000)
        second = q.evaluate("({ sess: !!S.sess, h: TICPROV.scan(), cur: TICPROV.panel().cur })")
        assert not second["sess"], f"the click was answered only after the index: {second}"
        near = min(first["x"], key=lambda t: abs(t - second["cur"]))
        assert second["h"]["rt"] == near, f"the scan shown is not the nearest to the cursor: {second} {near}"
        q.wait_for_function("!!S.sess && E.panels.some(p => p.type === 'spec' && p._a) && UPBUSY === 0 && OPENNOW.busy() === 0", timeout=180000)
        # the first layout then moves from the point clicked to the scan that was shown, once the index has found it (`resolveSurvey`)
        q.wait_for_function("(() => { const c = E.panels.find(p => p.type === 'chrom'); return E.panels.some(p => p.type === 'spec' && p.link === c.id && p.si != null); })()", timeout=30000)
        got = q.evaluate("""(() => { const c = E.panels.find(p => p.type === 'chrom'), sp = E.panels.find(p => p.type === 'spec' && p.link === c.id);
          return { cur: c.cur, r0: sp && sp.r0, r1: sp && sp.r1, same: c === __early[0] && sp === __early[1] && sp.cv === __early[2], wait: E.panels.some(p => p.el.classList.contains('pre') || p.el.querySelector('.tbs')?.inert), early: !!TICPROV.scan() }; })()""")
        assert abs(got["cur"] - second["h"]["rt"]) <= 1e-4 and got["r0"] < got["cur"] < got["r1"], f"the spectrum of the first layout is not the scan shown before the index: {got} {second}"
        assert got["same"] and not got["wait"] and not got["early"], f"the panels must be the same ones, with their tools on, after the index: {got}"
        assert not errs, errs
    finally:
        b.close(); eng.kill()
