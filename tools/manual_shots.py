"""Takes the screenshots of the user documentation (docs/manual/img/) from the built site, with the anonymous example files of mzlab/web/esempi/.

    python3 tools/prepara_sito.py            # the site with its Rust engine, once
    python3 tools/manual_shots.py            # every picture
    python3 tools/manual_shots.py map xic    # only these

Each picture is one function of SHOTS; a picture that fails is reported and the others still run (exit 1 at the end).
The pictures are never edited by hand: change the function and run it again. Light theme, English, 1400 px wide, device scale 1
(the documentation shows them scaled down; a larger scale would only make the repository heavier).
"""
from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tests_e2e"))
from lib import Run, loaded, open_first, ready, sync_playwright, wait_for_js, stage  # noqa: E402
from manual_shots_hr import SHOTS as HR_SHOTS  # noqa: E402  (series views and MS2 comparison)
from manual_shots_draw import SHOTS as DRAW_SHOTS  # noqa: E402  (Draw cards)

OUT = ROOT / "docs" / "manual" / "img"
EX = ROOT / "mzlab" / "web" / "esempi"
FULL = sorted(EX.glob("FullScan-*.mzML"))
MRM = sorted(EX.glob("MRM-Std-*.mzML"))
HR = sorted(EX.glob("HRMS-*.mzML"))
VIEW = {"width": 1400, "height": 900}
# no transition or caret in a picture: a button caught half way through its hover fade made two runs differ by a few pixels
STILL = "*, *::before, *::after { transition: none !important; animation: none !important; caret-color: transparent !important; }"


def panel(pg, kind: str, name: str) -> None:
    """Screenshot of the first panel of one kind (chrom, spec, xic, mrm, map)."""
    pg.locator(f".pnl.{kind}").first.screenshot(path=str(OUT / name))


def load(pg, files) -> None:
    stage(pg, files)
    open_first(pg)
    ready(pg)
    pg.wait_for_timeout(600)


def apex(pg) -> float:
    return pg.evaluate("()=>{const p=E.panels.find(q=>q.type==='chrom');const s=p._a.sr[0];let m=0;s.ys.forEach((v,i)=>{if(v>s.ys[m])m=i});return s.x[m]}")


def click_at_rt(pg, rt: float) -> None:
    c = pg.evaluate("rt=>{const p=E.panels.find(q=>q.type==='chrom'),r=p.cv.getBoundingClientRect();return {x:r.left+p._a.X(rt),y:r.top+r.height/2}}", rt)
    pg.mouse.click(c["x"], c["y"])
    ready(pg)


def shot_start(pg) -> None:
    pg.screenshot(path=str(OUT / "start.png"))


def shot_flow(pg) -> None:
    """Show the initial selection with all five bundled full-scan examples."""
    from playwright.sync_api import expect

    pg.locator("#demobtn").click()
    pg.locator('#demochoice [data-demo="full"]').click()
    pg.wait_for_function("ST.files.length === 5")
    loaded(pg)
    pg.locator("#flow-start").click()
    review = pg.locator("#flow-review")
    start = review.get_by_role("button", name="Start", exact=True)
    expect(start).to_be_enabled(timeout=60000)
    review.locator("#flow-step-identify").click()
    review.locator(".flow-goal label").filter(has_text="All signals").first.click()
    expect(review.locator(".flow-goal input").first).to_be_checked()
    expect(start).to_be_enabled(timeout=60000)
    review.locator("#flow-step-files").click()
    expect(review).to_contain_text("All 5 open files")
    sample = review.get_by_role("checkbox", name="FullScan-5min.mzML", exact=True)
    sample.uncheck()
    expect(review).to_contain_text("4 of 5 open files")
    sample.check()
    expect(review).to_contain_text("All 5 open files")
    expect(start).to_be_enabled(timeout=60000)
    pg.mouse.move(2, 2)
    # Frame the file selection above the separate preview charts.
    files = review.locator(".flow-files").bounding_box()
    clip = {"x": 0, "y": 0, "width": VIEW["width"], "height": round(files["y"] + files["height"] + 6)}
    pg.screenshot(path=str(OUT / "flow-start.png"), clip=clip)


