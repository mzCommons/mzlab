# e2e_raw_recovery: a Thermo .raw whose loading is cancelled while it is indexed, or refused for lack of room, leaves nothing in OPFS, and the same
# file given again gives the index of a first load, byte for byte (#4770). e2e_annulla_orfani and e2e_quota_lotto do it for mzML files, which take another worker
# route. Synthetic .raw (crates/mzlab-lettori/examples/thermo_synthetic), no laboratory data. Needs the site and cargo: python3 tools/prepara_sito.py,
# then python3 tests_e2e/e2e_raw_recovery.py
# covers: mzlab/web/shell.js, mzlab/web/lr.js, mzlab/web/idx-worker.js, mzlab/web/nativo, mzlab/web/archivio.js, mzlab/web/quota-lotto
import os, sys, tempfile, shutil, subprocess; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pathlib import Path
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " ".join(str(e).split())[:700]))
D = Path(tempfile.mkdtemp(prefix="rawrec_"))
def synth(name, seed):
    subprocess.run(["cargo", "run", "--release", "--locked", "-q", "-p", "mzlab-lettori", "--example", "thermo_synthetic", "--", str(D / name), "--scans", "4000", "--peaks", "600",
                    "--seed", str(seed)], cwd=str(ROOT), check=True, capture_output=True)
    return str(D / name)
# three copies and their indexes stay well under the 1 GB a private window keeps (the browser of the tests is one)
FILES = [synth(f"run_{i}.raw", i + 1) for i in range(3)]
# every file of OPFS mzlab/files and mzlab/idx: name to SHA-256
WALK = """async () => { const out = {}; const root = await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab');
  for (const k of ['files', 'idx']) { let h; try { h = await root.getDirectoryHandle(k); } catch (_) { continue; }
    for await (const [n, c] of h.entries()) { if (c.kind !== 'file') continue; const f = await c.getFile();
      out[k + '/' + n] = [...new Uint8Array(await crypto.subtle.digest('SHA-256', await f.arrayBuffer()))].map(b => b.toString(16).padStart(2, '0')).join(''); } }
  return out; }"""
IDLE = "UPBUSY === 0 && OPENNOW.busy() === 0"
LOADED = f"ST.files.length === %d && ST.files.every(f => OPENNOW.isOpen(f.name)) && {IDLE}"
# «Cancel» clicked as soon as a row reads the scans of a file
ARM = """() => { window.__at = null; const t = setInterval(() => { const b = document.querySelector('[data-up-all]') || document.querySelector('[data-up]');
  if (b && CONVROWS.running().some(r => r.state === 'nscan' || r.state === 'idx')) { window.__at = CONVROWS.rows.map(r => r.name + ':' + r.state); b.click(); clearInterval(t); } }, 5); }"""
def page(p, port, wd):
    r = Run(port=port, wd=wd); pg = r.page(p)
    pg.wait_for_selector("#start:not([hidden])", timeout=60000); wait_for_js(pg, "window.qqReady === true", 60000)
    return r, pg
def indexes(o): return {k: v for k, v in o.items() if k.startswith("idx/") and k.endswith(".mzidx")}
def no_page_error(r): assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
REF = {}
def reference():
    with sync_playwright() as p:
        r, pg = page(p, 8871, "/tmp/wd_raw_recovery_ref")
        try:
            pg.set_input_files("#pick", FILES); wait_for_js(pg, LOADED % 3, 240000)
            REF.update(indexes(pg.evaluate(f"({WALK})()"))); assert len(REF) >= 3, REF
            no_page_error(r)
        finally: r.close()
