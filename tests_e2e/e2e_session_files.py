# e2e_session_files: a saved work keeps its integrations on their own files when the list changes (file-index.js), and nothing is dropped without a word when a file or the notebook
# cannot be read (session-away.js, explore.js nbRead): a file removed, the list put in another order (with its undo), a file missing at the reload and opened again, a failed read.
# The view comes back too: every ticked file on the chart, the time cursor, the optional columns of the integrations table.
# Example files only (mzlab/web/esempi). Needs the site and the .wasm: python3 tools/prepara_sito.py, then python3 tests_e2e/e2e_session_files.py
# covers: mzlab/web/file-index.js, mzlab/web/session-away.js, mzlab/web/mrm-rebind.js, mzlab/web/nb-tabs.js, mzlab/web/nb-pendiente.js, mzlab/web/lr-sessione.js
import json, os, re, shutil, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pathlib import Path
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
MRM = ["MRM-Sample-0min.mzML", "MRM-Sample-5min.mzML", "MRM-Sample-15min.mzML"]
FULL = ["FullScan-0min.mzML", "FullScan-15min.mzML"]
HR = ["HRMS-0min.mzML", "HRMS-10min.mzML"]
step = steps = Steps()
# every integration as [its file when it was drawn, the file it is on now, the file its trace key names, area], in the order of the files it was drawn on
INTS = """E.panels.flatMap(p => p.ints || []).map(i => [i.file, E.files[i.k]?.label, E.files[+i.key.split('|')[1]]?.label, i.area == null ? null : +i.area.toFixed(3)]).sort()"""
# the highest point the engine gives for the file at each place
TOPS = "() => Promise.all(E.files.map(async f => { const r = await getMrm(f.k); return [f.label, Math.max(...r.flatMap(t => Array.from(t.y)))]; })).then(Object.fromEntries)"
SAVED = "fetch('api/notebook').then(r => r.json())"
def ready_page(pg): wait_for_js(pg, "window.AVVIO && AVVIO.stato !== 'pending' && window.qqReady")
def show(pg, names):
    stage(pg, [EX / n for n in names])
    wait_for_js(pg, f"E.files.length === {len(names)} && OPENNOW.busy() === 0", 60000)
    pg.evaluate("() => { E.files.forEach(f => { f.vis = true; }); renderFileList(); ensureLayout(); redrawAll(); }")
def integrated(pg):
    show(pg, MRM); wait_for_js(pg, "new Set((E.panels.find(p => p.type === 'mrm')?._a?.sr || []).map(s => s.k)).size === 3", 60000)
    pg.evaluate("""() => { const p = E.panels.find(q => q.type === 'mrm'), done = new Set();
      for (const s of p._a.sr) { if (done.has(s.k)) continue; done.add(s.k); const m = s.y.indexOf(Math.max(...s.y)); p.ints.push(intRec(p, s, s.x[Math.max(0, m - 5)], s.x[Math.min(s.x.length - 1, m + 5)])); }
      draw(p); uiSave(true); }""")
    wait_for_js(pg, "E.panels.flatMap(p => p.ints).length === 3 && E.panels.flatMap(p => p.ints).every(i => Number.isFinite(i.area))")
    before = pg.evaluate(INTS); assert all(f == on == key for f, on, key, _ in before), before
    return before
def reload(pg):
    pg.evaluate("uiSave(true)"); pg.reload(); ready_page(pg); wait_for_js(pg, "E.files.length > 0 && E.panels.length > 0", 60000)
def same(pg, want):
    try: wait_for_js(pg, f"JSON.stringify({INTS}) === {json.dumps(json.dumps(want, separators=(',', ':')))}")
    except Exception: raise AssertionError(f"integrations {pg.evaluate(INTS)}, expected {want}")
def session(port, fn):
    r = Run(port=port, wd=f"/tmp/wd_session_files_{port}")
    try:
        with sync_playwright() as p:
            pg = r.page(p); ready_page(pg); fn(pg)
            assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
    finally: r.close()

def removed(pg):
    before = integrated(pg); pg.evaluate("() => { const p = E.panels.find(q => q.type === 'mrm'), i = p.ints.find(q => q.file === 'MRM-Sample-5min'); p.intf = i.key; i.fn = { [p.ints.find(q => q.file === 'MRM-Sample-15min').key]: 'peak name' }; }")
    names = "(() => { const p = E.panels.find(q => q.type === 'mrm'), i = p.ints.find(q => q.file === 'MRM-Sample-5min'); return p.intf === i.key && JSON.stringify(Object.keys(i.fn)) === JSON.stringify([p.ints.find(q => q.file === 'MRM-Sample-15min').key]); })()"
    pg.evaluate("removeFile(E.files.find(f => f.label === 'MRM-Sample-0min'))")
    wait_for_js(pg, "E.files.length === 2"); left = [x for x in before if x[0] != "MRM-Sample-0min"]
    same(pg, left); assert pg.evaluate(names); reload(pg); same(pg, left); assert pg.evaluate(names)
