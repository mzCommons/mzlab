"""«Scan functions» in the context menu of a file (LOCK-MASS-CORRECT, #6737): the function read as lock mass becomes MS2 and back, on an invented Waters file. The index in OPFS is
the one the engine writes (tests/test_functions_wasm.py), survives a reload, the automatic reading stays marked, and a file without such a function has no entry."""
# covers: mzlab/web/file-functions.js, mzlab/web/lr-functions.js, mzlab/web/rust-functions.js
import sys, os, shutil, subprocess; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_saved import saved
import pathlib
D = pathlib.Path(__file__).resolve().parent / "shots" / "functions_tmp"; shutil.rmtree(D, ignore_errors=True); D.mkdir(parents=True)
for name, flags in (("lock.mzML", ["--reference"]), ("mse.mzML", []), ("ms1.mzML", ["--ms1"])): subprocess.run([sys.executable, str(ROOT / "tools" / "waters_mzml.py"), str(D / name), *flags], check=True)
SHOTS = os.environ.get("MZLAB_FUNCTIONS_SHOTS")
step = steps = Steps()
PARTS = "E.files.filter(f => !f.gone).map(f => f.file).sort()"
ROWS = "[...document.querySelectorAll('#ctx .ctxsub [role=menuitemcheckbox]')].map(r => [r.getAttribute('aria-label'), r.getAttribute('aria-checked')])"
HASH = "async n => { const d = await (await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab')).getDirectoryHandle('idx'); const b = await (await (await d.getFileHandle(n + '.mzidx')).getFile()).arrayBuffer(); return [...new Uint8Array(await crypto.subtle.digest('SHA-256', b))].map(x => x.toString(16).padStart(2, '0')).join(''); }"
def shot(pg, name):
    if SHOTS: pg.screenshot(path=f"{SHOTS}/{name}.png")
def loaded(pg):
    ready(pg, timeout=180000); drawer(pg); pg.wait_for_function("window.qqReady === true", timeout=60000); pg.wait_for_selector("#flst .fl .nm", state="attached", timeout=60000); wait_still(pg, "#flst")
    for c in pg.locator("#flst .fgh .chv[aria-expanded=false]").all()[::-1]: c.click()      # a session taken up again keeps its groups folded
    pg.wait_for_selector("#flst .fl .nm", timeout=20000); wait_still(pg, "#flst")
def open_menu(pg, file):
    k = pg.evaluate("n => E.files.findIndex(f => f.file.split('#')[0] === n && !f.gone)", file)
    pg.evaluate("k => { const f = E.files[k], r = document.querySelector('#flst .fl .nm').getBoundingClientRect(); return fileCtx(new MouseEvent('contextmenu', { clientX: r.left + 20, clientY: r.top + 8, bubbles: true, cancelable: true }), f); }", k)
    pg.wait_for_selector("#ctx", state="visible", timeout=20000)
def choose(pg, file, label):
    open_menu(pg, file); pg.locator("#ctx > *").filter(has_text="Scan functions").first.hover(); pg.wait_for_selector("#ctx .ctxsub [role=menuitemcheckbox]", state="visible", timeout=10000)
    pg.locator("#ctx .ctxsub [role=menuitemcheckbox]").filter(has_text=label).first.click()
