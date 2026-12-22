"""«Group by» on what the files tell, not their names (#6150, #6151) and one row for a DIA file (#6152): Instrument and Folder are in the menu beside
«Acquisition mode»; without a value they are grey with the reason; the choice is ONE undoable step, survives a reload and takes the files that arrive later.
The one row of a DIA file ticks, colours and removes both its parts; a PRM file keeps two rows (its MS2 panel does not follow the Full Scan)."""
import sys, os, shutil; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import pathlib
sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici as ds, numpy as np
from synthetic_data_series import dia
D = pathlib.Path(__file__).resolve().parent / "shots" / "groups_facts_tmp"; shutil.rmtree(D, ignore_errors=True)
for sub in ("lab/day 1", "lab/day 2", "late/day 2", "hr"): (D / sub).mkdir(parents=True)
ds.full_scan(D / "src.mzML", 5, np.random.default_rng(2))
SRC = (D / "src.mzML").read_text(encoding="utf-8"); assert SRC.count('name="3200 QTRAP"') == 1
def put(rel, maker):
    line = next(x for x in SRC.split("<cvParam") if 'name="3200 QTRAP"' in x).split("/>")[0]
    new = {"A": line, "B": line.replace("3200 QTRAP", "LTQ XL").replace("MS:1000651", "MS:1000854")}.get(maker)
    (D / rel).write_text(SRC.replace(f"<cvParam{line}/>", f"<cvParam{new}/>" if new else ""), encoding="utf-8")
# the names tell neither the instrument nor the folder
put("lab/day 1/alfa.mzML", "A"); put("lab/day 1/bravo.mzML", "B"); put("lab/day 2/carlo.mzML", "A"); put("lab/day 2/delta.mzML", "")
put("late/day 2/echo.mzML", "B"); SOLO = ["MQ_a.mzML", "MQ_b.mzML", "TW_a.mzML", "TW_b.mzML"]      # the names have a matrix, so the button is there
for n in SOLO: put(n, "")
dia(D / "hr/dia_a.mzML", np.random.default_rng(67)); dia(D / "hr/dia_b.mzML", np.random.default_rng(68))
def prm(path, rng):
    """Three fixed narrow windows after every survey scan: the look of a PRM. Invented numbers."""
    ions = [(364.4, 8.0, 0.06, 2e7), (250.2, 3.0, 0.06, 1e6)]; rts = np.arange(0.5, 14.0, 0.12); specs, tic, i = [], [], 0
    for rt in rts:
        mz, it = ds._scan_ions(rt, rng, ions); specs.append(ds._spec(i, rt, mz, it)); tic.append(it.sum()); i += 1
        for k, m in enumerate((250.2, 310.2, 364.4)):
            specs.append(ds._spec(i, rt + 0.004 * (k + 1), np.sort(rng.uniform(60, m, 6)), rng.lognormal(7.6, 0.6, 6), level=2, prec=m, ce=25.0, iso=(m - 0.5, m + 0.5))); i += 1
    ds._write(path, specs, [ds._chrom(0, "TIC", rts, tic)])
prm(D / "hr/prm_c.mzML", np.random.default_rng(69))
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_groups_facts.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:300]))
LABELS = "Object.fromEntries(E.files.filter(f => !f.gone).map(f => [fileBase(f.file).replace(/\\.mzML$/, ''), f.ugrp || null]))"
HEADS = "[...document.querySelectorAll('#flst .fgh[data-ug]')].map(g => g.dataset.ug)"
ITEM = "document.querySelectorAll('.gby-menu [role=menuitemradio]')"
SHOTS = os.environ.get("MZLAB_FACTS_SHOTS")
def shot(pg, name):
    if SHOTS: pg.screenshot(path=f"{SHOTS}/{name}.png")
def labels(pg): return pg.evaluate(LABELS)
def item(pg, text): return pg.locator(".gby-menu [role=menuitemradio]").filter(has=pg.locator("span", has_text=text)).first
def open_menu(pg, tap=False):
    (pg.tap if tap else pg.click)("#sb-by"); wait_for_js(pg, f"!!document.querySelector('.gby-menu') && {ITEM}.length > 3", 10000)
def loaded(pg, n):
    ready(pg, timeout=180000); drawer(pg); pg.wait_for_selector("#flst .fl .nm", timeout=60000); pg.wait_for_function("window.qqReady === true", timeout=60000)
    wait_for_js(pg, f"new Set(E.files.filter(f => !f.gone).map(f => fileBase(f.file))).size === {n}", 60000); wait_still(pg, "#flst")