def reordered(pg):
    before = integrated(pg); tops = pg.evaluate(TOPS)
    pg.evaluate("reorderFiles(2, 0, true)"); assert pg.evaluate("E.files.map(f => f.label)") == ["MRM-Sample-15min", "MRM-Sample-0min", "MRM-Sample-5min"]
    same(pg, before); assert pg.evaluate(TOPS) == tops
    pg.evaluate("HISTORY.undo()"); assert pg.evaluate("E.files.map(f => f.label)") == [m[:-5] for m in MRM]
    same(pg, before); assert pg.evaluate(TOPS) == tops
    pg.evaluate("HISTORY.redo()"); same(pg, before); reload(pg); same(pg, before); assert pg.evaluate(TOPS) == tops
def renumbered(pg):
    before = integrated(pg); keys = "Object.fromEntries(E.panels.flatMap(p => p.ints).map(i => [i.file, i.key]))"; want = pg.evaluate(keys)
    # as saved by a reader that numbered the channels another way: the first names the trace of other masses, the second a number that is not there, the third has masses the file does not hold
    pg.evaluate("""async () => { const p = E.panels.find(q => q.type === 'mrm'), by = n => p.ints.find(i => i.file === n), a = by('MRM-Sample-0min'), list = await getMrm(a.k);
      a.key = `m|${a.k}|${list.find(t => trKey(t) !== a.ion).id}`; p.intf = a.key; by('MRM-Sample-5min').key = `m|${by('MRM-Sample-5min').k}|9999`; by('MRM-Sample-15min').ion = '1.5>1.2'; }""")
    pg.add_init_script("addEventListener('load', () => { const t = window.toast; window.toast = m => { (window.__toasts ||= []).push(m); t(m); }; })")
    reload(pg); wait_for_js(pg, "(window.__toasts || []).some(m => m.includes('MRM-Sample-15min (1)'))")
    got = pg.evaluate(keys); assert got["MRM-Sample-0min"] == want["MRM-Sample-0min"] and got["MRM-Sample-5min"] == want["MRM-Sample-5min"] and got["MRM-Sample-15min"] == "m|2|none", (want, got)
    assert pg.evaluate("E.panels.find(q => q.type === 'mrm').intf") == want["MRM-Sample-0min"]
    wait_for_js(pg, "nbLast === JSON.stringify(NB)"); reload(pg); wait_for_js(pg, f"JSON.stringify({keys}) === {json.dumps(json.dumps(got, separators=(',', ':')))}")      # the one with no trace is still in the saved work
    areas = {f: a for f, _, _, a in before}; wait_for_js(pg, f"E.panels.flatMap(p => p.ints).find(i => i.file === 'MRM-Sample-0min').area?.toFixed(3) === '{areas['MRM-Sample-0min']:.3f}'")
    # two channels with the same masses at different times, once read as one; a fragment written with fewer digits; two channels that both hold the window
    got = pg.evaluate("""async () => { const { traceOf } = await import(new URL('static/mrm-rebind.js', document.baseURI).href), it = { key: 'm|0|1', ion: '300.1>150.1', a: 7, b: 8 }, t = (id, ion, a, b) => ({ id, ion, rt: [a, b] });
      return [traceOf(it, [t(1, '300.1>150.1', 0, 3), t(2, '300.1>150.1', 6, 9)]), traceOf(it, [t(4, '300.1>150.104', 0, 9)]), traceOf(it, [t(1, '300.1>151', 0, 9), t(2, '300.1>150.1', 0, 9), t(3, '300.1>150.1', 0, 9)]), traceOf(it, [t(1, '300.1>150.1', 0, 9), t(2, '300.1>150.1', 0, 9)]),
        traceOf(it, [t(1, '300.1>150.1', 0, 9), t(2, '300.1>150.1', 0, 9)], true), traceOf(it, [t(1, '300.1>150.1', 0, 9)], true)]; }""")
    assert got == [2, 4, None, 1, None, 1], got
    # a work of an older version is marked once; two channels that fit are in doubt only in a .lcd that mzLab read, whose copy in the site is an .mzML
    got = pg.evaluate("""async () => { const u = { panels: [{ ints: [{ key: 'm|0|1' }, { key: 'x|0|1' }] }, {}] }; FILEIDX.markOld(u); const n = structuredClone(u); delete n.panels[0].ints[0].old; FILEIDX.markOld(n);
      const { run } = await import(new URL('static/mrm-rebind.js', document.baseURI).href), real = window.fetch, p = E.panels.find(q => q.type === 'mrm'), out = [u.panels[0].ints.map(i => i.old || 0), n.panels[0].ints.map(i => i.old || 0), NB.ui.mrmIds];
      const two = async () => [1, 2].map(id => ({ id, ion: '300.1>150.1', rt: [0, 9] }));
      for (const [source, by, old] of [['a.lcd', 'mzlab', 1], ['a.lcd', 'other', 1], ['a.wiff', 'mzlab', 1], ['a.lcd', 'mzlab', 0]]) {
        window.fetch = (u, o) => String(u).includes('api/fileinfo') ? Promise.resolve(new Response(JSON.stringify({ source_files: [source], conversion: [by] }))) : real(u, o);
        const it = { id: 990, k: 0, file: 'MRM-Sample-0min', key: 'm|0|1', ion: '300.1>150.1', a: 7, b: 8, ...(old ? { old } : {}) }; p.ints = [it]; await run(two, t => t.ion); out.push([it.key, it.old || 0]); }
      window.fetch = real; return out; }""")
    assert got == [[1, 0], [0, 0], 1, ["m|0|none", 1], ["m|0|1", 0], ["m|0|1", 0], ["m|0|1", 0]], got
