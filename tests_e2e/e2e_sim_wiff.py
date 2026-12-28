"""The manual integrations of SIM traces on the built site with the Rust engine (synthetic SIM .wiff of tools/wiff_sim.py, `sim3`: a blank and three named
samples, seven ions at a 0.8 s cycle, an isomer pair in one channel; no laboratory data): dragging the pair with an msconvert log opens four files (the
log is skipped with a note); windows integrated on the ion traces fill the card «Integrations» under the chart (collapsible and remembered,
height of its rows up to a cap, then a scroll with a sticky header, nothing above it moves), one row per window grouped by channel, each with a name the user types; the card, its CSV
export, the engine's sum rows and «Copy table» (tab-separated) are the bytes of `mzlab-cli peak table` on the same .wiff and windows (after the provenance line);
a row's Delete removes the integration; «Split at valleys» (V) proposes the engine's drop line (`mzlab-cli peak split`), moved by mouse, keys and finger and
confirmed into one row per part; a window drawn on one sample is applied to the other samples chosen in the left panel, measured on each by the engine, with a row of the table; the channels of a sample equal `mzlab-cli file channels`. The copy whose .wiff.scan is cut at 60 % measures the
points before the cut. Needs the site and the .wasm (python3 tools/prepara_sito.py) and cargo for the CLI. Run from the repo root: python3 tests_e2e/e2e_sim_wiff.py"""
# covers: mzlab/web/integrazioni-manuali.js, mzlab/web/integra-segue.js, mzlab/web/integra-valli.js, mzlab/web/sim-ui.js, tools/wiff_sim.py
import json, re, shutil, subprocess, sys, os, tempfile
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from cli_cmd import cli_command

step = steps = Steps()

if not shutil.which("cargo"):
    print("SKIP cargo is needed for mzlab-cli peak table"); sys.exit(0)