def cancelled():
    with sync_playwright() as p:
        r, pg = page(p, 8872, "/tmp/wd_raw_recovery_cancel")
        try:
            pg.evaluate(ARM); pg.set_input_files("#pick", FILES)
            wait_for_js(pg, "window.__at !== null", 240000); at = pg.evaluate("window.__at")
            wait_for_js(pg, IDLE, 120000)
            n = pg.evaluate("ST.files.length"); assert n < 3, f"the cancel came too late: {at}"
            clean = f"({WALK})().then(o => {{ const k = Object.keys(o); return !k.some(x => x.endsWith('.part')) && k.filter(x => x.startsWith('files/')).length === ST.files.length; }})"
            try: wait_for_js(pg, clean, 12000)      # the cancelled files go within a few seconds
            except TimeoutError: pass
            o = pg.evaluate(f"({WALK})()")
            assert pg.evaluate(clean), f"left in OPFS after «Cancel» with {n} rows: {sorted(o)} (rows at the cancel {at})"
            assert all(REF.get(k) == v for k, v in indexes(o).items()), "an index after «Cancel» is not the one of a whole load"
            pg.set_input_files("#pick", FILES); wait_for_js(pg, LOADED % 3, 240000)
            got = indexes(pg.evaluate(f"({WALK})()")); assert got == REF, ("indexes after the second try", sorted(got), sorted(REF))
            no_page_error(r)
        finally: r.close()
def no_room():
    with sync_playwright() as p:
        r, pg = page(p, 8873, "/tmp/wd_raw_recovery_room")
        try:
            cdp = pg.context.new_cdp_session(pg); one = FILES[0]; size = os.path.getsize(one); ups = 0
            pg.evaluate("() => { const u = window.upload; window.__ups = 0; window.upload = async (...a) => { try { return await u(...a); } finally { window.__ups++; } }; }")
            # the engine's own words for every error, printed when a check fails
            pg.evaluate("async () => { const rb = await window.MZLAB_RUST_READY, ask = rb.rpc; window.__said = []; rb.rpc = async (...a) => { const r = await ask(...a); if (r.error || r.dead) window.__said.push([a[0].op, r.error || 'engine lost']); return r; }; }")
            def give(extra):      # the .raw given with `extra` bytes free: rows, notice, OPFS
                nonlocal ups
                cdp.send("Storage.overrideQuotaForOrigin", {"origin": f"http://127.0.0.1:{r.port}", "quotaSize": pg.evaluate("navigator.storage.estimate().then(e => e.usage)") + extra})
                pg.set_input_files("#pick", one); ups += 1; wait_for_js(pg, f"window.__ups >= {ups} && {IDLE}", 240000)
                return pg.evaluate("ST.files.map(f => f.name)"), " ".join(pg.evaluate("document.getElementById('unopen').innerText").split()), pg.evaluate(f"({WALK})()")
            for extra in (0, 0, size // 20):      # with no byte left the browser refuses to create the first file: twice in a minute switched the engine off (#7197)
                rows, said, o = give(extra)
                why = (extra, rows, said, pg.evaluate("CONVROWS.rows.map(r => [r.state, r.msg])"), pg.evaluate("window.__said"))
                assert not rows and "Not enough space" in said, ("no room for the index either: refused, and the message says why", why)
                assert pg.evaluate("window.MZLAB_RUST_READY.then(rb => !rb.disabled && rb.stats.restarts === 0)"), ("a full storage stopped the engine", why)
            try: wait_for_js(pg, f"({WALK})().then(o => !Object.keys(o).length)", 12000)
            except TimeoutError: pass
            o = pg.evaluate(f"({WALK})()"); assert not o, ("a refused file leaves nothing", sorted(o))
            rows, said, o = give(size // 2)
            assert len(rows) == 1 and not [k for k in o if k.startswith("files/nat~") or k.endswith(".part")], ("room for the index alone: read in place, no copy", rows, said, sorted(o))
            wait_for_js(pg, LOADED % 1, 240000); first = indexes(pg.evaluate(f"({WALK})()"))
            assert first and all(REF.get(k) == v for k, v in first.items()), ("index of the file read in place", sorted(first))
            rows, said, o = give(2 * 2**30)
            assert len(rows) == 1 and indexes(o) == first, ("given again: the same row and index", rows, said, sorted(o))
            no_page_error(r)
        finally: r.close()
step("three .raw load whole: the indexes to compare with", reference)
step("«Cancel» while a .raw is indexed leaves no copy or index without its row; given again, the indexes are those of a first load", cancelled)
step("a .raw with no room is refused and leaves nothing; with room for its index alone it is read in place, with the index of a first load; given again it keeps its one row", no_room)
shutil.rmtree(D, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
