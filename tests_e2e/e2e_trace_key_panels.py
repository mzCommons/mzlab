"""The colour key in the three trace lists the SIM/MRM key did not cover, on the built site with synthetic files only (tools/dati_sintetici.py, tools/wiff_dad_mrm.py):
the MS2 transition select (a swatch strip beside it and a square on each option), the legend of the XIC list (traces and files) and the DAD curves on an MRM panel. Rule under test:
a swatch has the colour and line width of its trace, read from the one `p._look` (or the one line function of dad-mrm.js) the drawing uses, hollow and dimmed while the trace is off, and
hover or focus of a swatch fades the other traces; the first (tallest) row of the chromatogram hover tooltip is tinted in its trace colour. Needs the site (python3 tools/prepara_sito.py). Run from the repo root: python3 tests_e2e/e2e_trace_key_panels.py"""
# covers: tests_e2e/trace_tip.py, mzlab/web/grafici.js, mzlab/web/pannelli.js, mzlab/web/dad-mrm.js, mzlab/web/sim-ui.js, mzlab/web/canali.css, tools/wiff_dad_mrm.py
import re, subprocess, sys, os, tempfile
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from trace_tip import top_row

step = steps = Steps()
def chip(pg, sel):
    """a legend of many entries is a chip that opens the list: open it before an action on an entry"""
    if pg.locator(sel + " .leg .lgc").count() and pg.get_attribute(sel + " .leg .lgc", "aria-expanded") != "true": pg.click(sel + " .leg .lgc")
def away(pg, P):
    """the pointer leaves the legend and the drawing is at rest: the picture taken next is the one without a highlight"""
    pg.mouse.move(5, 5); wait_for_js(pg, "%s._hl == null" % P, timeout=10000); frames(pg, 4)
def need(c, m): c or (_ for _ in ()).throw(AssertionError(m))
# the legend moved to the bottom (or the top) of the panel with its chip open: the rectangles of the panel, the list and the chip
LEGBOX = """([P, low]) => { const p = eval(P), L = p.leg, c = L.querySelector('.lgc'), l = L.querySelector('.lgl'); if (!c) return null;
  if (c.getAttribute('aria-expanded') === 'true') c.click();
  p.el.scrollIntoView({ block: low ? 'end' : 'center', behavior: 'instant' });
  L.style.top = (low ? p.cv.offsetTop + p.cv.offsetHeight - L.offsetHeight - 30 : p.cv.offsetTop + 8) + 'px'; c.click();
  const r = e => { const b = e.getBoundingClientRect(); return { l: b.left, t: b.top, r: b.right, b: b.bottom, h: b.height, sh: e.scrollHeight, ch: e.clientHeight }; };
  const b = l.getBoundingClientRect(), hit = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2);
  return { shown: !!hit && l.contains(hit), n: l.querySelectorAll('.tg').length, up: l.classList.contains('up'), panel: r(p.el), list: r(l), chip: r(c) }; }"""
def legend_inside(pg, P, what):
    """a legend chip near the bottom and near the top of the panel: its list is inside the panel, on the side with room, and scrolls when taller than the room"""
    for low in (True, False):
        d = pg.evaluate(LEGBOX, [P, low])
        need(d, "%s: the legend is not a chip (more than 4 entries needed)" % what)
        q, l = d["panel"], d["list"]
        need(l["l"] >= q["l"] - 1 and l["r"] <= q["r"] + 1 and l["t"] >= q["t"] - 1 and l["b"] <= q["b"] + 1, "%s (%s): the list %s is outside the panel %s" % (what, "low" if low else "high", l, q))
        need(d["shown"], "%s: the list is not painted at its place (clipped by an ancestor): %s" % (what, d))
        need(d["up"] == low, "%s: the list opens on the wrong side (low=%s): %s" % (what, low, d))
        need(l["t"] >= d["chip"]["b"] - 1 or l["b"] <= d["chip"]["t"] + 1, "%s: the list covers its chip: %s" % (what, d))
        pg.mouse.move(5, 5)