D = Path(tempfile.mkdtemp(prefix="sim_wiff_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_sim.py"), str(D)], check=True, capture_output=True)
(D / "sim3.wiff.log").write_text("msconvert log (synthetic)\n")
TRUE = json.loads((D / "sim3.json").read_text())
CLI = cli_command()      # the release binary tools/verifica.py builds once before the tests: a `cargo run` inside the 150 s of the CI job would rebuild for minutes
def cli(*a, code=0):
    r = subprocess.run(CLI + [str(x) for x in a], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert r.returncode == code, (a[:2], r.returncode, r.stderr[-300:])
    return r.stdout
CHANNELS = json.loads(cli("file", "channels", D / "sim3.wiff"))
throw = lambda m: (_ for _ in ()).throw(AssertionError(m))
OWN = '#manint tbody tr[data-org="manual"]'          # the rows of the windows drawn by hand; the others are what the engine applied from them to the samples shown
SHOWN = "(() => { const c = document.querySelector('#manint'); return !!c && !c.hidden && c.querySelectorAll('tbody tr[data-org=manual]').length === %d; })()"
OWN_ROW0 = "document.querySelector('" + OWN + "')"
own = lambda n, rest="": f'{OWN} >> nth={n - 1}' + (f" >> {rest}" if rest else "")          # the n-th (from 1) own row, then what is inside it (Playwright selector)
ownjs = lambda n, rest: f"[...document.querySelectorAll('{OWN} {rest}')][{n - 1}]"          # the same as a JS expression

# integrates the window [a, b] (min) of ion `ion` (place in the list of ions) of sample `name` on the SIM panel, as a drag of the user ends (addInt, no copy to other panels)
INTEG = """([name, ion, a, b, bm]) => { const p = E.panels.find(q => q.type === 'mrm' && q._a);
  const f = E.files.find(x => x.label === name || x.file.startsWith(name + '.')); const s = p._a.sr.filter(x => x.k === f.k)[ion];
  addInt(p, s, a, b, false); if (bm) { const it = p.ints[p.ints.length - 1], q = bm === "zero" ? "zero" : "curve"; it.snap = { a: q, b: q }; it.st = E.seq++; draw(p); } return s.key; }"""
# the trace key of ion `ion` of sample `name` on the SIM panel
SKEY = """([name, ion]) => { const p = E.panels.find(q => q.type === 'mrm' && q._a); const f = E.files.find(x => x.label === name || x.file.startsWith(name + '.')); return p._a.sr.filter(x => x.k === f.k)[ion].key; }"""
# the anchor buttons (.iep) of integration `id` on the SIM panel: [end, x, y, mode, hidden] in page pixels
ANCH = """id => E.panels.find(q => q.type === 'mrm' && q._a)._ep.filter(b => b._it.id === id).map(b => { const r = b.getBoundingClientRect(); return [b._e, r.x + r.width / 2, r.y + r.height / 2, b.dataset.m, b.hidden, r.width, r.height]; })"""
REC = "id => { const i = E.panels.find(q => q.type === 'mrm').ints.find(x => x.id === id); return i && JSON.parse(JSON.stringify({ snap: i.snap, my: i.my || null, bm: i.bm, bl: i.bl || null, st: i.st || 0, a: i.a, b: i.b })); }"

def manual(st, files, sums=False, times=True, code=0):
    # the page numbers the files it sends; the CLI reads every sample of the .wiff, the blank first
    order = [n[:-5] for n in st["names"]]
    ws = [{**x, "file": TRUE["campioni"].index(order[x["file"]])} for x in json.loads(st["windows"])]
    w = D / "windows.json"; w.write_text(json.dumps(ws))
    tm = D / "times.json"; tm.write_text(json.dumps(st["times"]))      # the time points the page shows (the sample table), as the CLI reads them
    return cli("peak", "table", *files, "--windows", str(w), *(["--times", str(tm)] if times else []), *(["--sums"] if sums else []), code=code)

def download(pg):
    with pg.expect_download() as d:
        pg.click("#manint [data-dl]")
    text = Path(d.value.path()).read_text(encoding="utf-8")
    return text.split("\n", 1)[1] if text.startswith("# mzLab ") else text

def all_ions(pg):
    pg.evaluate("(() => { E.browse = false; E.files.forEach(f => { f.vis = true; }); const p = E.panels.find(q => q.type === 'mrm'); p.tr = ''; draw(p); })()")
    wait_for_js(pg, "(() => { const p = E.panels.find(q => q.type === 'mrm' && q._a); return !!p && new Set(p._a.sr.map(s => s.k)).size === E.files.length; })()", timeout=60000)

r = Run(port=8876, wd="/tmp/wd_sim_wiff")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.context.grant_permissions(["clipboard-read", "clipboard-write"])
        stage(pg, [D / "sim3.wiff", D / "sim3.wiff.scan", D / "sim3.wiff.log"]); pg.click("text=Load data"); ready(pg); wait_for_js(pg, "E.files.length >= 4", timeout=120000)
        open_first(pg)
        pg.click("#np-mrm"); wait_for_js(pg, "E.panels.some(p => p.type === 'mrm' && p._a)", timeout=60000)
        all_ions(pg)
        pk = TRUE["picchi"]
        def rows():
            need = lambda c, m: c or throw(m)
            pg.evaluate(INTEG, ["Sample_C", 0, pk[3][0][0] - 0.15, pk[3][0][0] + 0.15, None])
            pg.evaluate(INTEG, ["Sample_A", 0, pk[1][0][0] - 0.15, pk[1][0][0] + 0.15, "edges"])
            pg.evaluate(INTEG, ["Sample_B", 2, pk[2][2][0] - 0.15, pk[2][2][0] + 0.15, None])
            wait_for_js(pg, SHOWN % 3, timeout=60000)
            cells = pg.evaluate("[...document.querySelectorAll('" + OWN + "')].map(r => [...r.children].slice(0, 4).map(c => c.textContent))")
            need(cells == [["253.1", "Sample_A", "10min", ""], ["253.1", "Sample_C", "30min", ""], ["251.1", "Sample_B", "20min", ""]], cells)   # channel, sample, time (the file times of the sim3 samples), name
            heads = pg.evaluate("[...document.querySelectorAll('#manint thead th')].slice(0, 9).map(c => c.textContent)")
            want = [pg.evaluate("k => I18N.t('canali.manint.h.' + k)", k) for k in ("channel", "sample", "time", "label", "apex", "area", "start", "end", "height")]
            need(heads == want, ("columns: channel, sample, time, name, apex, area, start, end, height", heads))
            need(pg.evaluate("document.querySelector('#manint h3').textContent") == pg.evaluate("I18N.t('canali.manint.title', {n: 8})"), "title counts every row: 3 drawn, 5 applied (4 samples, 2 channels)")
            need(pg.evaluate("[...document.querySelectorAll('#manint tbody button')].every(b => b.getBoundingClientRect().height >= 24 && b.getAttribute('aria-label'))"), "24 px, named")
        step("windows on the ion traces fill the card, grouped by channel then sample", rows)
        PNL = "(() => { const r = E.panels.find(q => q.type === 'mrm' && q._a).el.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; })()"
        WRAP = "(() => { const r = document.getElementById('manint-b').getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; })()"
        def card_layout():
            need = lambda c, m: c or throw(m)
            need(pg.evaluate("(() => { const a = document.getElementById('dpanels').getBoundingClientRect(), b = document.getElementById('manint').getBoundingClientRect(); return b.top >= a.bottom - 1; })()"), "under the panels")
            need(not pg.evaluate("!!document.querySelector('#manint p, #manint caption, #manint [data-sums], #manint label:not(.manint-opt label)')"), "no helper line, no sums")
            tg = pg.evaluate("(() => { const b = document.querySelector('#manint .manint-tg'), d = document.getElementById(b.getAttribute('aria-describedby')); return [b.getAttribute('aria-expanded'), b.getAttribute('aria-controls'), b.title, d.textContent, d.classList.contains('sr-only'), document.getElementById('manint-b').getAttribute('aria-describedby')]; })()")
            note = pg.evaluate("I18N.t('canali.manint.note')")
            need(tg == ["true", "manint-b", note, note, True, "manint-d"], tg)
            ic = pg.evaluate("[...document.querySelectorAll('#manint .manint-head .manint-ic:not(.manint-xl)')].map(b => { const r = b.getBoundingClientRect(); return [b.matches('[data-dl]') || b.matches('[data-copy]'), b.getAttribute('aria-label') === b.title && !!b.title, !b.textContent.trim(), r.width >= 24 && r.height >= 24]; })")
            need(len(ic) == 2 and all(all(x) for x in ic), ic)
            need(pg.evaluate("getComputedStyle(document.querySelector('#manint thead th')).position") == "sticky", "sticky header")
            p0, w0 = pg.evaluate(PNL), pg.evaluate(WRAP)
            c = pk[3][0][0]
            for i in range(6): pg.evaluate(INTEG, ["Sample_C", 1, c - 0.15 + 0.4 * i, c + 0.15 + 0.4 * i, None])      # apart: an overlapping window replaces the one under it
            wait_for_js(pg, SHOWN % 9, timeout=60000)
            need(pg.evaluate(PNL) == p0 and pg.evaluate(WRAP)[3] > w0[3], ("the chart does not move, the table grows with its rows", p0, w0, pg.evaluate(PNL), pg.evaluate(WRAP)))   # height = rows (e2e_manint_layout.py has the numbers)
            pg.set_viewport_size({"width": 1500, "height": 360})      # a short window: 9 rows (about 280 px) exceed 60 % of it, so the table scrolls inside
            sc = pg.evaluate("(() => { const w = document.getElementById('manint-b'); w.scrollTop = w.scrollHeight; const r = w.querySelector('thead th').getBoundingClientRect(); return [w.scrollHeight > w.clientHeight, Math.abs(r.top - w.getBoundingClientRect().top) < 3]; })()")
            need(sc[0] and sc[1], ("scrolls under a sticky header once capped", sc))
            pg.set_viewport_size({"width": 1500, "height": 2200})
            pg.click("#manint .manint-tg")
            need(pg.evaluate("[document.getElementById('manint-b').hidden, document.querySelector('#manint .manint-tg').getAttribute('aria-expanded'), localStorage.getItem(NOMI.KEY('manint.open'))]") == [True, "false", "0"], "closed and remembered")
            need(pg.evaluate(PNL) == p0, "closing moves nothing above")
            pg.evaluate("(() => { const p = E.panels.find(q => q.type === 'mrm' && q._a); delInts(p, p.ints.slice(3)); })()")
            wait_for_js(pg, SHOWN % 3, timeout=60000)
            need(pg.evaluate("document.getElementById('manint-b').hidden"), "a redraw keeps it closed")
            pg.evaluate("(() => { const p = E.panels.find(q => q.type === 'mrm' && q._a); delInts(p, p.ints.slice()); })()")
            wait_for_js(pg, "document.querySelector('#manint').hidden", timeout=60000)
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, SHOWN % 3, timeout=60000)
            need(not pg.evaluate("document.getElementById('manint-b').hidden"), "integrations after none open the card")
            pg.focus("#manint .manint-tg"); pg.keyboard.press("Enter"); need(pg.evaluate("document.getElementById('manint-b').hidden"), "Enter closes")
            pg.keyboard.press(" "); need(not pg.evaluate("document.getElementById('manint-b').hidden"), "Space opens")
        step("the card sits under the chart: collapsible, remembered, icon buttons, height of its rows up to a cap, then a scroll with a sticky header, nothing above it moves", card_layout)
        def parity():
            st = pg.evaluate("MANINT.state()")
            files = [D / "sim3.wiff"]
            want = manual(st, files)
            assert st["csv"] == want, (st, want)
            assert download(pg) == want
            pg.click("#manint [data-copy]")
            wait_for_js(pg, "!!document.querySelector('.areacopied.show')", timeout=10000)
            assert pg.evaluate("document.querySelector('.areacopied').textContent") == pg.evaluate("I18N.t('int.copy.done')")
            got = pg.evaluate("navigator.clipboard.readText()")
            assert got.startswith("# mzLab ") and got.split("\n", 1)[1] == want.replace(",", "\t"), got
            sums = pg.evaluate("s => fetch(`api/manint?k=${s.ks.join(',')}&sums=1&w=${encodeURIComponent(s.windows)}`).then(r => r.text())", st)
            assert sums == manual(st, files, sums=True, times=False) and sums.count(",sum,") == 2, sums
        step("the table, its CSV and the engine's sums are the bytes of mzlab-cli peak table", parity)
        def row_actions():
            need = lambda c, m: c or throw(m)
            actions = pg.evaluate("""() => [...document.querySelectorAll('#manint tbody tr[data-go]')].map(r => [
                r.dataset.org, r.tabIndex, !!r.getAttribute('aria-label'), r.querySelectorAll('button').length,
                r.querySelectorAll('button[data-del]').length,
                r.querySelectorAll('button[data-batch][aria-haspopup="dialog"][aria-label]:not([aria-label=""])').length
            ])""")
            need(sum(org == "manual" for org, *_ in actions) == 3, actions)
            for org, *controls in actions:
                need(controls == [0, True, 2, 1, 1] if org == "manual" else controls == [0, True, 0, 0, 0], actions)
            x = pg.evaluate("(() => { const b = document.querySelector('#manint tbody [data-del]'), r = b.getBoundingClientRect(); return [r.width, r.height, b.title, b.textContent.trim()]; })()")
            need(x[0] >= 24 and x[1] >= 24 and x[2] == pg.evaluate("I18N.t('canali.manint.del')") and x[3] == "×", x)
            pg.evaluate("(() => { window.__show = []; const o = window.reveal; window.reveal = p => { window.__show.push(p.id); return o(p); }; window.__orev = o; })()")
            pg.click(own(1, "td:nth-child(7)"))      # the start cell: a plain one, not a copy button
            pg.focus(own(1)); pg.keyboard.press("Enter"); pg.keyboard.press(" ")
            n = pg.evaluate("(() => { const n = window.__show.length; window.reveal = window.__orev; return n; })()")
            need(n == 3, n)
            wait_for_js(pg, SHOWN % 3, timeout=10000)
        step("a row shows its integration (click, Enter, Space) and only manual rows offer preview and delete", row_actions)
        def copy_cells():
            need = lambda c, m: c or throw(m)
            wait_for_js(pg, "!document.querySelector('.areacopied.show')", timeout=4000)      # the notice of «Copy table» has gone
            csv = [l.split(",") for l in pg.evaluate("MANINT.state().csv").strip().split("\n")]
            head = csv[0]; row = [x for x in csv[1:] if x[head.index("origin")] == "manual"][0]
            pg.evaluate(OWN_ROW0 + ".scrollIntoView({block: 'center', behavior: 'instant'})"); frames(pg, 2)      # the panels fill the window: the table is below the fold
            cells = pg.evaluate("[..." + OWN_ROW0 + ".querySelectorAll('[data-cp]')].map(c => { const r = c.getBoundingClientRect(); return [c.dataset.cp, c.getAttribute('role'), c.tabIndex, c.getAttribute('aria-label'), c.title, r.width, r.height, r.x + r.width / 2, r.y + r.height / 2]; })")
            need([c[0] for c in cells] == [row[head.index(k)] for k in ("apex_rt_min", "area", "height")], (cells, row))   # the apex sits right after the name, then the area
            need(all(c[1] == "button" and c[2] == 0 and c[3] and c[4] and c[5] >= 24 and c[6] >= 24 for c in cells), cells)
            pg.evaluate("(() => { window.__show = 0; const o = window.reveal; window.__orev = o; window.reveal = p => { window.__show++; return o(p); }; })()")
            pg.evaluate("navigator.clipboard.writeText('x')")
            area = cells[1]; pg.mouse.click(area[7], area[8])
            wait_for_js(pg, "!!document.querySelector('.areacopied.show')", timeout=5000)
            need(pg.evaluate("navigator.clipboard.readText()") == area[0], "the CSV value, full precision")
            n = pg.evaluate("(() => { const n = document.querySelector('.areacopied'), r = n.getBoundingClientRect(); return [n.textContent, n.getAttribute('aria-live'), r.x + r.width / 2, r.y]; })()")
            need(n[0] == pg.evaluate("I18N.t('int.copy.done')") and n[1] == "polite" and abs(n[2] - area[7]) < 60 and 0 < n[3] - area[8] < 60, ("by the pointer", n, area))
            wait_for_js(pg, "!document.querySelector('.areacopied.show')", timeout=4000)
            pg.focus(own(1, "[data-cp]")); pg.keyboard.press("Enter")
            wait_for_js(pg, "!!document.querySelector('.areacopied.show')", timeout=5000)
            need(pg.evaluate("navigator.clipboard.readText()") == cells[0][0], "Enter copies the apex")
            need(pg.evaluate("(() => { const n = window.__show; window.reveal = window.__orev; return n; })()") == 0, "a copy does not show the row's integration")
        step("apex, area and height cells copy the CSV value with a «Copied!» by the pointer", copy_cells)
        def names():
            need = lambda c, m: c or throw(m)
            P = "E.panels.find(q => q.type === 'mrm' && q._a)"
            nm = own(1, "input[data-nm]"); nmj = ownjs(1, "input[data-nm]")
            info = pg.evaluate(f"(() => {{ const n = {nmj}, r = n.getBoundingClientRect(); return [n.getAttribute('aria-label'), n.maxLength, r.height >= 24, document.querySelector('#manint thead th:nth-child(4)').textContent]; }})()")
            need(info == [pg.evaluate("I18N.t('canali.manint.nm.aria')"), 40, True, pg.evaluate("I18N.t('canali.manint.h.label')")], info)
            pg.click(nm); pg.keyboard.type("Peak, left"); pg.keyboard.press("Enter")
            wait_for_js(pg, "MANINT.state().csv.includes('253.1,Sample_A,10,\"Peak, left\",')", timeout=60000)
            need(pg.evaluate("document.activeElement && document.activeElement.matches('input[data-nm]') && document.activeElement.value === 'Peak, left'"), "Enter keeps the focus on the name")
            st = pg.evaluate("MANINT.state()"); need(st["csv"] == manual(st, [D / "sim3.wiff"]), "the name is in the CLI's bytes")
            need(pg.evaluate(f"{P}.ints.filter(i => i.nm === 'Peak, left').length") == 1, "kept on the integration")
            need(not pg.evaluate(f"(async () => {{ const p = {P}; p.isel = p.ints.find(i => i.nm === 'Peak, left').id; await draw(p); return p._a.lbls.find(l => l.int.nm === 'Peak, left').tip; }})()"), "the area label has no hover text; the name is on the card")
            pg.click("#manint [data-copy]"); wait_for_js(pg, "navigator.clipboard.readText().then(t => t.includes('\\tPeak, left'))", timeout=10000)
            pg.fill(nm, "zzz"); pg.keyboard.press("Escape")
            need(pg.evaluate(f"{nmj}.value") == "Peak, left" and pg.evaluate(f"{P}.ints.some(i => i.nm === 'zzz')") is False, "Esc gives the name back")
            n2 = own(3, "input[data-nm]"); n2j = ownjs(3, "input[data-nm]")
            pg.click(n2); pg.keyboard.type("Second Sample"); pg.evaluate(f"{n2j}.blur()")
            wait_for_js(pg, "MANINT.state().csv.includes(',Second Sample')", timeout=60000)
            need(pg.evaluate("E.panels.find(q => q.type === 'mrm' && q._a).ints.length") == 3 and pg.evaluate("document.querySelectorAll('" + OWN + "').length") == 3, "typing S or I adds nothing")
            pg.fill(n2, "x" * 50); need(len(pg.evaluate(f"{n2j}.value")) == 40, "at most 40 characters")
            pg.keyboard.press("Escape")
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, "!MANINT.state().csv.includes('Second Sample')", timeout=60000)
            need("Peak, left" in pg.evaluate("MANINT.state().csv"), "undo takes back one name")
        step("each row has a name: Enter or blur keeps it, Esc gives it back, in the CSV, the copy and the hover text, undoable", names)
        def delete():
            pg.click(own(2, "[data-del]"))
            wait_for_js(pg, SHOWN % 2, timeout=60000)
            assert pg.evaluate("E.panels.find(q => q.type === 'mrm').ints.length") == 2
        step("Delete removes the integration and its row", delete)
        def follow():
            need = lambda c, m: c or throw(m)
            kof = lambda n: pg.evaluate("n => E.files.find(x => x.label === n || x.file.startsWith(n + '.')).k", n)
            ka, kb = kof("Sample_A"), kof("Sample_B")
            def only(k):                                     # the left panel: tick the sample, then untick the others (a first click may only close a popup)
                for _ in range(3):
                    if not pg.evaluate(f"E.files[{k}].vis"): pg.click(f"#flst .fl:not(.pr) > input[data-k='{k}']"); frames(pg, 2)
                    for x in pg.evaluate("E.files.filter(f => f.vis && !f.gone).map(f => f.k)"):
                        if x != k: pg.click(f"#flst .fl:not(.pr) > input[data-k='{x}']"); frames(pg, 2)
                    if pg.evaluate(f"E.files.every(f => f.gone || f.vis === (f.k === {k}))"): break
                wait_for_js(pg, f"(() => {{ const p = E.panels.find(q => q.type === 'mrm' && q._a); return !!p && p._a.sr.length > 0 && p._a.sr.every(s => s.k === {k}); }})()", timeout=60000)
                pg.evaluate(f"(async () => {{ const p = E.panels.find(q => q.type === 'mrm' && q._a); for (const own of p.ints) {{ const s = p._a.sr.find(x => x.ion === own.ion); p.isel = own.key.startsWith('m|{k}|') ? own.id : 'fol|' + (s ? s.key : '') + '|' + own.id; await draw(p); if ((p._a.lbls || []).some(l => l.int && l.int.id === p.isel)) break; }} }})()")      # overlaid ions: only the selected integration is labelled (the first one that has a label here); a followed one has the id of its source
                wait_for_js(pg, f"(() => {{ const p = E.panels.find(q => q.type === 'mrm' && q._a); return !!p && p._a.sr.length > 0 && p._a.sr.every(s => s.k === {k}) && (p._a.lbls || []).some(l => l.int); }})()", timeout=60000)
            LB = "E.panels.find(q => q.type === 'mrm' && q._a)._a.lbls.filter(l => l.int).map(l => ({ text: l.text, tip: l.tip, fol: !!l.int.fol, ion: l.int.ion, a: l.int.a, b: l.int.b, area: l.int.area, key: l.int.key }))"
            only(ka)
            la = [l for l in pg.evaluate(LB) if not l["fol"]]
            need(len(la) == 1 and la[0]["key"].startswith(f"m|{ka}|"), la)
            need(la[0]["text"].startswith("A = ") and "(" not in la[0]["text"], la[0]["text"])
            need(not la[0].get("tip"), "the area label has no hover text")
            only(kb)
            fb = [l for l in pg.evaluate(LB) if l["fol"]]
            need(len(fb) == 1 and fb[0]["ion"] == la[0]["ion"] and fb[0]["key"].startswith(f"m|{kb}|"), fb)
            need(abs(fb[0]["a"] - la[0]["a"]) < 1e-9 and abs(fb[0]["b"] - la[0]["b"]) < 1e-9, (fb, la))
            need(fb[0]["text"] not in ("A = —", la[0]["text"]) and fb[0]["area"] > 0 and fb[0]["area"] != la[0]["area"], (fb, la))
            need(not any(l["fol"] and l["ion"] == x["ion"] for l in pg.evaluate(LB) for x in pg.evaluate(LB) if not x["fol"]), "a committed window is shown as it is")
            wait_for_js(pg, LB + ".some(l => l.fol && l.text.startsWith('A = ') && !l.text.includes('…'))", timeout=60000)
            # the engine applies the window to Sample_B too: a row of B on the channel of A's window, not drawn by hand, without a Delete
            wait_for_js(pg, "[...document.querySelectorAll('#manint tbody tr')].some(r => r.dataset.org !== 'manual' && r.textContent.includes('Sample_B') && r.textContent.startsWith('253.1'))", timeout=60000)
            need(pg.evaluate("[...document.querySelectorAll('#manint tbody tr')].filter(r => r.dataset.org !== 'manual').every(r => !r.querySelector('[data-del]'))"), "an applied row has no Delete")
            none = pg.evaluate("SEGUE.all({ type: 'mrm', ints: [{ id: 1, ion: 'x', key: 'm|0|x', a: 50, b: 51, bm: 'edges' }] }, [{ key: 'm|1|x', ion: 'x', k: 1, name: 'n', x: [1, 2, 3] }]).filter(i => i.fol).map(i => i.none)")
            need(none == [True], none)
            only(ka)
            need([l for l in pg.evaluate(LB) if not l["fol"]] == la and pg.evaluate("E.panels.find(q => q.type === 'mrm').ints.length") == 2, "the windows drawn are unchanged")
            all_ions(pg)
        step("a manual window is applied to the sample chosen in the left panel: drawn, measured by the engine and a row of the table", follow)
        def anchors():
            need = lambda c, m: c or throw(m)
            P = "E.panels.find(q => q.type === 'mrm' && q._a)"
            a0 = pk[1][0][0]
            need(pg.evaluate(f"{P}.el.querySelectorAll('.ibh').length === 0 && !{P}.ints.some(i => !i.snap)"), "SIM/MRM: no bars, every integration is two anchors")
            n0 = pg.evaluate(f"{P}.ints.length")
            pg.evaluate(INTEG, ["Sample_A", 0, a0 + 0.3, a0 + 0.6, None])
            ints = pg.evaluate(f"{P}.ints.filter(i => i.key.startsWith('m|' + E.files.find(x => x.label === 'Sample_A' || x.file.startsWith('Sample_A.')).k + '|')).map(i => i.id)")
            need(pg.evaluate(f"{P}.ints.length") == n0 + 1 and len(ints) == 2, ("a click on another peak adds an integration", ints))
            wait_for_js(pg, SHOWN % (n0 + 1), timeout=60000)
            pg.evaluate(f"(() => {{ const p = {P}; p.zoom = [{a0 - 0.4}, {a0 + 1.4}]; draw(p); }})()")   # close anchors of two windows stand for each other: zoom in
            frames(pg, 3); new = ints[-1]
            an = pg.evaluate(ANCH, new)
            need(len(an) == 2 and all(x[5] >= 24 and x[6] >= 24 and x[3] == "curve" for x in an), an)
            need(pg.evaluate(REC, new)["bm"] == "edges", "a new integration follows the curve at both ends")
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, f"{P}.ints.length === {n0}", timeout=10000)
            pg.evaluate("HISTORY.redo()"); wait_for_js(pg, f"{P}.ints.length === {n0 + 1}", timeout=10000); frames(pg, 3)
            new = pg.evaluate(f"{P}.ints[{P}.ints.length - 1].id")
            # S cycles the mode of the focused anchor: curve -> zero; a mixed pair is the line through the two anchors
            pg.evaluate(f"{P}._ep.find(b => b._it.id === {new} && b.dataset.e === '0').focus()"); pg.keyboard.press("s")
            v = pg.evaluate(REC, new); lo = "a" if v["a"] <= v["b"] else "b"
            need(v["snap"][lo] == "zero" and v["bm"] == "line" and v["bl"][1] == 0 and v["st"] > 0, v)
            title = pg.evaluate(f"document.activeElement.title")
            need(pg.evaluate("I18N.t('int.snap.zero')") in title and pg.evaluate("document.activeElement.getAttribute('aria-valuenow')") in title and pg.evaluate("I18N.sciE(0)") in title, title)
            # the menu of the anchor (Shift+F10): three radio items, the checked one first in focus; ↓ Enter picks «Manual»
            pg.keyboard.press("Shift+F10"); wait_for_js(pg, "document.querySelectorAll('.iep-menu [role=menuitemradio]').length === 3", timeout=5000)
            need(pg.evaluate("document.activeElement.dataset.m === 'zero' && document.activeElement.getAttribute('aria-checked') === 'true'"), "focus on the checked mode")
            pg.keyboard.press("ArrowDown"); pg.keyboard.press("Enter")
            wait_for_js(pg, "!document.querySelector('.iep-menu') && document.activeElement.classList.contains('iep')", timeout=5000)
            v = pg.evaluate(REC, new); need(v["snap"][lo] == "man" and abs(v["my"][lo]) < 1e-9, v)
            pg.keyboard.press("ArrowUp"); v2 = pg.evaluate(REC, new); need(v2["my"][lo] > 0 and v2["bl"][1] == v2["my"][lo], (v, v2))
            wait_for_js(pg, "!!document.querySelector('.icmp-ok') && !document.querySelector('.icmp-ok').disabled", timeout=10000)   # the engine's area is in
            pg.keyboard.press("Enter"); wait_for_js(pg, "!document.querySelector('.icmp')", timeout=10000)   # the edit stays pending (compare bar) until Enter
            pg.evaluate("HISTORY.undo()"); need(pg.evaluate(REC, new)["my"][lo] == v["my"][lo], "one undo per key")
            # dragging the other anchor (on the curve) 40 px up makes it manual at the pointer's level
            hi = "b" if lo == "a" else "a"; e1 = [x for x in pg.evaluate(ANCH, new) if x[0] == hi][0]
            pg.mouse.move(e1[1], e1[2]); pg.mouse.down(); pg.mouse.move(e1[1], e1[2] - 20, steps=3); pg.mouse.move(e1[1], e1[2] - 40, steps=3); pg.mouse.up()
            v = pg.evaluate(REC, new); need(v["snap"][hi] == "man" and v["my"][hi] > 0 and v["bm"] == "line", v)
            need(pg.evaluate(f"{P}.isel") == new and pg.evaluate(f"{P}._ep.filter(b => b._it.id === {new}).every(b => b.classList.contains('sel'))"), "the integration in hand is the selected one")
            pg.evaluate(f"draw({P})"); frames(pg, 2)
            need(pg.evaluate(f"{P}._ep.filter(b => b._it.id !== {new}).every(b => !b.classList.contains('sel'))"), "only one selected")
            # a new integration inherits the last mode the user chose: both anchors manual at the same levels
            pg.evaluate(INTEG, ["Sample_A", 0, a0 + 0.8, a0 + 1.1, None]); w = pg.evaluate(f"{P}.ints[{P}.ints.length - 1].id")
            u = pg.evaluate(REC, w); need(u["snap"] == v["snap"] and u["my"] == v["my"] and u["bm"] == "line", (u, v))
            wait_for_js(pg, SHOWN % (n0 + 2), timeout=60000)
            rows = pg.evaluate("[...document.querySelectorAll('#manint tbody tr')].map(r => r.textContent)")
            need(sum(pg.evaluate("I18N.t('int.base.line')") in x for x in rows) >= 2, rows)
            # «Clear integrations» empties the panel; undo brings every integration back
            k = pg.evaluate(f"{P}.ints.length"); bar(pg, ".pnl.mrm", "iall")
            pg.locator("#ctx >> text=" + pg.evaluate("I18N.t('panel.iclr')")).first.click()
            wait_for_js(pg, f"{P}.ints.length === 0", timeout=10000)
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, f"{P}.ints.length === {k}", timeout=10000)
            pg.evaluate(f"(() => {{ const p = {P}; p.zoom = null; draw(p); }})()")
            all_ions(pg)
        step("SIM/MRM: an integration is two anchors (curve, zero, manual: S, menu, drag), several per trace, the last mode inherited, undo", anchors)
        def hover_once():
            pg.evaluate("(() => { const p = E.panels.find(q => q.type === 'mrm' && q._a); p.tr = p._a.sr[0].ion; draw(p); })()")
            wait_for_js(pg, "E.panels.find(q => q.type === 'mrm' && q._a)._a.sr.length === 4", timeout=30000)
            h = pg.evaluate("(() => { const a = E.panels.find(q => q.type === 'mrm' && q._a)._a; return [a.sr[0].ion, a.sr.length, a.hov(a.W / 2, a.H / 2).html]; })()")
            ion, n, html = h
            assert n == 4 and ion not in html and re.match(r"<b>\d+\.\d\d min</b>", html) and html.count("<div") == 4 and html.count(" class=\"top\"") == 1, h
            all_ions(pg)
        step("one channel over four samples: the hover box holds the time and the names of the samples", hover_once)
        def split():
            need = lambda c, m: c or throw(m)
            P = "E.panels.find(q => q.type === 'mrm' && q._a)"
            p0, p1 = sorted(pk[2][2][:2])
            # the window of the rows step covers the first isomer only: it goes, so one window holds the pair
            pg.evaluate(f"(() => {{ const p = {P}; p.ints = p.ints.filter(i => !(i.key === {json.dumps(pg.evaluate(SKEY, ['Sample_B', 2]))} && i.a < {p1 + 0.15} && i.b > {p0 - 0.15})); draw(p); }})()")
            key = pg.evaluate(INTEG, ["Sample_B", 2, p0 - 0.15, p1 + 0.15, None])
            it = pg.evaluate(f"{P}.ints[{P}.ints.length - 1].id")
            need(pg.evaluate(f"{P}.ints[{P}.ints.length - 1].key") == key, "the pair window is drawn")
            kb = pg.evaluate("E.files.find(x => x.label === 'Sample_B' || x.file.startsWith('Sample_B.')).k")
            ours = lambda st: [x for x in json.loads(st["windows"] or "[]") if st["ks"][x["file"]] == kb and x["a"] < p0 and x["b"] > p1]
            wait_for_js(pg, f"(() => {{ const s = MANINT.state(); return JSON.parse(s.windows || '[]').some(x => s.ks[x.file] === {kb} && x.a < {p0} && x.b > {p1}); }})()", timeout=60000)
            w = ours(pg.evaluate("MANINT.state()"))[0]
            one = {k: v for k, v in w.items() if k != "label"} | {"file": 0}
            table = lambda w: pg.evaluate("([k, w]) => fetch(`api/manint?k=${k}&sums=0&w=${encodeURIComponent(JSON.stringify([w]))}`).then(r => r.text())", [kb, w])
            body = lambda t: [l.split(",") for l in t.strip().split("\n")[1:]]
            whole = body(table(one))
            need(len(whole) == 1, whole); whole = whole[0]
            sets = [f"file={TRUE['campioni'].index('Sample_B')}", "tr=2", f"a={w['a']}", f"b={w['b']}", f"baseline={w.get('baseline', 'zero')}"] + ([f"line={','.join(str(v) for v in w['line'])}"] if "line" in w else [])
            peak_split = lambda *extra: cli("peak", "split", D / "sim3.wiff", *[x for kv in sets + list(extra) for x in ("--" + kv.split("=", 1)[0], kv.split("=", 1)[1])])
            # V on the chart with the integration selected: the engine's drop line at the depth shown, the bytes of mzlab-cli peak split
            pg.evaluate(f"(() => {{ const p = {P}; p.isel = {it}; draw(p); p.cv.focus(); }})()"); frames(pg, 2)
            pg.keyboard.press("v")
            wait_for_js(pg, f"{P}.el.querySelectorAll('.ivl-mk').length === 1 && !!{P}.el.querySelector('.ivl-bar')", timeout=60000)
            got = pg.evaluate("([k, w]) => fetch(`api/manvalley?k=${k}&depth=0.1&w=${encodeURIComponent(JSON.stringify(w))}`).then(r => r.text())", [kb, one])
            need(got + "\n" == peak_split(), ("api/manvalley = peak split", got, peak_split()))   # the CLI ends every output with one newline (contract.rs)
            t0 = json.loads(got)["splits"][0]
            need(p0 < t0 < p1 and pg.evaluate(f"{P}._split.ts[0]") == t0, (t0, p0, p1))
            bar = pg.evaluate(f"(() => {{ const b = {P}.el.querySelector('.ivl-bar'), i = b.querySelector('input'); return [i.value, i.title === I18N.t('int.split.depth.tip'), i.getAttribute('aria-describedby'), [...b.querySelectorAll('button')].every(x => x.getBoundingClientRect().height >= 24), b.querySelector('.ivl-none').textContent]; }})()")
            need(bar == ["10", True, "ivl-d", True, ""], bar)
            mk = pg.evaluate(f"(() => {{ const m = {P}.el.querySelector('.ivl-mk'), r = m.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2, r.width, m.getAttribute('role'), m.getAttribute('aria-valuenow'), document.activeElement === m]; }})()")
            need(mk[2] >= 24 and mk[3] == "slider" and mk[4] == f"{t0:.3f}" and mk[5], ("a focused slider of 24 px", mk))
            # mouse: 30 px right lands on a point of the trace; keyboard: ← one point back; touch: a finger drags it back near the valley
            pg.mouse.move(mk[0], mk[1]); pg.mouse.down(); pg.mouse.move(mk[0] + 15, mk[1], steps=3); pg.mouse.move(mk[0] + 30, mk[1], steps=3); pg.mouse.up()
            t1 = pg.evaluate(f"{P}._split.ts[0]"); xs = pg.evaluate(f"{P}._a.sr.find(s => s.key === '{key}').x")
            need(t1 > t0 and t1 in xs, ("dragged onto a point", t0, t1))
            pg.keyboard.press("ArrowLeft"); t2 = pg.evaluate(f"{P}._split.ts[0]")
            need(xs.index(t2) == xs.index(t1) - 1, (t1, t2))
            pg.evaluate(f"""(() => {{ const m = {P}.el.querySelector('.ivl-mk'), r = m.getBoundingClientRect(), y = r.y + r.height / 2, x = r.x + r.width / 2, o = {{ pointerId: 7, pointerType: 'touch', bubbles: true, isPrimary: true }};
              m.dispatchEvent(new PointerEvent('pointerdown', {{ ...o, clientX: x, clientY: y, button: 0 }})); m.dispatchEvent(new PointerEvent('pointermove', {{ ...o, clientX: x - 30, clientY: y }}));
              m.dispatchEvent(new PointerEvent('pointerup', {{ ...o, clientX: x - 30, clientY: y }})); }})()""")
            t3 = pg.evaluate(f"{P}._split.ts[0]")
            need(t3 < t2 and t3 in xs, ("a finger drags it", t2, t3))
            pg.evaluate(f"{P}.el.querySelector('.ivl-mk').focus()"); pg.keyboard.press("Enter")
            wait_for_js(pg, f"!{P}.el.querySelector('.ivl-mk, .ivl-bar') && JSON.stringify({P}.ints.find(i => i.id === {it}).splits) === '[{t3}]'", timeout=10000)
            wait_for_js(pg, "MANINT.state().csv.includes(',drop,')", timeout=60000)
            st = pg.evaluate("MANINT.state()")
            need(st["csv"] == manual(st, [D / "sim3.wiff"]), "the table with the parts = mzlab-cli peak table")
            parts = [l.split(",") for l in st["csv"].strip().split("\n") if ",drop," in l]
            need(len(parts) == 2 and parts[0][7] == parts[1][6] and float(parts[0][12]) > 0 and float(parts[1][12]) > 0, parts)
            area = sum(float(x[5]) for x in parts)
            need(abs(area - float(whole[5])) <= 1e-4 * float(whole[5]), ("the parts add up to the window", area, whole))
            cut = table(one | {"splits": [t3]})
            # sample_id is the place of the sample in the order of the files given: the route gets this one file (0), the CLI the whole .wiff (the sample's own index)
            want = peak_split(f"split={t3}"); cells = lambda t: [l.split(",") for l in t.strip().split("\n")]
            i = cells(want)[0].index("sample_id"); sb = str(TRUE["campioni"].index("Sample_B"))
            need([r[i] for r in cells(cut)[1:]] == ["0"] * 2 and [r[i] for r in cells(want)[1:]] == [sb] * 2, ("sample_id", cut, want))
            need([r[:i] + r[i + 1:] for r in cells(cut)] == [r[:i] + r[i + 1:] for r in cells(want)], ("api/manint of the split window = peak split", cut, want))
            th = pg.evaluate("[...document.querySelectorAll('#manint thead th')].map(t => [t.textContent, t.title])")
            need([pg.evaluate("I18N.t('canali.manint.h.overlap')"), pg.evaluate("I18N.t('canali.manint.h.overlap.tip')")] in th and any(x[0] == "p/v" and x[1] for x in th), th)
            need(pg.evaluate("[...document.querySelectorAll('#manint tbody tr')].filter(r => r.textContent.includes(I18N.t('canali.manint.drop'))).length") == 2, "two rows say «yes»")
            # every part has its own «A = …» label at its apex (not one label for the window), click-to-copy like a normal one
            LBL = f"{P}._a.lbls.filter(l => l.int && l.int.id === {it}).sort((u, v) => u.x - v.x).map(l => [l.text, l.copy, l.x, l.w, l.copy != null, l.y, l.h])"
            def labels(n, tag):
                pg.evaluate(f"(() => {{ {P}.isel = {it}; draw({P}); }})()")      # overlaid: the selected integration is the one labelled
                wait_for_js(pg, f"{P}._a.lbls.filter(l => l.int && l.int.id === {it}).length === {n}", timeout=30000)
                ls = pg.evaluate(LBL)
                need(all(x[4] for x in ls) and all(x[0].startswith("A = ") for x in ls), (tag, ls))
                need(not any(a[2] < b[2] + b[3] and b[2] < a[2] + a[3] and a[5] < b[5] + b[6] and b[5] < a[5] + a[6] for i, a in enumerate(ls) for b in ls[i + 1:]), (tag, "labels overlap", ls))
                return ls
            ls = labels(2, "two parts")
            tot = sum(float(x[1]) for x in ls)
            need(abs(tot - float(whole[5])) <= 2e-4 * float(whole[5]), ("the labels add up to the window", tot, whole, ls))
            need(all(abs(a - float(b[5])) <= 1e-4 * abs(float(b[5])) for a, b in zip(sorted(float(x[1]) for x in ls), sorted(parts, key=lambda r: float(r[5])))), ("labels = table rows", ls, parts))
            # three parts (a second drop line in the trailing peak, close enough to the first apex to make the labels collide): three labels, three rows, same total
            t3b = round(p1 + 0.04, 3)
            pg.evaluate(f"(() => {{ const p = {P}; p.ints.find(i => i.id === {it}).splits = [{t3}, {t3b}]; draw(p); }})()")
            wait_for_js(pg, "MANINT.state().csv.split(',drop,').length === 4", timeout=60000)
            ls = labels(3, "three parts")
            rows3 = [l.split(",") for l in pg.evaluate("MANINT.state().csv").strip().split("\n") if ",drop," in l]
            need(len(rows3) == 3 and pg.evaluate("[...document.querySelectorAll('#manint tbody tr')].filter(r => r.textContent.includes(I18N.t('canali.manint.drop'))).length") == 3, rows3)
            need(abs(sum(float(x[5]) for x in rows3) - float(whole[5])) <= 1e-4 * float(whole[5]), ("three parts add up to the window", rows3, whole))
            need(abs(sum(float(x[1]) for x in ls) - float(whole[5])) <= 2e-4 * float(whole[5]), ("three labels add up", ls))
            pg.evaluate(f"(() => {{ const p = {P}; p.ints.find(i => i.id === {it}).splits = [{t3}]; draw(p); }})()")
            wait_for_js(pg, "MANINT.state().csv.split(',drop,').length === 3", timeout=60000)
            # the same three parts on a second overlaid file: the three parts of the selected one labelled, all inside the plot (stacked with a leader when they collide)
            pg.evaluate(INTEG, ["Sample_A", 2, p0 - 0.15, p1 + 0.15, None]); ia = pg.evaluate(f"{P}.ints[{P}.ints.length - 1].id")
            pg.evaluate(f"(() => {{ const p = {P}; p.ints.find(i => i.id === {ia}).splits = [{t3}, {t3b}]; p.ints.find(i => i.id === {it}).splits = [{t3}, {t3b}]; draw(p); }})()")
            wait_for_js(pg, "MANINT.state().csv.split(',drop,').length === 7", timeout=60000)
            for one in (it, ia):                                         # overlaid: the selected integration is the one labelled, its three parts each
                pg.evaluate(f"(async () => {{ const p = {P}; p.isel = {one}; await draw(p); }})()")
                wait_for_js(pg, f"{P}._a.lbls.filter(l => l.int).length === 3 && {P}._a.lbls.every(l => l.int.id === {one})", timeout=30000)
                box = pg.evaluate(f"(() => {{ const a = {P}._a, L = a.lbls.filter(l => l.int); return {{ L: L.map(l => [l.x, l.y, l.w, l.h]), plot: [M.l, M.t, a.W - M.r, a.H - M.b] }}; }})()")
                need(all(x >= box["plot"][0] - 0.5 and x + w <= box["plot"][2] + 0.5 and y >= box["plot"][1] - 0.5 and y + h <= box["plot"][3] + 0.5 for x, y, w, h in box["L"]), ("a label leaves the plot", box))
                need(not any(a[0] < b[0] + b[2] and b[0] < a[0] + a[2] and a[1] < b[1] + b[3] and b[1] < a[1] + a[3] for i, a in enumerate(box["L"]) for b in box["L"][i + 1:]), ("labels intersect", box))
            pg.evaluate(f"(() => {{ const p = {P}; p.ints.find(i => i.id === {it}).splits = [{t3}]; draw(p); }})()")
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, f"!{P}.ints.some(i => i.id === {ia})", timeout=10000)
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, "!MANINT.state().csv.includes(',drop,')", timeout=60000)
            need(pg.evaluate(f"{P}.ints.find(i => i.id === {it}).splits") is None, "undo makes it whole")
            pg.evaluate("HISTORY.redo()"); wait_for_js(pg, "MANINT.state().csv.includes(',drop,')", timeout=60000)
            # the depth: 100 % finds no valley (said in the bar); Esc keeps the split as it was; Delete on the last marker, then Split, makes it whole
            pg.evaluate(f"(() => {{ const p = {P}; p.isel = {it}; draw(p); p.cv.focus(); }})()"); frames(pg, 2); pg.keyboard.press("v")
            wait_for_js(pg, f"{P}.el.querySelectorAll('.ivl-mk').length === 1 && {P}._split.ts[0] === {t3}", timeout=10000)
            pg.fill(f".ivl-bar input", "100"); pg.keyboard.press("Enter")
            wait_for_js(pg, f"{P}.el.querySelectorAll('.ivl-mk').length === 0 && {P}.el.querySelector('.ivl-none').textContent === I18N.t('int.split.none')", timeout=60000)
            need(pg.evaluate(f"localStorage.getItem(NOMI.KEY('int.split.depth'))") == "100", "the depth is remembered")
            pg.keyboard.press("Escape"); wait_for_js(pg, f"!{P}.el.querySelector('.ivl-bar')", timeout=5000)
            need(pg.evaluate(f"{P}.ints.find(i => i.id === {it}).splits") == [t3], "Esc keeps the split")
            pg.evaluate("localStorage.removeItem(NOMI.KEY('int.split.depth'))")
            pg.evaluate(f"(() => {{ const p = {P}; p.isel = {it}; draw(p); p.cv.focus(); }})()"); frames(pg, 2); pg.keyboard.press("v")
            wait_for_js(pg, f"document.activeElement && document.activeElement.classList.contains('ivl-mk')", timeout=10000)
            pg.keyboard.press("Delete"); pg.click(".ivl-bar [data-ok]")
            wait_for_js(pg, "!MANINT.state().csv.includes(',drop,')", timeout=60000)
            need(pg.evaluate(f"{P}.ints.find(i => i.id === {it}).splits") is None, "no drop line: whole again")
            menu = pg.evaluate("AZIONI.actions.find(a => a.id === 'int.split')")
            need(menu and menu["shortcut"]["key"] == "v", menu)
        step("«Split at valleys»: the engine's drop line (= peak split), moved by mouse, keys and finger, confirmed into one row per part (= peak table), undo, depth, Esc", split)
        def split_hand():
            need = lambda c, m: c or throw(m)
            P = "E.panels.find(q => q.type === 'mrm' && q._a)"
            p0, p1 = sorted(pk[2][2][:2])
            key = pg.evaluate(SKEY, ["Sample_B", 2]); kb = pg.evaluate("E.files.find(x => x.label === 'Sample_B' || x.file.startsWith('Sample_B.')).k")
            pg.evaluate(f"(() => {{ const p = {P}; p.ints = p.ints.filter(i => !(i.key === {json.dumps(key)} && i.a < {p1 + 0.15} && i.b > {p0 - 0.15})); draw(p); }})()")
            pg.evaluate(INTEG, ["Sample_B", 2, p0 - 0.15, p1 + 0.15, None]); it = pg.evaluate(f"{P}.ints[{P}.ints.length - 1].id")
            IT = f"{P}.ints.find(i => i.id === {it})"
            wait_for_js(pg, f"(() => {{ const s = MANINT.state(); return JSON.parse(s.windows || '[]').some(x => s.ks[x.file] === {kb} && x.a < {p0} && x.b > {p1}); }})()", timeout=60000)
            win = lambda: [x for x in json.loads(pg.evaluate("MANINT.state().windows")) if x["a"] < p0 and x["b"] > p1][0]
            w = win(); one = {k: v for k, v in w.items() if k not in ("label", "splits")} | {"file": 0}
            whole = float([l.split(",") for l in pg.evaluate("([k, w]) => fetch(`api/manint?k=${k}&sums=0&w=${encodeURIComponent(JSON.stringify([w]))}`).then(r => r.text())", [kb, one]).strip().split("\n")[1:]][0][5])
            # the guide follows the pointer inside the window; a click splits there at once: each part has its own label and row, the areas add up to the window
            pg.evaluate(f"(() => {{ const p = {P}; p.isel = {it}; draw(p); p.cv.focus(); }})()"); frames(pg, 2)
            pg.keyboard.press("m")
            wait_for_js(pg, f"{P}._split && {P}._split.manual && !!{P}.el.querySelector('.ivl-bar[data-m=\"1\"]')", timeout=30000)
            at = lambda t: pg.evaluate(f"(() => {{ const r = {P}.cv.getBoundingClientRect(); return [r.x + {P}._a.X({t}), r.y + M.t + 60]; }})()")
            def labs(n):
                pg.evaluate(f"(() => {{ {P}.isel = {it}; draw({P}); }})()")
                wait_for_js(pg, f"{P}._a.lbls.filter(l => l.int && l.int.id === {it}).length === {n}", timeout=30000)
                wait_for_js(pg, f"MANINT.state().csv.split(',drop,').length === {n + 1 if n > 1 else 1}", timeout=60000)
                ls = pg.evaluate(f"{P}._a.lbls.filter(l => l.int && l.int.id === {it}).map(l => [l.x, l.y, l.w, l.h, +l.copy])")
                if n > 1:
                    need(abs(sum(x[4] for x in ls) - whole) <= 2e-4 * whole, ("labels add up to the window", ls, whole))
                    rows = [l.split(",") for l in pg.evaluate("MANINT.state().csv").strip().split("\n") if ",drop," in l]
                    need(len(rows) == n and abs(sum(float(x[5]) for x in rows) - whole) <= 1e-4 * whole, ("rows add up to the window", rows, whole))
                    need(not any(a[0] < b[0] + b[2] and b[0] < a[0] + a[2] and a[1] < b[1] + b[3] and b[1] < a[1] + a[3] for i, a in enumerate(ls) for b in ls[i + 1:]), ("labels overlap", ls))
                return ls
            tm = (p0 + p1) / 2; x, y = at(tm)
            pg.mouse.move(x - 30, y); pg.mouse.move(x, y, steps=3)
            wait_for_js(pg, f"(() => {{ const g = {P}.el.querySelector('.ivl-guide'); return !!g && !g.hidden && Math.abs(g.getBoundingClientRect().x - {x}) < 12; }})()", timeout=5000)
            pg.mouse.click(x, y)
            wait_for_js(pg, f"({IT}.splits || []).length === 1", timeout=10000); t1 = pg.evaluate(f"{IT}.splits[0]")
            need(p0 < t1 < p1, ("the split is where the click was", t1, p0, p1)); labs(2)
            x2, y2 = at(p1 + 0.05); pg.mouse.click(x2, y2)
            wait_for_js(pg, f"({IT}.splits || []).length === 2", timeout=10000); labs(3)
            # a drag moves a split (the areas follow); Delete removes one (the parts merge); Esc leaves the mode with the splits kept
            mk = pg.evaluate(f"(() => {{ const r = {P}.el.querySelector('.ivl-mk').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }})()")
            pg.mouse.move(*mk); pg.mouse.down(); pg.mouse.move(mk[0] + 8, mk[1], steps=4); pg.mouse.up()
            wait_for_js(pg, f"{IT}.splits[0] !== {t1}", timeout=10000); labs(3)
            pg.evaluate(f"{P}.el.querySelector('.ivl-mk').focus()"); pg.keyboard.press("Delete")
            wait_for_js(pg, f"({IT}.splits || []).length === 1", timeout=10000); labs(2)
            pg.keyboard.press("Escape")
            wait_for_js(pg, f"!{P}._split && !{P}.el.querySelector('.ivl-bar, .ivl-mk, .ivl-guide:not([hidden])')", timeout=10000)
            need(pg.evaluate(f"({IT}.splits || []).length") == 1, "Esc keeps what was split")
            # one undo step per action: the delete, then the drag, then the second click
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, f"({IT}.splits || []).length === 2", timeout=10000)
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, f"({IT}.splits || [])[0] === {t1}", timeout=10000); need(pg.evaluate(f"{IT}.splits.length") == 2, "undo of the drag")
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, f"({IT}.splits || []).length === 1", timeout=10000)
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, f"!({IT}.splits || []).length", timeout=10000)
            need(pg.evaluate("AZIONI.actions.find(a => a.id === 'int.split.hand')")["shortcut"]["key"] == "m", "key M")
        step("«Split by hand»: a click splits at the pointer (guide line), every part its own label and row, drag, Delete, Esc, one undo step per action", split_hand)
        step("the msconvert log is skipped with a note", lambda: (lambda u: "sim3.wiff.log" in u or throw(u))(pg.evaluate("document.getElementById('unopen').textContent")))
        def channels():
            k = pg.evaluate("E.files.find(f => f.label === 'Blank' || /Blank/.test(f.file)).k")
            got = pg.evaluate(f"fetch('api/channels?k={k}').then(r => r.json())")
            assert got["channels"] == CHANNELS["channels"], (got, CHANNELS)
        step("the channels of a sample are those of mzlab-cli file channels", channels)
        step("the engine answered every request", lambda: (lambda m: m and throw(m))(pg.evaluate("window.MZLAB_LR_MISS || []")))
        step("no page error", lambda: (lambda e: e and throw(e))([x for x in r.errs if x[0] == "pageerror"]))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass

