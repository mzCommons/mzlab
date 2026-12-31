#!/usr/bin/env python3
"""Regression check for FILELIST-ON2 (#7661): counts redraws (not wall seconds) and verifies checkbox parity.
1. Opening 60 tiny synthetic .mzML files batches #flst redraws, bootSession calls, and namesWidth calls
   well below N, renders the first file immediately, and keeps the final list, order, colours, and width intact.
2. Toggling one file checkbox updates that row and its group header in place without rebuilding #flst,
   preserves keyboard focus, and matches all/some/none group box state, Shift+click range, group tick, undo,
   Group by, and saved ticks after reload.
3. While files open, boots never overlap and OPENNOW.idle() ends only when every file given to the engine is in the list
   (a file removed meanwhile would come back); the state after one tick is the state a full redraw gives; the width of
   the picker follows a rename and the text size of Settings.
Needs the built site: python3 tools/prepara_sito.py"""
# covers: mzlab/web/lista-file.js
import base64, json, os, shutil, socket, struct, subprocess, sys, tempfile, threading
from pathlib import Path
from playwright.sync_api import sync_playwright
from lib import ROOT, drawer, frames, free_port, wait_for_js

SKIP_TOUR = "try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}"
SITE = Path(os.environ.get("MZLAB_SITE") or ROOT / "site")


def start_server(port):
    srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(port), str(SITE)],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    ev = threading.Event()
    for _ in range(100):
        try:
            socket.create_connection(("127.0.0.1", port), timeout=0.5).close()
            return srv
        except OSError:
            ev.wait(0.1)
    srv.kill()
    raise RuntimeError("server did not start")


def write_samples(tmp, count):
    files = []
    for i in range(count):
        mzs = base64.b64encode(struct.pack("<2d", 100.0 + i * 0.001, 200.0)).decode()
        ints = base64.b64encode(struct.pack("<2d", 1000.0, 500.0)).decode()
        p = tmp / f"s{i:04d}.mzML"
        p.write_text(
            '<?xml version="1.0" encoding="utf-8"?>'
            '<mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0">'
            '<cvList count="1"><cv id="MS" fullName="PSI-MS" URI="https://raw.githubusercontent.com/HUPO-PSI/psi-ms-CV/master/psi-ms.obo"/></cvList>'
            '<run id="r1"><spectrumList count="1"><spectrum index="0" id="scan=1" defaultArrayLength="2">'
            '<cvParam cvRef="MS" accession="MS:1000511" name="ms level" value="1"/>'
            '<cvParam cvRef="MS" accession="MS:1000130" name="positive scan"/>'
            '<scanList count="1"><scan><cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="1.0" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/></scan></scanList>'
            '<binaryDataArrayList count="2">'
            f'<binaryDataArray><cvParam cvRef="MS" accession="MS:1000523" name="64-bit float"/><cvParam cvRef="MS" accession="MS:1000576" name="no compression"/><cvParam cvRef="MS" accession="MS:1000514" name="m/z array"/><binary>{mzs}</binary></binaryDataArray>'
            f'<binaryDataArray><cvParam cvRef="MS" accession="MS:1000523" name="64-bit float"/><cvParam cvRef="MS" accession="MS:1000576" name="no compression"/><cvParam cvRef="MS" accession="MS:1000515" name="intensity array"/><binary>{ints}</binary></binaryDataArray>'
            '</binaryDataArrayList></spectrum></spectrumList></run></mzML>'
        )
        files.append(str(p))
    return files


