"""A package of Waters UNIFI (`.uep`, invented numbers) opens on the site as native samples, one for each injection: the module `misc` alone reads it, the trace is the total of the scans, a cut copy opens and
says it is cut, and one with ion mobility is told; the lock mass correction goes off and on again from the menu of the file (lettori-famiglie.js; docs/agenti/waters-uep.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/lettori-famiglie.js, mzlab/web/lettore-esterno.js, mzlab/web/formati-noti.js, mzlab/web/file-functions.js, mzlab/web/lr-functions.js, mzlab/web/rust-functions.js, crates/mzlab-lettori/src/uep
import os, shutil, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()

from uep_fixture import SCANS, package, value

d = Path(tempfile.mkdtemp(prefix="e2e_uep_"))
(d / "two.uep").write_bytes(package())
one = package(("Alone",))
(d / "cut.uep").write_bytes(one[:one.index(b"<index>")]); (d / "drift.uep").write_bytes(package(("Mobility",), 200))
LOCK = 1.0002      # the instrument reads 200 ppm high
(d / "lock.uep").write_bytes(package(("Locked",), lock=LOCK))

r = Run(port=free_port(), wd="/tmp/wd_uep")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []; pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori" in q.url and q.url.endswith(".wasm") else None)
        def opens():
            pg.set_input_files("#pick", str(d / "two.uep"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 2", timeout=120000)
            assert asked and all("/misc/" in u for u in asked), asked
            got = pg.evaluate("ST.files.map(f => [f.name, f.n_spectra || f.scans]).sort()"); assert got == [["Earlier.mzML", SCANS], ["Later.mzML", SCANS]], got
            assert pg.evaluate("(async () => (await window.MZLAB_RUST_READY).isNative(ST.files[0].name))()")
        step("each injection of a package is a native sample", opens)
        def points():
            pg.click("#opbtn"); pg.wait_for_function("E.files.length >= 2 && E.pending.length === 0", timeout=120000)
            for k in (0, 1):
                s = pg.evaluate("(async k => (await (await fetch('api/scan?k=' + k + '&sid=2')).json()))", k)
                assert [y for y in s.get("py", s.get("y", [])) if y] == [100, value(2), 100], s
                tic = pg.evaluate("(async k => (await (await fetch('api/chrom?k=' + k + '&level=1')).json()))", k)
                assert tic["y"] == [value(i) + 200 for i in range(SCANS)], tic
        step("the spectra and the trace are those of the package", points)
        def cut():
            pg.set_input_files("#pick", str(d / "cut.uep"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 3", timeout=60000)
            chip = pg.locator("abbr[data-partial]"); chip.first.wait_for(timeout=20000)
            assert chip.count() == 1 and "the file ends early" in chip.get_attribute("title"), chip.all_inner_texts()
        step("a cut package opens, and it is said", cut)
        def told():
            pg.set_input_files("#pick", str(d / "drift.uep"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('channels that mzLab cannot read yet')", timeout=60000)
        step("a package with drift times is told", told)
        def lock_mass():
            pg.set_input_files("#pick", str(d / "lock.uep"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.some(f => f.name.startsWith('lock'))", timeout=60000)
            pg.click("#opbtn"); pg.wait_for_function("E.pending.length === 0 && E.files.some(f => f.file.startsWith('lock'))", timeout=120000)
            state = "E.files.find(f => f.file.startsWith('lock')).lock_mass"
            top = "(async () => (await (await fetch('api/scan?k=' + E.files.findIndex(f => f.file.startsWith('lock')) + '&sid=2')).json()).mz[0])()"
            def menu():
                """The row of the menu of the file: its tick, then a click."""
                pg.evaluate("""() => { const r = document.querySelector('#flst .fl .nm').getBoundingClientRect();
                    return fileCtx(new MouseEvent('contextmenu', { clientX: r.left + 20, clientY: r.top + 8, bubbles: true, cancelable: true }), E.files.find(f => f.file.startsWith('lock'))); }""")
                pg.locator("#ctx > *").filter(has_text="Scan functions").first.hover()
                row = pg.locator("#ctx .ctxsub [role=menuitemcheckbox]", has_text="Lock mass correction"); row.wait_for(timeout=10000)
                ticked = row.get_attribute("aria-checked"); row.click(); return ticked
            on = pg.evaluate(top); assert pg.evaluate(state) == "applied"
            assert menu() == "true"; pg.wait_for_function(state + " === 'off'", timeout=60000)
            off = pg.evaluate(top); assert abs(off / on - LOCK) < 1e-7, (on, off)
            saved(pg); pg.reload(); ready(pg, timeout=180000); pg.wait_for_function("E.pending.length === 0 && E.files.some(f => f.file.startsWith('lock'))", timeout=120000)
            assert (pg.evaluate(state), pg.evaluate(top)) == ("off", off), "the choice is lost by a reload"
            assert menu() == "false"; pg.wait_for_function(state + " === 'applied'", timeout=60000)
            assert pg.evaluate(top) == on
            assert pg.evaluate("E.files.filter(f => f.file.startsWith('Earlier')).every(f => !f.lock_mass)"), "a package without a lock mass has nothing to turn off"
        step("the lock mass correction goes off and on again from the menu", lock_mass)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