def hidden_renumbered(pg):
    show(pg, MRM[:1]); wait_for_js(pg, "(E.panels.find(p => p.type === 'mrm')?._a?.sr || []).length > 1", 60000)
    pg.locator(".tg[data-h^='m|']").first.click(); hid = "JSON.stringify(E.panels.find(p => p.type === 'mrm').hid)"; want = pg.evaluate(hid); assert ">" in want, "a hidden transition is saved with its masses: " + want
    # the same masses under the number of the other transition, as saved by a reader that numbered them another way
    pg.evaluate("() => { const p = E.panels.find(q => q.type === 'mrm'), [k, ion] = Object.entries(p.hid)[0]; p.hid = { [p._a.sr.find(s => s.key !== k).key]: ion }; }"); assert pg.evaluate(hid) != want
    reload(pg); wait_for_js(pg, f"{hid} === {json.dumps(want)}")
def undo_after_reorder(pg):
    before = integrated(pg)
    pg.evaluate("() => { const p = E.panels.find(q => q.type === 'mrm'); delInts(p, [p.ints.find(i => i.file === 'MRM-Sample-5min')]); }")
    pg.evaluate("reorderFilesRaw(2, 0, true)"); pg.evaluate("HISTORY.undo(e => e.kind === 'int')"); same(pg, before)
def drop_file(pg, name):          # the copy and the index of a file leave the browser storage while no page holds them; the worker of the page left may hold them for a moment
    url = pg.url.split("#")[0]; pg.goto(url + "static/version.js")
    pg.evaluate("""async name => { const go = async d => { for await (const [n, h] of d.entries()) { if (h.kind === 'directory') await go(h); else if (n.startsWith(name)) for (let i = 0; ; i++) try { await d.removeEntry(n); break; } catch (e) { if (e.name !== 'NoModificationAllowedError' || i > 100) throw e; await new Promise(r => setTimeout(r, 100)); } } }; await go(await navigator.storage.getDirectory()); }""", name)
    pg.goto(url); ready_page(pg)
def missing(pg):
    show(pg, FULL); wait_for_js(pg, "E.panels.some(p => p.type === 'chrom') && E.panels.some(p => p.type === 'spec')")
    pg.evaluate("""() => { const c = E.panels.find(p => p.type === 'chrom'), s = E.panels.find(p => p.type === 'spec'); c.note = 'kept note'; c.anns = [{ x: 3, y: 100, text: 'mark' }];
      c.ints = [0, 1].map(k => ({ id: 900 + k, k, key: `c|${k}|tic`, a: 1, b: 2, ion: 'tic', file: E.files[k].label, area: 5 + k }));
      const q = addPanel('spec', { k: 1, r0: 1, r1: 1.2, tab: 'full', title: 'second spectrum' }); q.link = c.id; q.anns = [{ x: 100, y: 1, text: 'peak' }]; E.files[1].label = 'renamed'; E.files[1].color = '#123456'; E.files[1].colorSet = true; uiSave(true); }""")
    wait_for_js(pg, "nbLast === JSON.stringify(NB)")
    drop_file(pg, "FullScan-15min")
    wait_for_js(pg, "E.files.length === 1 && E.panels.length > 0", 60000)
    pg.wait_for_selector("#session-away"); assert "FullScan-15min.mzML" in pg.inner_text("#session-away")
    now = pg.evaluate("[E.panels.map(p => p.title), E.panels.find(p => p.type === 'chrom').note, E.panels.find(p => p.type === 'chrom').ints.map(i => i.id)]")
    assert "second spectrum" not in now[0] and now[1:] == ["kept note", [900]], now
    pg.evaluate("uiSave(true)"); wait_for_js(pg, "nbLast === JSON.stringify(NB)")
    pg.reload(); ready_page(pg); wait_for_js(pg, "E.files.length === 1 && E.panels.length > 0", 60000)      # still kept after a second visit without the file
    pg.set_input_files("#pick", [str(EX / FULL[1])]); wait_for_js(pg, "E.files.length === 2 && OPENNOW.busy() === 0", 60000)
    wait_for_js(pg, "!document.querySelector('#session-away')")
    got = pg.evaluate("""() => { const c = E.panels.find(p => p.type === 'chrom'), q = E.panels.find(p => p.title === 'second spectrum'), f = E.files[1];
      return [c.ints.map(i => [i.id, i.k, i.key]), q && [q.k, q.anns.length, q.link === c.id], f.label, f.color, f.vis]; }""")
    assert got == [[[900, 0, "c|0|tic"], [901, 1, "c|1|tic"]], [1, 1, True], "renamed", "#123456", True], got