def install_counters(pg):
    pg.evaluate("""() => {
        window.__flc = { filelist: 0, flst_mut: 0, nw: 0, boot: 0, first_n: null, booting: 0, boots_at_once: 0, idles: 0, missing: [] };
        document.addEventListener('filelist', () => {
            window.__flc.filelist++;
            if (window.__flc.first_n === null && document.querySelectorAll('#flst .fl[data-k]').length > 0)
                window.__flc.first_n = document.querySelectorAll('#flst .fl[data-k]').length;
        });
        const flst = document.querySelector('#flst');
        if (flst) new MutationObserver(() => { window.__flc.flst_mut++; }).observe(flst, { childList: true });
        if (typeof namesWidth === 'function') {
            const orig = namesWidth;
            window.namesWidth = function(...a) { window.__flc.nw++; return orig.apply(this, a); };
        }
        if (typeof bootSession === 'function') {
            const orig = bootSession;
            window.bootSession = async function(...a) {
                const c = window.__flc; c.boot++; c.booting++; c.boots_at_once = Math.max(c.boots_at_once, c.booting);
                try { await new Promise(ok => setTimeout(ok, 120)); return await orig.apply(this, a); } finally { c.booting--; }
            };
        }
        const given = new Set(), send = window.post;
        window.post = async function(url, body, ...a) {
            const j = await send.call(this, url, body, ...a);
            if (url === 'api/explore') (body.samples || []).forEach(s => given.add(s.file));
            return j;
        };
        window.__watch = async total => {
            const c = window.__flc; let on = true; setTimeout(() => { on = false; }, 30000);
            while (on && E.files.length < total) {
                await OPENNOW.idle();
                const here = new Set(E.files.map(f => f.file.split('#')[0]));
                c.idles++; given.forEach(n => { if (!here.has(n)) c.missing.push(n); });
                await new Promise(ok => setTimeout(ok, 5));
            }
        };
    }""")


def check_checkbox_invariants(pg, n):
    # All ticked -> group checked, count matches N, colours present
    colors0 = pg.evaluate("[...document.querySelectorAll('#flst input[data-k]')].map(e => e.style.getPropertyValue('--fc'))")
    assert len(colors0) == n and all(colors0), "every row checkbox must carry --fc colour"
    pg.click("#flst .gall")
    frames(pg, 2)
    if pg.evaluate("document.querySelector('#flst .gall').checked"):
        assert pg.evaluate("E.files.filter(f => f.vis).length") == n
        assert pg.evaluate("document.querySelector('#flst .fgh em')?.textContent") == str(n)
    else:
        pg.click("#flst .gall")
        frames(pg, 2)
        assert pg.evaluate("E.files.filter(f => f.vis).length") == n

    # Keyboard Space on last box: in-place (zero rebuilds), focus kept, group unchecked (some ticked)
    before = pg.evaluate("() => ({ ...window.__flc })")
    last = pg.locator("#flst input[data-k]").last
    last.focus()
    pg.keyboard.press("Space")
    frames(pg, 2)
    st = pg.evaluate("""() => ({
        ...window.__flc,
        active_k: document.activeElement?.dataset?.k ?? null,
        last_k: document.querySelectorAll('#flst input[data-k]')[document.querySelectorAll('#flst input[data-k]').length - 1].dataset.k,
        vis_n: E.files.filter(f => f.vis).length,
        gall: document.querySelector('#flst .gall')?.checked, some: document.querySelector('#flst .gall')?.indeterminate,
        colors: [...document.querySelectorAll('#flst input[data-k]')].map(e => e.style.getPropertyValue('--fc')),
    })""")
    assert st["active_k"] == st["last_k"], f"focus lost on Space toggle: {st}"
    assert st["vis_n"] == n - 1 and st["gall"] is False and st["some"] is True, f"expected some-ticked state: {st}"
    assert st["colors"] == colors0, "colour squares must stay unchanged"
    assert st["filelist"] == before["filelist"] and st["flst_mut"] == before["flst_mut"] and st["nw"] == before["nw"], f"checkbox rebuilt list: {before} -> {st}"

    # Undo restores all N ticked
    pg.evaluate("HISTORY.undo()")
    frames(pg, 2)
    assert pg.evaluate("E.files.filter(f => f.vis).length") == n and pg.evaluate("document.querySelector('#flst .gall').checked") is True

    # Group box unticks all (none ticked), Shift+click ticks range 0..3, then verify persistence across reload
    pg.click("#flst .gall")
    frames(pg, 2)
    assert pg.evaluate("E.files.filter(f => f.vis).length") == 0 and pg.evaluate("document.querySelector('#flst .gall').checked") is False
    pg.locator("#flst input[data-k]").nth(0).click()
    pg.locator("#flst input[data-k]").nth(3).click(modifiers=["Shift"])
    frames(pg, 2)
    assert pg.evaluate("E.files.filter(f => f.vis).length") == 4, "Shift+click range should tick 4 files"
    assert pg.evaluate("document.querySelector('#flst .fgh em')?.textContent") == str(n)
    if pg.evaluate("typeof ugSet === 'function'"):
        pg.evaluate("ugSet([E.files[0], E.files[1]], 'Pair')")
        frames(pg, 2)
        assert pg.evaluate("document.querySelector('#flst .fgh[data-ug=Pair] em')?.textContent") == "2"
        pg.evaluate("HISTORY.undo()")
        frames(pg, 2)
    # Persist ticks across reload
    pg.evaluate("uiSave()")
    wait_for_js(pg, "true", 2000)
    saved_vis = pg.evaluate("E.files.filter(f => f.vis).map(f => f.file).sort()")
    pg.reload(wait_until="domcontentloaded", timeout=60000)
    wait_for_js(pg, f"crossOriginIsolated === true && typeof E !== 'undefined' && E.files.length === {n}", 60000)
    # the list is there before the saved session is put back on it (explore.js reads its parts first): wait for the ticks, then they must stay
    try: wait_for_js(pg, f"JSON.stringify(E.files.filter(f => f.vis).map(f => f.file).sort()) === JSON.stringify({json.dumps(saved_vis)})", 20000)
    except Exception: pass
    frames(pg, 2)
    assert pg.evaluate("E.files.filter(f => f.vis).map(f => f.file).sort()") == saved_vis, "ticks must survive reload"
    print("  PASS 2: in-place Space/focus, all/some/none group box, Shift+click, undo, Group by, colours, reload")