INSTR = {"alfa": "3200 QTRAP", "bravo": "LTQ XL", "carlo": "3200 QTRAP", "delta": None}
FOLD = {"alfa": "day 1", "bravo": "day 1", "carlo": "day 2", "delta": "day 2"}
r = Run(port=9003, wd="/tmp/wd_groups_facts")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1280, "height": 860})
        pg.set_input_files("#pickdir", str(D / "lab")); loaded(pg, 4)      # a folder loads by itself
        def instrument():
            open_menu(pg); names = pg.evaluate(f"[...{ITEM}].map(x => x.querySelector('span').textContent)")
            assert names[:4] == ["Acquisition mode", "None", "Instrument", "Folder"], names
            shot(pg, "menu-1280"); item(pg, "Instrument").click(); wait_for_js(pg, "E.ugBy?.by === 'instrument'", 10000); wait_still(pg, "#flst")
            assert labels(pg) == INSTR, labels(pg)
            assert sorted(pg.evaluate(HEADS)) == ["3200 QTRAP", "LTQ XL"], pg.evaluate(HEADS)
            shot(pg, "instrument-1280")
        step("Instrument: two makers in two groups, the file that names none stays out", instrument)
        def folder():
            open_menu(pg); item(pg, "Folder").click(); wait_for_js(pg, "E.ugBy?.by === 'folder'", 10000); wait_still(pg, "#flst")
            assert labels(pg) == FOLD, labels(pg)
            pg.evaluate("document.activeElement?.blur()"); pg.keyboard.press("Control+z"); wait_for_js(pg, "E.ugBy?.by === 'instrument'", 5000); assert labels(pg) == INSTR, labels(pg)
            pg.keyboard.press("Control+z"); wait_for_js(pg, "!E.ugBy && !E.files.some(f => f.ugrp)", 5000)
            pg.keyboard.press("Control+Shift+z"); pg.keyboard.press("Control+Shift+z"); wait_for_js(pg, "E.ugBy?.by === 'folder'", 5000); assert labels(pg) == FOLD, labels(pg)
        step("Folder: two folders in two groups; each choice is one step of Undo and Redo", folder)
        def reload():
            saved(pg); pg.reload(); wait_for_js(pg, "typeof E !== 'undefined' && E.files.some(f => f.ugrp)", 120000); loaded(pg, 4)
            assert pg.evaluate("E.ugBy.by") == "folder" and labels(pg) == FOLD, labels(pg)
            open_menu(pg); assert item(pg, "Folder").get_attribute("aria-checked") == "true" and not item(pg, "Folder").get_attribute("aria-disabled"), "the folders are lost"
            pg.keyboard.press("Escape")
        step("a reload keeps the groups, the key and the folders", reload)
        def late():
            pg.set_input_files("#pickdir", str(D / "late"))
            loaded(pg, 5); wait_for_js(pg, "E.files.some(f => f.file.startsWith('echo') && f.ugrp)", 15000)
            got = labels(pg); assert got == {"alfa": "day 1", "bravo": "day 1", "carlo": "lab/day 2", "delta": "lab/day 2", "echo": "late/day 2"}, got
        step("a file that arrives later takes the key; two folders with one name carry their parent", late)
        def keyboard():
            pg.locator("#sb-by").focus(); pg.keyboard.press("Enter"); wait_for_js(pg, f"{ITEM}.length > 3", 10000)
            for _ in range(20):
                if "Instrument" in pg.evaluate("document.activeElement.textContent"): break
                pg.keyboard.press("ArrowDown")
            pg.keyboard.press("Enter"); wait_for_js(pg, "E.ugBy?.by === 'instrument'", 10000)
            assert labels(pg) == {**INSTR, "echo": "LTQ XL"}, labels(pg)
        step("Instrument from the keyboard", keyboard)
        pg.close()
        # single files that name no instrument: both entries say why they cannot be used (a tablet in portrait, by touch)
        pg = r.page(p, touch=True); pg.set_viewport_size({"width": 820, "height": 1180})
        pg.set_input_files("#pick", [str(D / n) for n in SOLO]); pg.click("text=Load data"); loaded(pg, 4)
        def grey():
            open_menu(pg, tap=True)
            for name, why in (("Instrument", "do not name their instrument"), ("Folder", "open or drop the folder")):
                it = item(pg, name); assert it.get_attribute("aria-disabled") == "true" and why in it.get_attribute("title") and why in it.inner_text(), (name, it.inner_text())
            shot(pg, "grey-820"); item(pg, "Folder").tap(force=True); assert pg.evaluate("!E.ugBy"), "a grey entry acted"
            while "Folder" not in pg.evaluate("document.activeElement.textContent"): pg.keyboard.press("ArrowDown")
            pg.keyboard.press("Enter"); assert pg.evaluate("!E.ugBy"), "a grey entry acted"
            pg.keyboard.press("Escape"); pg.set_viewport_size({"width": 1180, "height": 820}); drawer(pg); wait_still(pg, "#flst"); open_menu(pg, tap=True)
            item(pg, "Matrix").tap(); wait_for_js(pg, "E.ugBy?.by === 'matrix'", 10000)
        step("single files with no maker: Instrument and Folder are grey with the reason, reachable and inert", grey)
        pg.close()
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        pg.set_input_files("#pick", [str(D / "hr" / n) for n in ("dia_a.mzML", "dia_b.mzML", "prm_c.mzML")]); pg.click("text=Load data"); loaded(pg, 3)
        ROW = "[...document.querySelectorAll('#flst .fl:not(.pr)')].filter(x => E.files[+x.querySelector('input[data-k]').dataset.k].file.startsWith('%s'))"
        PARTS = "(b) => E.files.filter(f => f.file.startsWith(b) && !f.gone).map(f => [f.vis, f.color])"
        def rows(b): return pg.evaluate("(" + ROW % b + ").length")
        def one_row():
            assert pg.evaluate("['dia_a','dia_b','prm_c'].map(b => E.files.filter(f => f.file.startsWith(b)).length)") == [2, 2, 2], "each file has an MS1 and an MS2 part"
            assert [rows(b) for b in ("dia_a", "dia_b", "prm_c")] == [1, 1, 2], [rows(b) for b in ("dia_a", "dia_b", "prm_c")]
            shot(pg, "dia-1440")
        step("a DIA file is one row, a PRM keeps two", one_row)
        def tick():
            box = pg.locator("#flst .fl:not(.pr)", has_text="dia_b").locator("input[data-k]").first; on = box.is_checked(); box.click(); wait_still(pg, "#flst")
            assert [v[0] for v in pg.evaluate(PARTS, "dia_b")] == [not on] * 2, pg.evaluate(PARTS, "dia_b")
            pg.locator("#flst .fl:not(.pr)", has_text="dia_b").locator("input[data-k]").first.click(); wait_still(pg, "#flst")
            assert [v[0] for v in pg.evaluate(PARTS, "dia_b")] == [on] * 2, pg.evaluate(PARTS, "dia_b")
        step("its box ticks both parts", tick)
        def colour():
            before = pg.evaluate(PARTS, "dia_b"); pg.evaluate("colorFile(E.files.find(f => f.file.startsWith('dia_b')), { clientX: 200, clientY: 300, target: document.body, stopPropagation() {}, preventDefault() {} })")
            pg.locator(".sw [data-c]").nth(3).click(); after = pg.evaluate(PARTS, "dia_b")
            assert after[0][1] == after[1][1] != before[0][1], (before, after)
            pg.evaluate("document.activeElement?.blur()"); pg.keyboard.press("Control+z"); wait_for_js(pg, "HISTORY != null", 1000); assert pg.evaluate(PARTS, "dia_b") == before, pg.evaluate(PARTS, "dia_b")
        step("its colour goes to both parts, one step of Undo", colour)
        def remove():
            row = pg.locator("#flst .fl:not(.pr)", has_text="dia_b").first; row.hover(); row.locator(".fl-x").click(); wait_still(pg, "#flst")
            assert pg.evaluate(PARTS, "dia_b") == [] and rows("dia_b") == 0 and rows("dia_a") == 1, pg.evaluate(PARTS, "dia_b")
            pg.evaluate("document.activeElement?.blur()"); pg.keyboard.press("Control+z"); wait_for_js(pg, "E.files.filter(f => f.file.startsWith('dia_b') && !f.gone).length === 2", 10000); wait_still(pg, "#flst")
            assert rows("dia_b") == 1
        step("its × removes both parts, one Undo brings them back", remove)
        def miss():
            assert not pg.evaluate("window.MZLAB_LR_MISS || []"), pg.evaluate("window.MZLAB_LR_MISS")
        step("no engine miss", miss)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
shutil.rmtree(D, ignore_errors=True)
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