def view_kept(pg):
    """The time cursor and the optional columns of the integrations table come back with the page."""
    integrated(pg); pg.evaluate("() => { E.panels.find(p => p.type === 'mrm').cur = 1.5; INTOPT.sn = INTOPT.q = true; uiSave(true); }")
    wait_for_js(pg, "nbLast === JSON.stringify(NB)"); reload(pg)
    got = pg.evaluate("[E.panels.find(p => p.type === 'mrm').cur, ['sn', 'par', 'q', 'au'].filter(k => INTOPT[k])]"); assert got == [1.5, ["sn", "q"]], got
def restored_copy(pg):
    """A saved copy restored in a new browser: the files are given again and the chart draws every ticked one."""
    files = "new Set((E.panels.find(p => p.type === 'mrm')?._a?.sr || []).map(s => s.k)).size === 3"
    show(pg, MRM); wait_for_js(pg, files, 60000); pg.evaluate("async () => { uiSave(true); await nbSave(true); }"); wait_for_js(pg, "nbLast === JSON.stringify(NB)")
    with pg.expect_download() as d: pg.evaluate("async () => (await import(new URL('static/esporta-dati.js', document.baseURI).href)).run()")
    ctx = pg.context.browser.new_context(viewport={"width": 1500, "height": 2200}, reduced_motion="reduce")
    ctx.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.panels.side_by_side.hint','1')}catch(_){}")
    new = ctx.new_page(); new.goto(pg.url.split("#")[0]); ready_page(new)
    with tempfile.TemporaryDirectory() as tmp:
        d.value.save_as(Path(tmp) / "copy.zip"); new.set_input_files("#pick", str(Path(tmp) / "copy.zip"))
        new.wait_for_selector("#uip-import-go", state="visible")
        with new.expect_navigation(timeout=60000): new.click("#uip-import-go")
    ready_page(new); stage(new, [EX / n for n in MRM]); wait_for_js(new, "E.files.length === 3 && OPENNOW.busy() === 0 && E.panels.length > 0", 60000)
    wait_for_js(new, files, 30000)
def switch_stopped(pg):
    """The app stopped by force during a switch of resolution, before the next full save: the reopened work opens what the switch was opening."""
    stage(pg, [EX / HR[0], *[EX / n for n in MRM]]); wait_for_js(pg, "OPENNOW.busy() === 0 && OPENNOW.world() === true && !!document.querySelector('#hrmix:not([hidden])')", 60000)
    pg.evaluate("() => uiSave(true)"); wait_for_js(pg, "nbLast === JSON.stringify(NB)")
    # as on a long list: no pause for the delayed saves; only the immediate ones of the switch itself (closing a world, its first file open) arrive
    pg.evaluate("() => { const save = window.uiSave; let left = 2; window.uiSave = now => { if (now && left-- > 0) save(true); }; document.querySelector('#hrmix-lr').click(); }")
    wait_for_js(pg, "OPENNOW.world() === false && OPENNOW.busy() === 0", 60000)
    pg.evaluate("() => { window.uiSave = () => {}; }"); pg.reload(); ready_page(pg)
    wait_for_js(pg, f"OPENNOW.busy() === 0 && E.files.filter(f => !f.gone).map(f => f.file).sort().join() === {json.dumps(','.join(sorted(MRM)))}", 60000)
