"""Sample time from a SIM file name or a manual edit belongs in the tables, grouping and CSV.
The sidebar keeps the name and role without repeating a time. Uses synthetic SIM data from tools/wiff_sim.py.
Run from the repo root: python3 tests_e2e/e2e_sample_time.py"""
# covers: mzlab/web/integrazioni-manuali.js, mzlab/web/explore.js, mzlab/web/ordine.js, mzlab/web/ruoli-carica.js, crates/mzlab-core/src/samples/names.rs, tools/wiff_sim.py
import subprocess, sys, os, tempfile
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib
from lib import *
lib.AUTO_TIMES = False       # the times must come from the names, not from the helper that fills the missing ones

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))

D = Path(tempfile.mkdtemp(prefix="sim_tempo_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_sim.py"), str(D)], check=True, capture_output=True)
r = Run(port=8933, wd="/tmp/wd_tempo")
def need(c, m): c or (_ for _ in ()).throw(AssertionError(m))
WANT = {"blk 90-10": None, "RET t0 (2)": 0, "RET 3h_2": 180, "RET 8h (2)": 480, "PERM 3h": 180, "H20 demi": None}
# Include bare text as well as abbr tags so we catch both sidebar time formats.
META = """Object.fromEntries([...document.querySelectorAll('#flst .fl[data-k]')].map(e => {
    const m = e.querySelector('.fmeta').cloneNode(true);
    m.querySelectorAll('.pol, .mk, .provvisorio, .pr-tog').forEach(n => n.remove());
    return [e.querySelector('.nm').textContent, m.textContent.trim()];
}))"""
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [D / "sim_tempo.wiff", D / "sim_tempo.wiff.scan"]); pg.click("text=Load data"); ready(pg); wait_for_js(pg, "E.files.length >= %d && E.files.every(f => f.sim > 0)" % len(WANT), timeout=120000)
        wait_for_js(pg, "document.querySelectorAll('#flst .fl[data-k] .nm').length >= %d && ST.files.every(f => f.prop)" % len(WANT), timeout=30000)
        def proposed():
            got = pg.evaluate("Object.fromEntries(E.files.map(f => [f.label, f.time ?? null]))")
            for name, minutes in WANT.items():
                need(got.get(name) == minutes, (name, got.get(name), minutes))
        step("the engine reads t0, 3h and 8h from the names and nothing from H20 or 90-10", proposed)
        def sidebar():
            got = pg.evaluate(META)
            for name in WANT:
                need(got.get(name) == ("blk" if name == "blk 90-10" else ""), (name, got))
            need(pg.evaluate("(() => { const a = document.querySelector('#flst .fl small abbr.ftag'); return !!a && getComputedStyle(a).textDecorationLine === 'none'; })()"), "plain blank tag")
        step("the sidebar keeps the whole sample name and blank role without adding a time", sidebar)
        def table():
            vals = pg.evaluate("Object.fromEntries([...document.querySelectorAll('#flist input[data-k=time]')].map(i => [ST.files[+i.dataset.i].name.replace(/\\.mzML$/, ''), [i.value, i.classList.contains('guess')]]))")
            need(vals["RET 3h_2"] == ["180", True] and vals["RET t0 (2)"] == ["0", True] and vals["PERM 3h"][0] == "180", vals)
            need(vals["H20 demi"][0] == "", vals["H20 demi"])
        step("the table shows the proposed time in yellow, empty for H20", table)
        def group():
            ans = pg.evaluate("loadScript('groups.js').then(() => GROUPS.vars())")
            v = [x for x in ans["variables"] if x["id"] == "time"]
            need(v, [x["id"] for x in ans["variables"]])
            labels = {x["label"]: len(x["files"]) for x in v[0]["values"]}
            need(labels == {"t0": 1, "3h": 2, "8h": 1}, labels)
        step("Group by offers the time", group)
        def override():
            drawer(pg, "stat"); wait_for_js(pg, "[...document.querySelectorAll('#cmp-tab input[data-m=time]')].some(i => i.offsetWidth > 0)", 8000)
            box = lambda n: pg.locator("#cmp-tab input[data-m=time][data-f='%s.mzML']" % n)
            box("H20 demi").fill("90"); box("H20 demi").press("Tab")
            wait_for_js(pg, "E.files.find(f => f.label === 'H20 demi').time === 90")
            sidebar()
            box("RET 3h_2").fill(""); box("RET 3h_2").press("Tab")
            wait_for_js(pg, "E.files.find(f => f.label === 'RET 3h_2').time == null")
            sidebar()
        step("typing or clearing a sample time leaves the sidebar free of time tags", override)
        def unit():
            sel = lambda u: (pg.select_option("#cmp-tu", u), wait_for_js(pg, "tunitGet() === '%s'" % u))
            for u, values in (("h", ["3", "8", "1.5", "0"]), ("min", ["180", "480", "90", "0"])):
                sel(u)
                got = [pg.input_value("#cmp-tab input[data-m=time][data-f='%s.mzML']" % n)
                       for n in ("PERM 3h", "RET 8h (2)", "H20 demi", "RET t0 (2)")]
                need(got == values, (u, got))
                sidebar()
        step("changing the time unit updates the sample table and leaves the sidebar unchanged", unit)
        def manint():
            drawer(pg)
            pg.click("#flst .fl >> text=PERM 3h"); wait_for_js(pg, "E.files.some(f => f.vis && !f.gone)", 30000)
            pg.click("#np-mrm"); wait_for_js(pg, "E.panels.some(p => p.type === 'mrm' && p._a)", timeout=60000)
            pg.evaluate("(() => { E.browse = false; E.files.forEach(f => { f.vis = true; }); const p = E.panels.find(q => q.type === 'mrm'); p.tr = ''; draw(p); })()")
            wait_for_js(pg, "(() => { const p = E.panels.find(q => q.type === 'mrm' && q._a); return !!p && new Set(p._a.sr.map(s => s.k)).size === E.files.length; })()", timeout=60000)
            for n in ("PERM 3h", "RET t0 (2)", "H20 demi", "RET 3h_2"):      # the last two: a time typed above, a time emptied above
                pg.evaluate("n => { const p = E.panels.find(q => q.type === 'mrm' && q._a); const f = E.files.find(x => x.label === n); addInt(p, p._a.sr.filter(x => x.k === f.k)[0], 1.0, 1.3, false); }", n)
            wait_for_js(pg, "document.querySelectorAll('#manint tbody tr[data-org=manual]').length === 4", 60000)
            col = lambda: pg.evaluate("Object.fromEntries([...document.querySelectorAll('#manint tbody tr[data-org=manual]')].map(r => [r.children[1].textContent, r.children[2].textContent]))")
            need(col() == {"PERM 3h": "3h", "RET t0 (2)": "t0", "H20 demi": "90min", "RET 3h_2": ""}, col())
            need(pg.evaluate("document.querySelector('#manint thead th:nth-child(3)').textContent") == pg.evaluate("I18N.t('canali.manint.h.time')"), "the Time header sits after the sample")
            pg.evaluate("document.querySelector('#manint').scrollIntoView()")
            with pg.expect_download() as d: pg.click("#manint [data-dl]")
            rows = Path(d.value.path()).read_text(encoding="utf-8").strip().split("\n")
            head = rows[0] if not rows[0].startswith("# mzLab ") else rows[1]
            need(head.split(",")[:3] == ["channel", "sample", "time_min"], head)
            tm = {l.split(",")[1]: l.split(",")[2] for l in rows if l.split(",")[1:2] and l.startswith(("253", "251", "2"))}
            need(tm.get("PERM 3h") == "180" and tm.get("RET t0 (2)") == "0" and tm.get("H20 demi") == "90" and tm.get("RET 3h_2") == "", tm)      # minutes in the file, tags only on screen
            drawer(pg, "stat"); wait_for_js(pg, "[...document.querySelectorAll('#cmp-tab input[data-m=time]')].some(i => i.offsetWidth > 0)", 8000)
            pg.locator("#cmp-tab input[data-m=time][data-f='H20 demi.mzML']").fill("30"); pg.keyboard.press("Tab")
            wait_for_js(pg, "[...document.querySelectorAll('#manint tbody tr[data-org=manual]')].some(r => r.children[1].textContent === 'H20 demi' && r.children[2].textContent === '30min')", 30000)
        step("the Integrations table shows the time of each sample, in minutes in the CSV, and follows an edit of the sample table", manint)
        def views():
            # the Files panel, the sample table and the loading table are painted from the same state: every edit shows in all of them at once
            pg.evaluate("document.activeElement && document.activeElement.blur()")
            drawer(pg, "stat"); wait_for_js(pg, "!!document.querySelector('#cmp-tab')", 8000)
            cmp_names = "[...document.querySelectorAll('#cmp-tab tbody tr td:first-child')].map(td => td.textContent.replace(/^\\s*\\d+\\s*/, '').trim())"
            side = "[...document.querySelectorAll('#flst .fl .nm')].map(e => e.textContent)"
            # role: set in the sample table -> tag in the panel and role in the loading table
            pg.select_option("#cmp-tab select[data-m=type][data-f='PERM 3h.mzML']", "blank")
            wait_for_js(pg, "[...document.querySelectorAll('#flst .fl')].some(e => e.querySelector('.nm').textContent === 'PERM 3h' && [...e.querySelectorAll('small abbr.ftag')].some(a => a.textContent === 'blk'))", 8000)
            need(pg.evaluate("RUOLI.roleOf(ST.files.find(f => f.name === 'PERM 3h.mzML'))") == "blank", "the loading table did not take the role")
            # rename: from the panel -> sample table
            drawer(pg); pg.locator("#flst .fl .nm", has_text="RET t0 (2)").click(button="right"); pg.locator("#ctx div", has_text="Rename").click(); pg.wait_for_selector("#askin")
            pg.fill("#askin", "Renamed sample"); pg.keyboard.press("Enter")
            wait_for_js(pg, "%s.includes('Renamed sample')" % cmp_names, 8000)
            need("Renamed sample" in pg.evaluate(side), pg.evaluate(side))
            # group: Group by time in the panel -> the sample table shows the group tag at once
            pg.evaluate("GROUPS.by({by: 'time'})")
            wait_for_js(pg, "[...document.querySelectorAll('#cmp-tab .ftag')].length > 0", 8000)
            need(pg.evaluate("[...document.querySelectorAll('#cmp-tab .ftag')].map(e => e.textContent).every(t => E.files.some(f => f.ugrp === t))"), "the group tags of the table differ from the panel")
            # delete: the x of the panel -> gone from the sample table and the loading table
            n0 = len(pg.evaluate(cmp_names)); drawer(pg); pg.locator("#flst .fl", has_text="RET 8h (2)").locator(".fl-x").dispatch_event("click")
            wait_for_js(pg, "!%s.includes('RET 8h (2)')" % cmp_names, 8000)
            need(len(pg.evaluate(cmp_names)) == n0 - 1 and "RET 8h (2)" not in pg.evaluate(side), pg.evaluate(cmp_names))
            need(pg.evaluate("![...document.querySelectorAll('#flist tbody tr')].some(r => r.textContent.includes('RET 8h (2)') && r.querySelector('input[data-k=use]').checked)"), "the loading table still lists the deleted file as open")
        step("role, rename, group, delete and time unit show at once in the Files panel, the sample table and the loading table", views)
        step("no page error", lambda: (lambda e: e and (_ for _ in ()).throw(AssertionError(e)))([x for x in r.errs if x[0] == "pageerror"]))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
bad = [s for s in steps if s[1] != "ok"]
for s in steps: print(s)
sys.exit(1 if bad else 0)