PAGE_STATE = """() => ({
    rows: [...document.querySelectorAll('#flst .fl[data-k]')].map(e => [e.dataset.k, e.className.trim(), e.getAttribute('aria-current'), e.querySelector('input').checked]),
    groups: [...document.querySelectorAll('#flst .gall')].map(e => e.checked),
    work: document.querySelector('#v-workspace').dataset.work, panels: E.panels.length, nav: document.querySelector('#fsel').value,
    leaf: document.querySelector('#wdata').hidden,
})"""


def check_same_as_full_redraw(pg):
    """One box at a time, down to none ticked and back: the page equals the one a full redraw gives."""
    pg.evaluate("setVisOf(E.files, false)")
    for step, k in (("tick the first", 0), ("tick a second", 2), ("untick the first", 0), ("untick the last one", 2), ("tick again", 1)):
        pg.locator("#flst input[data-k]").nth(k).click()
        frames(pg, 2)
        got = pg.evaluate(PAGE_STATE)
        pg.evaluate("() => { renderFileList.now(); renderNav(); redrawAll(); }")
        frames(pg, 2)
        want = pg.evaluate(PAGE_STATE)
        odd = {key: (got[key], want[key]) if key != "rows" else [(a, b) for a, b in zip(got[key], want[key]) if a != b] for key in want if got[key] != want[key]}
        assert not odd, f"{step}: (now, after a full redraw) {odd}"


def check_idle_and_boots(pg, more, total):
    """While another loading still reads (UPBUSY held up by hand), five more files land: their boot waits, and idle() waits for it."""
    pg.evaluate("t => { UPBUSY++; window.__watch(t); }", total)
    pg.set_input_files("#pick", more)
    wait_for_js(pg, f"E.files.length === {total}", 60000)
    c = pg.evaluate("() => { UPBUSY--; return window.__flc; }")
    assert c["boots_at_once"] == 1, f"boots at the same time: {c['boots_at_once']}"
    assert c["idles"] > 0 and not c["missing"], f"idle() ended without {sorted(set(c['missing']))[:5]}"
    wait_for_js(pg, "OPENNOW.busy() === 0 && !document.querySelector('#flst .fl.up')", 30000)


def check_widths(pg):
    """The picker is measured again when a name or the text size changes, also with the same number of files."""
    nav = "() => { renderNav(); return document.querySelector('#fsel').style.width; }"
    first = pg.evaluate(nav)
    pg.evaluate("() => { E.files[1].label = 'a much longer name'; }")
    longer = pg.evaluate(nav)
    assert float(longer[:-2]) > float(first[:-2]), f"picker width after a rename: {first} -> {longer}"
    pg.evaluate("a11yWrite({ size: 'xl' })")
    assert float(pg.evaluate(nav)[:-2]) > float(longer[:-2]), "picker width after a larger text"
    pg.evaluate("a11yWrite({})")
    print("  PASS 3: boots one at a time, idle() with every file, one tick = full redraw, picker width follows rename and text size")