def two_tabs():
    r = Run(port=8888, wd="/tmp/wd_session_files_8888"); chrom = "E.panels.find(p => p.type === 'chrom')"; shown = "document.querySelector('#nb-tabs')"
    saved = lambda: [[p.get("note"), len(p.get("ints") or [])] for p in one.evaluate(SAVED)["ui"]["panels"] if p["type"] == "chrom"]
    clean = "nbLast === JSON.stringify(NB)"
    try:
        with sync_playwright() as p:
            r.b = p.chromium.launch(); ctx = r.b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce")
            ctx.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.panels.side_by_side.hint','1')}catch(_){}")
            one = ctx.new_page(); one.goto(f"http://127.0.0.1:{r.port}/"); ready_page(one); show(one, FULL); wait_for_js(one, chrom + " != null"); one.evaluate("uiSave(true)"); wait_for_js(one, clean)
            two = ctx.new_page(); two.goto(one.url); ready_page(two); wait_for_js(two, f"E.files.length === 2 && {chrom} != null", 60000)
            one.evaluate(f"() => {{ {chrom}.w -= 40; uiSave(true); }}"); wait_for_js(one, clean); wait_for_js(two, f"nbRemote._t === {one.evaluate('nbRemote._t')}"); assert not two.evaluate("!!" + shown) and not one.evaluate("!!" + shown), "another layout is no conflict"
            one.evaluate(f"() => {{ {chrom}.ints.push({{ id: 901, k: 0, key: 'c|0|tic', a: 1, b: 2, ion: 'tic', file: E.files[0].label }}); uiSave(true); }}"); two.wait_for_selector("#nb-tabs")
            two.evaluate(f"() => {{ {chrom}.note = 'second tab'; NB.drawIon = 'x'; uiSave(true); }}"); wait_for_js(two, clean)
            assert saved() == [[None, 1]] and one.evaluate(SAVED)["drawIon"] == "x", ("the work of the first tab stays, the rest is saved", saved())
            two.click("#nb-tabs-keep"); one.wait_for_selector("#nb-tabs"); assert saved() == [["second tab", 0]], saved()
            one.click("#nb-tabs-load"); wait_for_js(one, "!document.querySelector('#nb-tabs') && window.qqReady && typeof E !== 'undefined' && E.panels.length > 0", 60000); assert one.evaluate(chrom + ".note") == "second tab"
    finally: r.close()
def closed_tab():
    """A tab closed before its write arrives, and a write made on an older copy that covers the one of the open tab: neither change is lost."""
    r = Run(port=8892, wd="/tmp/wd_session_files_8892"); clean = "nbLast === JSON.stringify(NB)"; fields = "(n => [n.drawIon, n.drawName])"
    try:
        with sync_playwright() as p:
            r.b = p.chromium.launch(); ctx = r.b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce")
            ctx.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.panels.side_by_side.hint','1')}catch(_){}")
            def tab(): pg = ctx.new_page(); pg.goto(f"http://127.0.0.1:{r.port}/"); ready_page(pg); pg.evaluate("nbEnsure()"); return pg
            one, two = tab(), tab()
            two.evaluate("() => { const f = window.fetch; window.fetch = (u, o) => String(u).includes('api/notebook') && o?.method === 'POST' ? new Promise(() => {}) : f(u, o); NB.drawName = 'closed'; nbSave(true); }"); two.close()
            wait_for_js(one, f"Date.now() > {one.evaluate('Date.now()') + 20}"); one.evaluate("() => { NB.drawIon = 'open'; return nbSave(true); }"); wait_for_js(one, clean); three = tab(); assert three.evaluate(fields + "(NB)") == ["open", "closed"], three.evaluate(fields + "(NB)")
            # a third tab writes on the copy it read before the last change of the first one
            wait_for_js(three, clean); old = three.evaluate("JSON.stringify(nbRemote)"); one.evaluate("() => { NB.drawIon = 'open 2'; return nbSave(true); }"); wait_for_js(one, clean)
            three.evaluate("old => { const n = JSON.parse(old), t = Date.now(); n.drawName = 'third'; n._f.drawName = n._t = t; return fetch('api/notebook', { method: 'POST', body: JSON.stringify(n) }); }", old); assert three.evaluate(SAVED)["drawIon"] == "open"
            one.evaluate("nbSync()"); wait_for_js(one, clean); assert one.evaluate(fields + "(NB)") == ["open 2", "third"]; assert one.evaluate(f"{SAVED}.then({fields})") == ["open 2", "third"]
    finally: r.close()
def no_panel(pg):
    show(pg, FULL); wait_for_js(pg, "E.panels.length > 0"); pg.evaluate("() => { E.files[1].label = 'renamed'; E.files[1].color = '#123456'; E.files[1].colorSet = true; closeAllPanels(); uiSave(true); }")
    wait_for_js(pg, "nbLast === JSON.stringify(NB)"); pg.reload(); ready_page(pg); wait_for_js(pg, "E.files.length === 2 && E.files[1].color === '#123456' && E.files[1].label === 'renamed'", 60000)