D = Path(tempfile.mkdtemp(prefix="trace_key_panels_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_dad_mrm.py"), str(D)], check=True, capture_output=True)
r = Run(port=8877, wd="/tmp/wd_trace_key_panels")
# the colour as the browser computes it, for a swatch (its `color`) and for a trace (its stroke colour)
NORM = "(c => { const e = document.createElement('i'); e.style.color = c; document.body.appendChild(e); const v = getComputedStyle(e).color; e.remove(); return v; })"

try:
    with sync_playwright() as p:
        # ------------------------------------------------------------------ the MS2 transition select
        pg = r.page(p); pg.set_viewport_size({"width": 1400, "height": 1000})
        pg.set_input_files("#pick", [mz("B_MS2-t15")])
        wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=30000)
        pg.click("text=Load data"); ready(pg)
        open_kind(pg, "ms2"); pg.wait_for_selector("select[data-o=tr]", timeout=30000)
        MS = "E.panels.find(q => q.type === 'chrom' && q.tab === 'ms2')"
        ROWS = "(() => { const p = %s, n = %s; return [...p.el.querySelectorAll('.trkey .trk')].map(e => { const s = e.querySelector('.trsw'); return { k: e.dataset.lk, c: getComputedStyle(s).color, d: s.dataset.tw, off: s.classList.contains('off') }; })" % (MS, NORM) + ".map(x => ({ ...x, c: n(x.c) })); })()"
        TRS = "(() => { const p = %s, n = %s; return p._a.sr.map(s => ({ k: s.tk, c: n(s.color), d: String(s.w || 1) })); })()" % (MS, NORM)

        def all_rows():
            pg.select_option("select[data-o=tr]", "__all"); wait_for_js(pg, "%s._a && %s._a.sr.length > 1 && %s.el.querySelectorAll('.trkey .trk').length === %s._a.sr.length" % (MS, MS, MS, MS), timeout=30000)
            rows, trs = pg.evaluate(ROWS), pg.evaluate(TRS)
            need(len(rows) == len(trs) > 1, (rows, trs))
            for t in trs:
                row = next(x for x in rows if x["k"] == t["k"])
                need(row["c"] == t["c"] and row["d"] == t["d"], "swatch %s vs trace %s" % (row, t))
            # the 8-colour palette of #4245 repeats from the 9th trace, with another line width: the colours of the first 8 differ, every (colour, width) pair is its own
            need(len({t["c"] for t in trs[:8]}) == min(8, len(trs)), "the first transitions must differ in colour: %s" % trs)
            need(len({(t["c"], t["d"]) for t in trs}) == len(trs), "the transitions must differ in colour and line width: %s" % trs)
        step("MS2 select, every transition: one swatch per trace with its colour and line width", all_rows)

        def options():
            on = pg.evaluate("[...document.querySelectorAll('select[data-o=tr] option[value*=\">\"]')].map(o => o.textContent.trim()[0])")
            need(on and all(c == "■" for c in on[:len(pg.evaluate(TRS))]), on)
        step("MS2 select, every transition: the options carry a filled square", options)

        def one_row():
            val = pg.evaluate("%s._trs[1].key" % MS)
            pg.select_option("select[data-o=tr]", val); wait_for_js(pg, "%s._a.sr.length === 1" % MS, timeout=30000)
            rows = pg.evaluate(ROWS); need(len(rows) == 1 and rows[0]["k"] == val and not rows[0]["off"], rows)
            need(rows[0]["c"] == pg.evaluate(TRS)[0]["c"], "the swatch is not the trace colour")
            sq = pg.evaluate("[...document.querySelectorAll('select[data-o=tr] option[value*=\">\"]')].map(o => o.textContent.trim()[0])")
            need(sq.count("■") == 1 and sq.count("□") == len(sq) - 1, sq)
            # the colour of the one drawn does not depend on the others: same as in the all-transitions view
            need(rows[0]["c"] == pg.evaluate("(() => { const p = %s, n = %s, l = p._look[%r]; return n(l.c); })()" % (MS, NORM, val)), "look differs")
        step("MS2 select, one transition: its swatch alone, the other options hollow squares", one_row)

        def hover_ms2():
            away(pg, MS); before = pg.evaluate("%s.cv.toDataURL()" % MS)       # at rest, as the XIC and DAD steps: the redraw of the select just changed is not a difference of the hover
            pg.locator("%s" % ".trkey .trk").first.hover()
            wait_for_js(pg, "%s._hl != null" % MS, timeout=10000); frames(pg, 3)
            away(pg, MS)
            need(pg.evaluate("%s.cv.toDataURL()" % MS) == before, "the drawing did not come back after the mouse left")
        step("MS2 select: hover of the key lights its trace, leaving restores the drawing", hover_ms2)

        def none_row():
            pg.select_option("select[data-o=tr]", ""); wait_for_js(pg, "%s.el.querySelectorAll('.trkey').length === 0" % MS, timeout=15000)
        step("MS2 select, none: no key", none_row)

        def ms2_clip():
            pg.select_option("select[data-o=tr]", "__all"); wait_for_js(pg, "%s._a && %s._a.sr.length > 1" % (MS, MS), timeout=30000)
            for w in (1400, 390):
                pg.set_viewport_size({"width": w, "height": 1000}); frames(pg, 4)
                legend_inside(pg, MS, "MS2 chromatogram at %d px" % w)
        step("MS2/SIM legend chip: the list stays inside the panel, up when the legend is low, at 1400 and 390 px", ms2_clip)

        # ------------------------------------------------------------------ the XIC list legend (traces and files)
        pg2 = r.page(p); pg2.set_viewport_size({"width": 1400, "height": 1000})
        pg2.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15")])
        wait_for_js(pg2, "document.querySelectorAll('#flist input[data-k=use]').length >= 2", timeout=60000)
        pg2.click("text=Load data"); ready(pg2); open_kind(pg2, "full")
        XP = "E.panels.find(q => q.type === 'xic')"
        pg2.evaluate("openXic(null)"); pg2.fill("#xic-mz", "229.1"); pg2.click("#xic-go"); ready(pg2); wait_for_js(pg2, "!!%s && !!%s._a" % (XP, XP), timeout=60000)
        pg2.evaluate("(() => { const p = %s; addTrace(p, 305.0); E.files.forEach(f => { f.vis = true; }); renderFileList(); ctl(p); draw(p); })()" % XP)
        wait_for_js(pg2, "%s._a.sr.length >= 4" % XP, timeout=60000)
        LEG = "(() => { const p = %s, n = %s; return { rows: [...p.leg.querySelectorAll('[data-lk]')].map(e => { const s = e.querySelector('.trsw'); return { k: e.dataset.lk, c: s && getComputedStyle(s).color && n(getComputedStyle(s).color), d: s && s.dataset.tw, off: !!s && s.classList.contains('off') }; }), tr: p._a.sr.map(s => ({ k: s.tk, f: s.tf, c: n(s.color), d: String(s.w || 1) })) }; })()" % (XP, NORM)

        def xic_leg():
            d = pg2.evaluate(LEG); need(len(d["rows"]) == 4, d)    # 2 traces + 2 files: up to 4 entries the legend is not a chip
            for t in d["tr"]:
                row = next((x for x in d["rows"] if x["k"] == t["k"]), None)
                need(row is not None and row["d"] == t["d"], "trace entry %s vs trace %s" % (row, t))
                need(next(x for x in d["rows"] if x["k"] == t["f"])["c"] == t["c"], "the trace %s has not the colour of its file: %s" % (t, d["rows"]))
            files, ions = ([x for x in d["rows"] if x["k"].startswith(c)] for c in "ft")
            need(len(files) == 2 and files[0]["c"] != files[1]["c"] and not {x["c"] for x in files} & {x["c"] for x in ions}, "the files differ in colour and no trace entry repeats one: %s" % d["rows"])
            need(len({x["d"] for x in ions}) == 2, "the traces must differ in line width: %s" % ions)
            need(all(not x["off"] for x in d["rows"]), d["rows"])
        step("XIC legend of two files: a file entry has the colour of its traces, a trace entry their line width", xic_leg)

        step("XIC hover tooltip: the tallest series row is highlighted, no trace changes width, tint and text are readable", lambda: top_row(pg2, XP, "XIC"))

        def xic_off():
            PN = ".pnl:has(.leg .tg[data-lk^=t])"
            chip(pg2, PN); pg2.locator(".leg .tg[data-lk^=t]").first.click(); frames(pg2, 3)
            d = pg2.evaluate(LEG); need(sum(x["off"] for x in d["rows"] if x["k"].startswith("t")) == 1, d["rows"])
            chip(pg2, PN); pg2.locator(".leg .tg[data-lk^=t]").first.click(); frames(pg2, 3)
        step("XIC legend: a hidden trace shows a hollow dimmed swatch", xic_off)

        def xic_hover():
            away(pg2, XP); before = pg2.evaluate("%s.cv.toDataURL()" % XP)
            chip(pg2, ".pnl:has(.leg .tg[data-lk^=t])"); pg2.locator(".leg .tg[data-lk^=t]").nth(1).hover()
            wait_for_js(pg2, "%s._hl != null" % XP, timeout=10000); frames(pg2, 3)
            need(pg2.evaluate("%s.cv.toDataURL()" % XP) != before, "hovering an entry did not change the drawing")
            pg2.mouse.move(5, 5); wait_for_js(pg2, "%s._hl == null" % XP, timeout=10000); frames(pg2, 3)
            need(pg2.evaluate("%s.cv.toDataURL()" % XP) == before, "the drawing did not come back")
        step("XIC legend: hover of an entry fades the other traces, leaving restores the drawing", xic_hover)

        def xic_clip():
            pg2.evaluate("(() => { const p = %s; addTrace(p, 400.0); ctl(p); draw(p); })()" % XP); frames(pg2, 3)
            for w in (1400, 390):
                pg2.set_viewport_size({"width": w, "height": 1000}); frames(pg2, 4)
                legend_inside(pg2, XP, "XIC at %d px" % w)
        step("XIC legend chip: the list stays inside the panel, up when the legend is low, at 1400 and 390 px", xic_clip)

        # ------------------------------------------------------------------ the DAD curves on an MRM panel
        pg3 = r.page(p); pg3.set_viewport_size({"width": 1400, "height": 1000})
        pg3.set_input_files("#pick", [str(D / "dadmrm.wiff"), str(D / "dadmrm.wiff.scan")])
        wait_for_js(pg3, "document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=90000)
        pg3.click("text=Load data"); ready(pg3); open_first(pg3)
        pg3.click("#np-mrm"); wait_for_js(pg3, "E.panels.some(q => q.type === 'mrm' && q._a)", timeout=60000)
        MR = "E.panels.find(q => q.type === 'mrm')"
        pg3.evaluate("(() => { const p = %s; p.overlay = 'twc'; draw(p); })()" % MR)
        wait_for_js(pg3, "%s.leg.querySelectorAll('[data-lk^=twc]').length >= 1" % MR, timeout=60000)

        def twc_key():
            d = pg3.evaluate("(() => { const p = %s, n = %s, s = p.leg.querySelector('[data-lk^=twc] .trsw'); return { c: n(getComputedStyle(s).color), d: s.dataset.tw, f: n(E.files.find(f => f.pda).color), off: s.classList.contains('off') }; })()" % (MR, NORM))
            need(d["c"] == d["f"] and d["d"] == "0.65" and not d["off"], d)
        step("DAD curves: the legend entry has the colour and line width of the curve", twc_key)

        def twc_off():
            pg3.locator(".leg [data-lk^=twc]").first.click(); frames(pg3, 3)
            need(pg3.evaluate("%s.leg.querySelector('[data-lk^=twc] .trsw').classList.contains('off')" % MR), "hidden curve must show a hollow swatch")
            pg3.locator(".leg [data-lk^=twc]").first.click(); frames(pg3, 3)
        step("DAD curves: hiding the curve gives a hollow dimmed swatch", twc_off)

        def twc_hover():
            away(pg3, MR); before = pg3.evaluate("%s.cv.toDataURL()" % MR)
            pg3.locator(".leg [data-lk^=twc]").first.hover()
            wait_for_js(pg3, "%s._hl != null" % MR, timeout=10000); frames(pg3, 3)
            need(pg3.evaluate("%s.cv.toDataURL()" % MR) == before, "hovering the entry of a lone curve changed the drawing (no width change, nothing to fade)")
            pg3.mouse.move(5, 5); wait_for_js(pg3, "%s._hl == null" % MR, timeout=10000); frames(pg3, 3)
        step("DAD curves: hover of the entry of the only curve changes no line width", twc_hover)

        # several files in one MRM panel with the DAD curve: 13 entries, a chip
        pg4 = r.page(p); pg4.set_viewport_size({"width": 1400, "height": 1000})
        pg4.set_input_files("#pick", [str(D / "dadmrm.wiff"), str(D / "dadmrm.wiff.scan")] + [mz("B_MRM-t%d" % t) for t in (0, 5, 10, 15)])
        wait_for_js(pg4, "document.querySelectorAll('#flist input[data-k=use]').length >= 5", timeout=90000)
        pg4.click("text=Load data"); ready(pg4); open_first(pg4)
        pg4.click("#np-mrm"); wait_for_js(pg4, "E.panels.some(q => q.type === 'mrm' && q._a)", timeout=60000)
        M4 = "E.panels.find(q => q.type === 'mrm')"
        pg4.evaluate("(() => { E.files.forEach(f => { f.vis = true; }); renderFileList(); const p = %s; ctl(p); draw(p); })()" % M4); frames(pg4, 4)
        pg4.evaluate("(() => { const p = %s; p.overlay = 'twc'; draw(p); })()" % M4)
        wait_for_js(pg4, "%s.leg.querySelectorAll('[data-lk^=twc]').length >= 1 && %s.leg.querySelector('.lgc')" % (M4, M4), timeout=60000)

        def mrm_clip():
            for w in (1400, 390):
                pg4.set_viewport_size({"width": w, "height": 1000}); frames(pg4, 4)
                legend_inside(pg4, M4, "MRM with the DAD curve at %d px" % w)
        step("MRM and DAD legend chip: the list stays inside the panel, up when the legend is low, at 1400 and 390 px", mrm_clip)

        def mrm_tip():
            pg3.evaluate("(() => { const p = %s; p.overlay = null; draw(p); })()" % MR); frames(pg3, 4)
            # one file, one trace on the selected panel: the reading is in the panel bar and the box stays hidden (grafici.js putHover); on a panel that is not the selected one the box stays
            n = pg3.evaluate("(() => { const o = E.panels.find(q => q !== %s && q.el); if (o) setActive(o); return !!o; })()" % MR); assert n, "a second panel to select"
            pg3.evaluate("%s.cv.scrollIntoView({ block: 'center' })" % MR); frames(pg3, 2)
            x, y = pg3.evaluate("(() => { const p = %s, q = p.cv.getBoundingClientRect(), a = p._a; return [q.left + a.X((a.x0 + a.x1) / 2), q.top + a.H / 2]; })()" % MR)
            pg3.mouse.move(x - 9, y); pg3.mouse.move(x, y); wait_for_js(pg3, "!%s.tip.hidden" % MR, timeout=10000)
            t = pg3.evaluate("%s.tip.innerText.trim()" % MR); need(re.fullmatch(r"\d+\.\d\d min", t), "one file, one trace: the box holds the time alone, not %r" % t)
            # five files ticked: the box names them, the tallest first
            pg4.set_viewport_size({"width": 1400, "height": 1000}); pg4.evaluate("(() => { const p = %s; p.overlay = null; draw(p); })()" % M4); frames(pg4, 4)
            top_row(pg4, M4, "MRM")
        step("MRM hover tooltip: the tallest series row is highlighted, no trace changes width, tint and text are readable", mrm_tip)
        step("no page error", lambda: (lambda e: e and (_ for _ in ()).throw(AssertionError(e)))([x for x in r.errs if x[0] == "pageerror"]))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