def shot_full(pg) -> None:
    load(pg, FULL)
    click_at_rt(pg, apex(pg))
    pg.screenshot(path=str(OUT / "data-overview.png"))
    panel(pg, "chrom", "chromatogram.png")
    panel(pg, "spec", "spectrum.png")
    top = pg.evaluate("()=>{const p=E.panels.find(q=>q.type==='spec'),d=p._a.data[0].d;let m=0;d.y.forEach((v,i)=>{if(v>d.y[m])m=i});"
                      "const r=p.cv.getBoundingClientRect();return {x:r.left+p._a.X(d.mz[m]),y:r.top+r.height/2}}")
    pg.mouse.click(top["x"], top["y"], button="right")
    wait_for_js(pg, "document.querySelectorAll('#ctx div').length>0")
    pg.locator("#ctx div", has_text="Extract XIC").first.click()
    wait_for_js(pg, "E.panels.some(p=>p.type==='xic' && p._a)")
    ready(pg)
    pg.locator(".pnl.xic").first.scroll_into_view_if_needed()
    panel(pg, "xic", "xic.png")


def shot_mrm(pg) -> None:
    load(pg, MRM)
    loc = pg.locator(".pnl.mrm, .pnl.chrom").first
    loc.screenshot(path=str(OUT / "mrm.png"))


def shot_hr(pg) -> None:
    load(pg, HR[:1])
    click_at_rt(pg, apex(pg))
    panel(pg, "spec", "hr-spectrum.png")


def shot_map(pg) -> None:
    load(pg, FULL[:1])
    pg.click("#np-map")
    wait_for_js(pg, "E.panels.some(p=>p.type==='map')", 60000)
    ready(pg)
    pg.wait_for_timeout(1500)
    pg.locator(".pnl.map").first.scroll_into_view_if_needed()
    panel(pg, "map", "map.png")


def shot_tools(pg) -> None:
    load(pg, FULL[:1])
    pg.click("#stbar [data-cmd=ptable]")
    pg.wait_for_timeout(500)
    pg.screenshot(path=str(OUT / "periodic-table.png"))
    pg.keyboard.press("Escape")


def shot_search(pg) -> None:
    """Show both commands available before opening a file."""
    pg.keyboard.press("Control+k")
    pg.wait_for_selector("#pal-in:focus")
    pg.fill("#pal-in", "peptide")
    pg.locator("#pal-l .pal-t").get_by_text("Peptide panel", exact=True).wait_for()
    pg.locator("#paletta .pal-b").screenshot(path=str(OUT / "search.png"))


def side(pg, tab: str, name: str) -> None:
    """Screenshot of the side panel with the tool `tab` open (the panel and the charts beside it)."""
    pg.evaluate("t => BARRA.show(t)", tab)
    ready(pg)
    pg.mouse.move(2, 2)                      # no tooltip of a chart over the picture
    pg.wait_for_function("!document.querySelector('.tip.on, #tip.on')")
    pg.screenshot(path=str(OUT / name))


def shot_side(pg) -> None:
    load(pg, FULL[:1])
    click_at_rt(pg, apex(pg))
    side(pg, "lists", "contaminants.png")
    side(pg, "addloss", "calculator.png")


def shot_formulas_menu(pg) -> None:
    load(pg, HR[:1])
    pg.locator("#stbar [data-cmd=form]:visible .tb-car").click()
    menu = pg.locator('[role="menu"]:visible').filter(has_text="Peptide search")
    menu.screenshot(path=str(OUT / "formulas-menu.png"))


def shot_scan_menu(pg) -> None:
    load(pg, HR[:1])
    scan = pg.locator("#stbar .tb-split:visible").filter(has_text="Scan")
    scan.locator(".tb-car").click()
    menu = pg.locator('[role="menu"]:visible').filter(has_text="Precursor tree")
    menu.screenshot(path=str(OUT / "scan-menu.png"))


def shot_scans(pg) -> None:
    load(pg, HR[:1])
    click_at_rt(pg, apex(pg))
    side(pg, "lst", "scan-list.png")