def other_work(pg):
    show(pg, FULL[:1]); wait_for_js(pg, "E.panels.some(p => p.type === 'chrom')"); pg.evaluate("() => { E.panels.find(p => p.type === 'chrom').note = 'old work'; uiSave(true); }"); wait_for_js(pg, "nbLast === JSON.stringify(NB)")
    drop_file(pg, "FullScan-0min"); pg.set_input_files("#pick", [str(EX / FULL[1])])
    wait_for_js(pg, "E.files.length === 1 && OPENNOW.busy() === 0 && E.panels.length === 2", 60000); assert not pg.evaluate("E.panels.some(p => p.note)"), "the panels of the missing file do not open on another one"
    pg.wait_for_selector("#session-away"); pg.set_input_files("#pick", [str(EX / FULL[0])]); wait_for_js(pg, "E.files.length === 2 && E.panels.some(p => p.note === 'old work')", 60000)
def roles_by_content(pg):
    """The saved work holds the SHA-256 of each file: written with the two exchanged it is the work of two files that swapped names, with an unknown one that of a replaced file."""
    show(pg, FULL); pg.evaluate("() => { SAMPLES.apply([{ file: E.files[0].file, role: 'blank' }]); uiSave(true); }"); wait_for_js(pg, "nbLast === JSON.stringify(NB)")
    state = "Promise.all([E.files.map(f => [f.file, SAMPLES.kindOf(f), f.type]), fetch('api/session').then(r => r.json()).then(j => j.session.map(s => s.type)), document.querySelector('#session-away')?.innerText || ''])"
    def again(change, want):
        pg.evaluate("async change => { const n = await (await fetch('api/notebook')).json(), e = n.session; if (change === 'swap') [e[0].sha256, e[1].sha256] = [e[1].sha256, e[0].sha256]; else e.find(x => x.kind === 'blank').sha256 = 'f'.repeat(64); n._t = n._f.session = Date.now(); window.uiSave = window.nbSave = () => {}; await fetch('api/notebook', { method: 'POST', body: JSON.stringify(n) }); }", change)
        pg.goto(pg.url.split("#")[0] + "static/version.js"); pg.goto(pg.url.split("static/")[0]); ready_page(pg); wait_for_js(pg, "E.files.length === 2 && E.panels.length > 0", 60000)
        got = pg.evaluate(state); assert got[:2] == want[:2] and (want[2] in got[2] if want[2] else not got[2]), (got, want)
    again("swap", [[[FULL[0], "sample", "sample"], [FULL[1], "blank", "blank"]], ["sample", "blank"], ""])
    again("replace", [[[FULL[0], "sample", "sample"], [FULL[1], "sample", "sample"]], ["sample", "sample"], FULL[0]])
def panels_by_content(pg):
    """Integrations, labels, colours and the values of the sample table, in a work saved with the same trick as above."""
    integrated(pg); pg.evaluate("() => { E.files.forEach((f, i) => { f.label = 'made on ' + i; f.color = '#11111' + i; f.colorSet = true; }); NB.sampleEx = Object.fromEntries(E.files.map((f, i) => [f.file, { v: i }])); uiSave(true); }")
    wait_for_js(pg, "nbLast === JSON.stringify(NB)")
    state = """[E.files.map(f => [f.file, f.label, f.color.startsWith('#11111') ? f.color : '', NB.sampleEx[f.file]?.v ?? null]), E.panels.flatMap(p => p.ints || []).map(i => [i.file, E.files[i.k].file, E.files[+i.key.split('|')[1]].file]).sort(),
      E.panels.flatMap(p => p.away || []).filter(a => a.int).map(a => a.int.file), document.querySelector('#session-away')?.innerText || '']"""
    label = [m[:-5] for m in MRM]
    def again(change):
        pg.evaluate("async change => { const n = await (await fetch('api/notebook')).json(), e = n.session; if (change === 'swap') [e[0].sha256, e[1].sha256] = [e[1].sha256, e[0].sha256]; else if (change === 'none') delete e[2].sha256; else e[2].sha256 = 'f'.repeat(64); n._t = n._f.session = Date.now(); window.uiSave = window.nbSave = () => {}; await fetch('api/notebook', { method: 'POST', body: JSON.stringify(n) }); }", change)
        pg.goto(pg.url.split("#")[0] + "static/version.js"); pg.goto(pg.url.split("static/")[0]); ready_page(pg); wait_for_js(pg, "E.files.length === 3 && E.panels.some(p => p.ints?.length)", 60000)
        return pg.evaluate(state)
    # the work of the first file is on the second and the other way round
    files, ints, away, notice = again("swap")
    assert files == [[MRM[0], "made on 1", "#111111", 1], [MRM[1], "made on 0", "#111110", 0], [MRM[2], "made on 2", "#111112", 2]], files
    want = sorted([[label[0], MRM[1], MRM[1]], [label[1], MRM[0], MRM[0]], [label[2], MRM[2], MRM[2]]]); assert ints == want and not away and not notice, (ints, away, notice)
    pg.evaluate("uiSave(true)"); wait_for_js(pg, "nbLast === JSON.stringify(NB)"); assert again("none")[1] == want, "one SHA-256 missing: the name"
    # the third file was replaced: nothing of the old one shows on it, all of it waits, also after one more reload
    pg.evaluate("uiSave(true)"); wait_for_js(pg, "nbLast === JSON.stringify(NB)")
    for change in ("replace", None):
        if change: files, ints, away, notice = again(change)
        else: reload(pg); files, ints, away, notice = pg.evaluate(state)
        assert files[2][1:] == [label[2], "", None] and ints == [x for x in want if x[0] != label[2]] and away == [label[2]] and MRM[2] in notice and "?" not in notice, (files, ints, away, notice)