def check_bulk_and_checkbox(b, url, files, more):
    n = len(files)
    ctx = b.new_context()
    pg = ctx.new_page()
    pg.add_init_script(SKIP_TOUR)
    pg.goto(url, wait_until="domcontentloaded", timeout=60000)
    wait_for_js(pg, "crossOriginIsolated === true && typeof E !== 'undefined' && !!window.MZLAB_RUST", 60000)
    install_counters(pg)
    pg.set_input_files("#pick", files)
    pg.wait_for_selector("#askdlg[open]", timeout=30000)
    pg.evaluate("() => { const b = [...document.querySelectorAll('#askdlg button')].find(x => x.textContent.includes('Open all')); if (!b) throw new Error('Open all missing'); b.click(); }")
    wait_for_js(pg, f"E.files.length >= {n} && !S.opening && OPENNOW.busy() === 0 && document.querySelectorAll('#flst .fl[data-k]').length === {n}", 90000)
    frames(pg, 2)
    c = pg.evaluate("() => ({ ...window.__flc, labels: [...document.querySelectorAll('#flst .fl[data-k] .nm')].map(e => e.textContent), sb_w: document.querySelector('#dfiles')?.getBoundingClientRect().width || 0 })")
    assert c["labels"] == [f"s{i:04d}" for i in range(n)], f"bad order/labels: {c['labels'][:5]}..{c['labels'][-5:]}"
    assert c["sb_w"] > 0, f"expected positive sidebar width, got {c['sb_w']}"
    assert c["first_n"] == 1, f"expected first file rendered immediately (first_n=1), got {c['first_n']}"
    assert c["filelist"] < n, f"expected batched filelist redraws (<{n}), got {c['filelist']}"
    assert c["boot"] < n, f"expected batched bootSession calls (<{n}), got {c['boot']}"
    assert c["nw"] <= c["filelist"] + c["boot"] + 3, f"expected one namesWidth per layout/redraw, got nw={c['nw']} filelist={c['filelist']} boot={c['boot']}"
    print(f"  PASS 1: n={n} filelist={c['filelist']} boot={c['boot']} nw={c['nw']} first_n={c['first_n']} sb_w={c['sb_w']:.0f}")
    check_checkbox_invariants(pg, n)
    install_counters(pg)
    check_idle_and_boots(pg, more, n + len(more))
    check_same_as_full_redraw(pg)
    check_widths(pg)
    check_rotation(pg)
    ctx.close()


def check_rotation(pg):
    pg.click("#opbtn")
    pg.set_viewport_size({"width": 820, "height": 1180})
    drawer(pg)
    last = pg.locator("#flst .fl:not(.pr) > input[data-k]").last
    assert last.is_visible()
    last.focus()
    frames(pg, 4)
    for width, height in ((1180, 820), (820, 1180)):
        pg.set_viewport_size({"width": width, "height": height})
        frames(pg, 8)
        if width == 820 and pg.locator("#sb-toggle").get_attribute("aria-pressed") == "false":
            assert pg.locator("#sb-toggle").evaluate("el => el === document.activeElement")
            drawer(pg)
            last.focus()
        assert last.evaluate("""el => {
            const rect = el.getBoundingClientRect();
            return el === document.activeElement && rect.height > 0 &&
                   rect.top >= 0 && rect.bottom <= innerHeight;
        }"""), f"focused file outside the viewport after rotation to {width}"



def main():
    tmp = Path(tempfile.mkdtemp(prefix="mzlab_fl_scale_"))
    srv = None
    try:
        files = write_samples(tmp, 65)
        port = free_port()
        srv = start_server(port)
        with sync_playwright() as p:
            b = p.chromium.launch()
            check_bulk_and_checkbox(b, f"http://127.0.0.1:{port}/", files[:60], files[60:])
            b.close()
    finally:
        if srv:
            srv.terminate()
            srv.wait(timeout=5)
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    main()
