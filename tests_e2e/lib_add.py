"""Shared e2e helper: click one of the Add controls (#np-chrom, #np-spec, #np-map, #np-mrm) when they may be folded into the + menu."""


ADD = {"#np-chrom": "chrom", "#np-spec": "spec", "#np-map": "map", "#np-mrm": "mrm"}


def click(real, pg, direct):
    """The plain click of a test on an Add control (lib.py): the width of the fonts of the machine decides if the labels fit, so the same window can show the + menu."""
    click_add(pg, direct, ADD[direct], real)


def click_add(pg, direct, cmd, real=None):
    """Click `direct` (e.g. "#np-map") when its label is shown, else open the + menu and pick `cmd` (e.g. "map").
    It waits for either to be visible first: the + trigger appears only after the bar measured itself, so a bare is_visible check could see neither."""
    shown = "(s => { const e = document.querySelector(s); return !!e && !e.hidden && e.getClientRects().length > 0 && getComputedStyle(e).visibility !== 'hidden'; })"
    pg.wait_for_function(f"() => {shown}('{direct}') || {shown}('#np-add-panel')")
    if pg.evaluate(f"() => {shown}('{direct}')"):
        (real or type(pg).click)(pg, direct)
    else:
        pg.click("#np-add-panel")
        pg.click(f"#stmenu [data-cmd={cmd}]")