LOOK = "E.files.map(f => [f.file, f.label, f.colorSet ? f.color : '', f.ugrp || '', SAMPLES.kindOf(f), f.time ?? null])"
def given_again(pg):
    """Every file of the work goes away and the person gives them again, one of them with another content; before that, files are added to the open ones."""
    files = [MRM[0], MRM[1], MRM[2], "MRM-Std-18ppm.mzML"]
    show(pg, files[:2])
    pg.evaluate("() => { E.files.forEach((f, i) => { f.label = 'mine ' + i; f.color = '#22222' + i; f.colorSet = true; f.ugrp = 'one'; }); SAMPLES.apply([{ file: E.files[0].file, role: 'blank' }, { file: E.files[1].file, role: 'sample', time: 7, tconf: false }]); renderFileList(); }")
    two = pg.evaluate(LOOK); assert two == [[MRM[0], "mine 0", "#222220", "one", "blank", None], [MRM[1], "mine 1", "#222221", "one", "sample", 7]], two
    stage(pg, [EX / f for f in files[2:]]); wait_for_js(pg, "E.files.length === 4 && OPENNOW.busy() === 0", 60000); assert pg.evaluate(LOOK)[:2] == two, pg.evaluate(LOOK)
    pg.evaluate("() => { SAMPLES.apply([{ file: E.files[2].file, role: 'qc' }]); E.files.forEach(f => { f.vis = true; }); S.ref.k = 1; renderFileList(); ensureLayout(); redrawAll(); }"); wait_for_js(pg, "new Set((E.panels.find(p => p.type === 'mrm')?._a?.sr || []).map(s => s.k)).size === 4", 60000)
    pg.evaluate("() => { const p = E.panels.find(q => q.type === 'mrm'), done = new Set(); for (const s of p._a.sr) if (!done.has(s.k)) { done.add(s.k); p.ints.push(intRec(p, s, s.x[2], s.x[12])); } draw(p); uiSave(true); }")
    wait_for_js(pg, "nbLast === JSON.stringify(NB)"); want = pg.evaluate(LOOK)
    for f in files: drop_file(pg, f)
    with tempfile.TemporaryDirectory() as d:
        for f in files: shutil.copy(EX / (f if f != MRM[2] else "MRM-Sample-30min.mzML"), Path(d) / f)
        stage(pg, [Path(d) / f for f in files]); wait_for_js(pg, "E.files.length === 4 && OPENNOW.busy() === 0 && E.panels.some(p => p.ints?.length === 3)", 60000)
    # the QC was replaced: its role, colour and integration wait; the rest is as it was saved, also after a reload
    state = f"[{LOOK}, E.files.map(f => f.tconf !== false), E.files[S.ref.k]?.file, E.panels.flatMap(p => p.ints || []).map(i => E.files[i.k].file).sort(), E.panels.flatMap(p => p.away || []).length, document.querySelector('#session-away')?.innerText || '']"
    for again in (False, True):
        if again: reload(pg)
        got, sure, ref, ints, away, notice = pg.evaluate(state); by = {r[0]: r for r in got}
        assert [by[f] for f in files if f != MRM[2]] == [r for r in want if r[0] != MRM[2]] and by[MRM[2]][4] == "sample", (got, want)
        assert sure.count(False) == 1 and ref == MRM[1] and ints == sorted(f for f in files if f != MRM[2]) and away == 1 and MRM[2] in notice, (sure, ref, ints, away, notice)
