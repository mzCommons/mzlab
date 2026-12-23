#!/usr/bin/env python3
"""Regression check for FILELIST-ON2 (#7661): counts redraws (not wall seconds) and verifies checkbox parity.
1. Opening 60 tiny synthetic .mzML files batches #flst redraws, bootSession calls, and namesWidth calls
   well below N, renders the first file immediately, and keeps the final list, order, colours, and width intact.
2. Toggling one file checkbox updates that row and its group header in place without rebuilding #flst,
   preserves keyboard focus, and matches all/some/none group box state, Shift+click range, group tick, undo,
   Group by, and saved ticks after reload.
Needs the built site: python3 tools/prepara_sito.py"""
import base64, os, shutil, socket, struct, subprocess, sys, tempfile, threading
from pathlib import Path
from playwright.sync_api import sync_playwright
from lib import ROOT, frames, free_port, wait_for_js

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
        window.__flc = { filelist: 0, flst_mut: 0, nw: 0, boot: 0, first_n: null };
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
            window.bootSession = function(...a) { window.__flc.boot++; return orig.apply(this, a); };
        }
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
        gall: document.querySelector('#flst .gall')?.checked,
        colors: [...document.querySelectorAll('#flst input[data-k]')].map(e => e.style.getPropertyValue('--fc')),
    })""")
    assert st["active_k"] == st["last_k"], f"focus lost on Space toggle: {st}"
    assert st["vis_n"] == n - 1 and st["gall"] is False, f"expected some-ticked state: {st}"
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
    frames(pg, 2)
    assert pg.evaluate("E.files.filter(f => f.vis).map(f => f.file).sort()") == saved_vis, "ticks must survive reload"
    print("  PASS 2: in-place Space/focus, all/some/none group box, Shift+click, undo, Group by, colours, reload")


def check_bulk_and_checkbox(b, url, files):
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
    ctx.close()


def main():
    tmp = Path(tempfile.mkdtemp(prefix="mzlab_fl_scale_"))
    srv = None
    try:
        files = write_samples(tmp, 60)
        port = free_port()
        srv = start_server(port)
        with sync_playwright() as p:
            b = p.chromium.launch()
            check_bulk_and_checkbox(b, f"http://127.0.0.1:{port}/", files)
            b.close()
    finally:
        if srv:
            srv.terminate()
            srv.wait(timeout=5)
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    main()