def shot_integration(pg) -> None:
    """The XIC of the main peak of the first Full Scan file with its integration drawn; then the same with the table of areas."""
    load(pg, FULL[:1])
    click_at_rt(pg, apex(pg))
    top = pg.evaluate("()=>{const p=E.panels.find(q=>q.type==='spec'),d=p._a.data[0].d;let m=0;d.y.forEach((v,i)=>{if(v>d.y[m])m=i});"
                      "const r=p.cv.getBoundingClientRect();return {x:r.left+p._a.X(d.mz[m]),y:r.top+r.height/2}}")
    pg.mouse.click(top["x"], top["y"], button="right")
    wait_for_js(pg, "document.querySelectorAll('#ctx div').length>0")
    pg.locator("#ctx div", has_text="Extract XIC").first.click()
    wait_for_js(pg, "E.panels.some(p=>p.type==='xic' && p._a)")
    ready(pg)
    pg.locator(".pnl.xic").first.scroll_into_view_if_needed()
    c = pg.evaluate("()=>{const p=E.panels.find(q=>q.type==='xic'),s=p._a.sr[0];let m=0;s.ys.forEach((v,i)=>{if(v>s.ys[m])m=i});"
                    "const r=p.cv.getBoundingClientRect();return {x:r.left+p._a.X(s.x[m]),y:r.top+r.height/2}}")
    pg.mouse.click(c["x"], c["y"], button="right")
    wait_for_js(pg, "document.querySelectorAll('#ctx div').length>0")
    pg.locator("#ctx div", has_text="Integrate peak").first.click()
    wait_for_js(pg, "E.panels.find(q=>q.type==='xic').ints.length>=1")
    ready(pg)
    pg.mouse.move(2, 2)
    pg.locator(".pnl.xic").first.scroll_into_view_if_needed()
    panel(pg, "xic", "integration.png")


def shot_isotopes(pg) -> None:
    """The theoretical isotope pattern of a formula over the Full Scan spectrum of the 364 cluster."""
    load(pg, FULL[:1])
    click_at_rt(pg, 14.3)
    pg.evaluate("(async()=>{const p=E.panels.find(q=>q.type==='spec'&&q._a);await loadScript('iso-overlay.js');"
                "await ISOOVER.set(p,{formula:'C20H13NO6',ad:'[M+H]+'})})()")
    ready(pg)
    pg.mouse.move(2, 2)
    panel(pg, "spec", "isotope-pattern.png")


def shot_draw(pg) -> None:
    """The Drawing view with one structure (flufenacet) and the formula and mass Draw prints under it."""
    pg.click("#nav [data-v=draw]")
    pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=90000)
    k = "document.getElementById('kframe').contentWindow.ketcher"
    pg.evaluate(k + ".setMolecule('CC(C)N(C(=O)COc1nnc(s1)C(F)(F)F)c1ccc(F)cc1')")
    wait_for_js(pg, "document.getElementById('kframe').contentWindow.ketcher.editor.render.paper.canvas.querySelectorAll('#mzlab-labels text').length>=2", 60000)
    pg.wait_for_timeout(500)
    pg.mouse.move(2, 2)
    pg.screenshot(path=str(OUT / "draw.png"))


SHOTS = {"start": shot_start, "flow": shot_flow, "full": shot_full, "mrm": shot_mrm, "hr": shot_hr, "map": shot_map, "tools": shot_tools, "search": shot_search, "side": shot_side, "scans": shot_scans, "scan-menu": shot_scan_menu, "formulas-menu": shot_formulas_menu, "integration": shot_integration, "isotopes": shot_isotopes, "draw": shot_draw, **HR_SHOTS, **DRAW_SHOTS}


def main(names: list[str]) -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    failed = []
    for name in names or list(SHOTS):
        r = Run()
        try:
            with sync_playwright() as p:
                pg = r.page(p, viewport=VIEW, flow_hidden=True)      # storage untouched: the picture shows the default, as users see it
                pg.add_style_tag(content=STILL)
                SHOTS[name](pg)
                print(f"{name}: ok", file=sys.stderr)
        except Exception as e:  # one picture failing leaves the others
            failed.append(name)
            print(f"{name}: FAILED {str(e).splitlines()[0][:300]}", file=sys.stderr)
        finally:
            r.close()
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