def resolutions(pg):
    """The notice names a file with two parts (Full Scan + MS2) once, and not the files that wait in the sample table for their resolution."""
    stage(pg, [EX / f for f in HR]); wait_for_js(pg, "E.files.length === 4 && OPENNOW.busy() === 0 && E.panels.length > 0", 60000)
    line = pg.evaluate("() => { const f = E.files.find(f => f.ms2_exps?.some(x => String(x.ce).length > 6)), x = f.ms2_exps.find(x => String(x.ce).length > 6); return scanLine({ level: 2, prec: x.prec }, [{ f, d: {} }], { scans: 3 }); }")
    assert re.search(r"CE \d+(\.\d{1,2})? eV$", line), line      # a stepped energy is a mean with many digits in the file
    pg.evaluate("uiSave(true)"); wait_for_js(pg, "nbLast === JSON.stringify(NB)"); drop_file(pg, "HRMS-10min"); wait_for_js(pg, "E.files.length === 2", 60000)
    said = pg.wait_for_selector("#session-away").inner_text(); assert said.count("HRMS-10min.mzML") == 1 and "#" not in said, said
    pg.set_input_files("#pick", [str(EX / HR[1])]); wait_for_js(pg, "E.files.length === 4 && OPENNOW.busy() === 0 && !document.querySelector('#session-away')", 60000)
    stage(pg, [EX / FULL[0]]); wait_for_js(pg, "ST.files.length === 3 && OPENNOW.busy() === 0", 60000)
    pg.evaluate("document.querySelector('#hrmix-lr').click()"); wait_for_js(pg, "OPENNOW.world() === false && OPENNOW.busy() === 0 && E.panels.some(p => p.type === 'chrom')", 60000)
    wait_for_js(pg, "NB.ui?.away?.files.length === 4", 30000); assert not pg.query_selector("#session-away"), pg.inner_text("#session-away")
def failed_read(times, port):
    def run(pg):
        ket = json.dumps({"root": {"nodes": [{"$ref": "mol0"}]}, "mol0": {"type": "molecule", "atoms": [{"label": "C", "location": [0, 0, 0]}, {"label": "O", "location": [1, 0, 0]}], "bonds": [{"type": 1, "atoms": [0, 1]}]}})
        pg.evaluate("async ket => { await nbEnsure(); NB.ket = ket; NB.roleWords = { a: 1 }; await nbSave(true); }", ket)
        pg.add_init_script("""(() => { let left = %d, cur = window.fetch; const wrap = f => (u, i) => { const s = typeof u === 'string' ? u : u.url;
          if (left > 0 && /api\\/notebook/.test(s) && !(i && i.method === 'POST')) { left--; return Promise.resolve(new Response('{"error":"x","error_key":"err.store.read"}', { status: 500 })); } return f.call(window, u, i); };
          cur = wrap(cur); Object.defineProperty(window, 'fetch', { configurable: true, get: () => cur, set: v => { cur = wrap(v); } }); window.__again = () => { left = 0; }; })()""" % times)
        pg.wait_for_load_state('networkidle')      # Firefox reports the scripts still loading in the page left as errors
        pg.reload(); ready_page(pg); pg.evaluate("nbEnsure()"); pg.evaluate("() => { NB.drawIon = 'x'; return nbSave(true); }")
        if times > 3:
            pg.wait_for_selector("#nb-lost"); pg.evaluate("window.__again()"); got = pg.evaluate(SAVED); assert got.get("ket") == ket and "drawIon" not in got, list(got)
            pg.click("#nb-lost button"); pg.wait_for_selector("#nb-lost", state="detached")
        got = pg.evaluate(SAVED); assert got.get("ket") == ket and got.get("roleWords") == {"a": 1} and got.get("drawIon") == "x", {k: str(v)[:80] for k, v in got.items()}
    return lambda: session(port, run)
step("a file removed from the list: the integrations of the others stay on their files", lambda: session(8881, removed))
step("the list in another order, undone and done again: traces and integrations follow their files", lambda: session(8882, reordered))
step("an integration deleted before a new order comes back on its file", lambda: session(8883, undo_after_reorder))
step("channels numbered another way: each integration goes back to its transition, one with none is kept and named", lambda: session(8887, renumbered))
step("a file missing at the reload: the rest opens, a notice names it, its part comes back with it", lambda: session(8884, missing))
step("the time cursor and the optional columns of the integrations table come back after a reload", lambda: session(8894, view_kept))
step("a saved copy restored in a new browser: the chart draws every ticked file", lambda: session(8896, restored_copy))
step("a switch of resolution stopped by force: the reopened work opens the files of the switch", lambda: session(8897, switch_stopped))
step("two tabs: the second does not erase the work of the first, the user chooses", two_tabs)
step("two tabs saving at the same moment, one closed: every change stays", closed_tab)
step("a hidden transition numbered another way: the same masses stay hidden", lambda: session(8893, hidden_renumbered))
step("no panel open: names and colours of the files come back", lambda: session(8889, no_panel))
step("another file opened while the saved one is missing: the usual panels, the old ones come back with their file", lambda: session(8890, other_work))
step("a saved role goes to the file with its content, never to another file with its name", lambda: session(8894, roles_by_content))
step("integrations, labels and colours go to the file with their content; those of a replaced file wait", lambda: session(8895, panels_by_content))
step("files added, then all of them missing and given again: colours, groups, roles, times and the reference stay", lambda: session(8896, given_again))
step("high and low resolution: a file is named once, the ones set aside in the table are not missing", lambda: session(8897, resolutions))
step("one failed read of the notebook: nothing is written over it", failed_read(1, 8885))
step("a store that does not answer: the page says so and the stored work stays", failed_read(1000, 8886))
print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