r = Run(port=free_port(), wd="/tmp/wd_functions")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1280, "height": 860})
        pg.set_input_files("#pickdir", str(D)); loaded(pg); wait_for_js(pg, f"{PARTS}.length === 6", 60000)
        auto = pg.evaluate(HASH, "lock.mzML")
        def automatic():
            assert pg.evaluate(PARTS)[:2] + pg.evaluate(PARTS)[4:] == ["lock.mzML#LOCK", "lock.mzML#MS1", "mse.mzML#MS1", "mse.mzML#MS2"], pg.evaluate(PARTS)
            open_menu(pg, "lock.mzML")
            actions = pg.locator("#ctx > [role=menuitem]")
            assert pg.locator("#ctx > .menu-title b").inner_text() == pg.evaluate("E.files.find(f => f.file.startsWith('lock.mzML')).label")
            assert pg.locator("#ctx").bounding_box()["width"] == 260
            assert actions.evaluate_all("rows => rows.every(r => r.getBoundingClientRect().height >= 28)")
            assert pg.locator("#ctx > hr + [role=menuitem]:has(.remove)").inner_text() == "Remove all files from session"
            assert actions.count() == actions.locator(":scope > .ic[aria-hidden=true] > svg.file-action").count() > 0
            assert not pg.locator("#ctx > hr:is(:first-child, :last-child), #ctx > hr + hr").count()
            pg.locator("#ctx > *").filter(has_text="Scan functions").first.hover(); pg.wait_for_selector("#ctx .ctxsub [role=menuitemcheckbox]", state="visible", timeout=10000)
            assert pg.evaluate(ROWS) == [["Function 2: MS2", "false"], ["Function 2: lock mass (automatic)", "true"]], pg.evaluate(ROWS)
            shot(pg, "menu-1280"); pg.keyboard.press("Escape"); pg.keyboard.press("Escape")
        step("The automatic reading is the checked row", automatic)
        def correct():
            choose(pg, "lock.mzML", "Function 2: MS2"); wait_for_js(pg, f"{PARTS}.includes('lock.mzML#MS2')", 30000)
            f = pg.evaluate("(({acq, functions}) => ({acq, functions}))(E.files.find(f => f.file === 'lock.mzML#MS2'))")
            assert f["functions"] == "2=ms2" and "DIA" in f["acq"], f
            assert pg.evaluate("E.files.filter(f => !f.gone).length") == 6
            assert pg.evaluate(HASH, "lock.mzML") != auto
            shot(pg, "corrected-1280")
        step("Lock mass to MS2: the part, its mode and the index", correct)
        def draws():
            k = pg.evaluate("E.files.findIndex(f => f.file === 'lock.mzML#MS2')")
            y = pg.evaluate("async k => (await J(`api/chrom?k=${k}&kind=tic&level=2`))", k)
            assert any(len(t.get("y", [])) for t in (y.get("traces") or [y])), str(y)[:200]
        step("The corrected part has its chromatogram", draws)
        def reload():
            saved(pg); pg.reload(); loaded(pg); wait_for_js(pg, f"{PARTS}.length === 6", 60000)
            assert "lock.mzML#MS2" in pg.evaluate(PARTS), pg.evaluate(PARTS)
        step("The choice survives a reload", reload)
        def back():
            choose(pg, "lock.mzML", "Function 2: lock mass (automatic)"); wait_for_js(pg, f"{PARTS}.includes('lock.mzML#LOCK')", 30000)
            assert pg.evaluate(HASH, "lock.mzML") == auto, "the automatic index is not back"
        step("Back to the automatic reading: the same index bytes", back)
        def other():
            choose(pg, "mse.mzML", "Function 2: lock mass"); wait_for_js(pg, f"{PARTS}.includes('mse.mzML#LOCK')", 30000)
            choose(pg, "mse.mzML", "Function 2: MS2 (automatic)"); wait_for_js(pg, f"{PARTS}.includes('mse.mzML#MS2')", 30000)
        step("MS2 to lock mass and back", other)
        def ms1():
            names = "E.files.find(f => f.file === 'ms1.mzML#MS1')?.scan_names.join()"; auto1 = pg.evaluate(HASH, "ms1.mzML")
            assert pg.evaluate(names) == "MS,Lock mass", pg.evaluate(names)
            choose(pg, "ms1.mzML", "Function 3: MS1"); wait_for_js(pg, f"{names} === 'MS (functions 1, 3)'", 30000)
            open_menu(pg, "ms1.mzML"); pg.locator("#ctx > *").filter(has_text="Scan functions").first.hover(); pg.wait_for_selector("#ctx .ctxsub [role=menuitemcheckbox]", state="visible", timeout=10000)
            assert pg.evaluate(ROWS)[2:] == [["Function 3: MS1", "true"], ["Function 3: lock mass (automatic)", "false"]], pg.evaluate(ROWS)
            pg.keyboard.press("Escape"); pg.keyboard.press("Escape")
            choose(pg, "ms1.mzML", "Function 3: lock mass (automatic)"); wait_for_js(pg, f"{names} === 'MS,Lock mass'", 30000)
            assert pg.evaluate(HASH, "ms1.mzML") == auto1, "the automatic index is not back"
        step("A lock mass written as MS1 (#7266): to MS1 and back", ms1)
        def keyboard():
            for w, h in ((1024, 768), (768, 1024), (1440, 900), (390, 844), (640, 320)):
                pg.set_viewport_size({"width": w, "height": h}); drawer(pg); wait_still(pg, "#flst"); open_menu(pg, "lock.mzML")
                pg.evaluate("[...document.querySelectorAll('#ctx > *')].find(x => x.textContent.startsWith('Scan functions')).focus()"); pg.keyboard.press("ArrowRight")
                pg.wait_for_selector("#ctx .ctxsub [role=menuitemcheckbox]", state="visible", timeout=5000)
                assert pg.evaluate("document.activeElement.getAttribute('role')") == "menuitemcheckbox"
                b = pg.evaluate("(r => [r.left, r.right, r.top, r.bottom])([...document.querySelectorAll('#ctx .ctxsub')].find(x => !x.hidden).getBoundingClientRect())")
                assert pg.evaluate("""() => {
                    const child = document.querySelector('#ctx .ctxsub:not([hidden])'), r = child.getBoundingClientRect();
                    return child.contains(document.elementFromPoint(r.right - 12, r.bottom - 12));
                }"""), (w, h, b)
                assert b[0] >= 0 and b[1] <= w and b[2] >= 0 and b[3] <= h, (w, h, b)
                assert pg.evaluate("[...document.querySelectorAll('#ctx .ctxsub [role=menuitemcheckbox]')].every(x => x.getBoundingClientRect().height < 36)"), f"a row of the submenu wraps at {w} px"
                shot(pg, f"menu-{w}"); pg.keyboard.press("Escape"); pg.keyboard.press("Escape")
        step("Keyboard, tablet in both orientations: the submenu stays in the window", keyboard)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
shutil.rmtree(D, ignore_errors=True)
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
