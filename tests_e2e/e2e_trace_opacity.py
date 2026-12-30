"""Trace opacity affects only the selected on-screen stroke."""
# covers: mzlab/web/eventi.js, mzlab/web/grafici.js, mzlab/web/panel-menu.js, mzlab/web/app-panels.css
from lib import ROOT, Run, free_port, ready, sync_playwright, wait_for_js
from lib_hr import load


def open_control(pg):
    pg.evaluate("setActive(window.chart); chart.cv.focus()")
    pg.keyboard.press("Shift+F10")
    pg.locator("#ctx").wait_for()
    if not pg.locator('#ctx [data-azione="chrom.opacity"]').count():
        pg.locator('#ctx [data-azione="menu.more"]').press("Enter")
    pg.get_by_role("menuitem", name="Trace opacity", exact=True).press("Enter")
    dialog = pg.get_by_role("dialog", name="Trace opacity")
    dialog.wait_for()
    return dialog


def paint(pg, exporting=False):
    return pg.evaluate("""async exporting => {
        const ctx = chart.cv.getContext("2d"), stroke = ctx.stroke, faded = [];
        const old = EXPORTING;
        ctx.stroke = function(...args) {
            if (this.globalAlpha < 1) faded.push([this.strokeStyle, this.globalAlpha]);
            return stroke.apply(this, args);
        };
        try {
            EXPORTING = exporting;
            await draw(chart);
            return {faded, image: exporting ? chart.cv.toDataURL() : null};
        } finally { EXPORTING = old; ctx.stroke = stroke; }
    }""", exporting)


def check_anchor_and_layout(pg):
    x = pg.evaluate("""() => {
        const cv = chart.cv, r = cv.getBoundingClientRect(), x = Math.floor(r.right - 32);
        cv.dispatchEvent(new MouseEvent("contextmenu", {clientX:x, clientY:r.top + r.height / 2, bubbles:true, cancelable:true}));
        return x;
    }""")
    pg.locator("#ctx").wait_for()
    assert pg.locator("#ctx").evaluate("(m,x) => m.getBoundingClientRect().right < x", x)
    pg.keyboard.press("Escape")
    dialog = open_control(pg)
    layout = dialog.get_by_role("combobox", name="Trace layout")
    layout.select_option("stk")
    pg.keyboard.press("Escape")
    wait_for_js(pg, "document.activeElement === chart.cv")
    assert pg.evaluate("chart.mode !== 'stk'")
    for mode in ("stk", "ovl"):
        dialog = open_control(pg)
        layout.select_option(mode)
        dialog.get_by_role("button", name="Apply").click()
        wait_for_js(pg, f"chart.mode === '{mode}' && document.activeElement === chart.cv")


with sync_playwright() as pw:
    run = Run(port=free_port(), wd="/tmp/wd_trace_opacity")
    try:
        pg = run.page(pw, flow_hidden=True, viewport={"width": 1440, "height": 920})
        load(pg, [ROOT / "mzlab/web/esempi" / f for f in ("FullScan-0min.mzML", "FullScan-10min.mzML")], wait=0, n=2)
        ready(pg)
        pg.evaluate("window.chart=E.panels.find(p=>p.type==='chrom'); setActive(chart)")
        wait_for_js(pg, "chart._a?.sr?.length === 1")
        dialog = open_control(pg)
        slider = dialog.get_by_role("slider", name="Opacity")
        slider.press("Home")
        pg.keyboard.press("Escape")
        wait_for_js(pg, "document.activeElement === chart.cv")
        assert not paint(pg)["faded"]
        pg.evaluate("E.files.forEach(f=>f.vis=true); syncBrowse(); redrawAll()")
        wait_for_js(pg, "chart._a?.sr?.length===2 && chart._a.chromFigure?.()")
        check_anchor_and_layout(pg)
        before = paint(pg, True)
        pg.evaluate("draw(chart)")
        dialog = open_control(pg)
        select = dialog.get_by_role("combobox", name="Trace", exact=True)
        select.select_option(index=1)
        slider.press("ArrowLeft")
        assert dialog.locator("output").inner_text() == "95%"
        dialog.get_by_role("button", name="Apply").click()
        wait_for_js(pg, "document.activeElement === chart.cv")
        color = pg.evaluate("chart._a.sr[1].color.toLowerCase()")
        assert paint(pg)["faded"] == [[color, 0.95]]
        assert paint(pg, True) == before, "Display opacity changed the exported rendering"
        pg.evaluate("draw(chart)")
        dialog = open_control(pg)
        select.select_option(index=0)
        assert slider.input_value() == "100"
        select.select_option(index=1)
        assert slider.input_value() == "95"
        slider.press("End")
        dialog.get_by_role("button", name="Apply").click()
        wait_for_js(pg, "document.activeElement === chart.cv")
        assert not paint(pg)["faded"]
        assert not [e for e in run.errs if e[0] in ("pageerror", "console.error")]
        print("OK trace selection, cancellation, export and reset")
    finally:
        run.close()