r2 = Run(port=8877, wd="/tmp/wd_sim_wiff_cut")
try:
    with sync_playwright() as p:
        pg = r2.page(p)
        stage(pg, [D / "sim3_cut.wiff", D / "sim3_cut.wiff.scan"]); pg.click("text=Load data"); ready(pg); wait_for_js(pg, "E.files.length >= 3", timeout=120000)
        open_first(pg)
        pg.click("#np-mrm"); wait_for_js(pg, "E.panels.some(p => p.type === 'mrm' && p._a)", timeout=60000)
        all_ions(pg)
        def cut():
            a = TRUE["picchi"][1][0][0]
            pg.evaluate(INTEG, ["Sample_A", 0, a - 0.15, a + 0.15, None])
            wait_for_js(pg, SHOWN % 1, timeout=60000)
            st = pg.evaluate("MANINT.state()")
            assert st["csv"] == manual(st, [D / "sim3_cut.wiff"], code=3), st      # 3: the table is there, the file was read only in part
        step("a .wiff.scan cut at 60 %: a window before the cut is the CLI's", cut)
        step("no page error (cut file)", lambda: (lambda e: e and throw(e))([x for x in r2.errs if x[0] == "pageerror"]))
    r2.close()
except Exception as e:
    steps.append(("run cut", "FAIL " + str(e)[:300]))
    try: r2.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report(); r2.report()
