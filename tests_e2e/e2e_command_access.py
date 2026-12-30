"""Follow each Data command through regrouping and Search, independently of layout.
Count actual dispatches at the registry boundary, with synthetic full scans only.
"""
# covers: mzlab/web/barra.js, mzlab/web/toolbar-groups.js, mzlab/web/paletta.js, mzlab/web/azioni.js
import re
from pathlib import Path

from lib import Run, SH, frames, ready, sync_playwright
from synth import write_full


def inventory(pg, loaded=False):
    commands = pg.evaluate("""() => BARRA.commands.filter(c => c.run && !c.link && BARRA.visible(c, true))
        .map(c => [c.id, !!BARRA.why(c)])""")
    ids = dict(commands)
    assert len(ids) == len(commands), commands
    assert pg.evaluate("""() => BARRA.byId('labcont') === BARRA.byId('lists') &&
        ['pubchem', 'bio'].every(id => BARRA.byId(id).link) &&
        BARRA.byId('scan').items.join() === 'hdr,lst,alb,gra' &&
        BARRA.byId('form').items.join() === 'cmp,iso,pep,psea,prot,pdia'""")
    # The window may ship separately. Never offer an unavailable command.
    assert "pep" in ids  # also before tables.js, which holds the page, has loaded
    if "pep" in ids:
        assert not ids["pep"]
    assert set("file calc addloss lists ptable search settings libs".split()) <= ids.keys()
    if loaded:
        for key in "hdr lst method report chrom spec map xic stat panel sideL sideR closeall".split():
            assert not ids[key], key
        for key in "mrm cmp alb gra gradient pressure".split():
            assert ids[key], key
        assert pg.evaluate("""() => [['xic','data.xic'], ['report','app.esporta']].every(([id, action]) =>
            BARRA.byId(id).azione === action && AZIONI.get(action)?.run)""")
    else:
        assert not ids.keys() & {"hdr", "lst", "chrom", "spec", "map", "mrm", "xic"}


def routes(pg, loaded=False):
    # Collect leaves from the real menus. A split button's main part repeats a menu leaf.
    press = pg.keyboard.press
    bar = pg.locator("#stbar")
    count = bar.locator("button:visible").count()
    assert count == bar.get_by_role("button", name=re.compile(r"\S")).count()
    press("Alt+0")
    press("Home")
    found, displaced = [], []
    for i in range(count):
        if i:
            press("ArrowRight")
        button = bar.locator("button:focus")
        assert bar.locator("button:visible").evaluate_all(
            "bs => bs.filter(b => b.tabIndex >= 0).length === 1 && document.activeElement.tabIndex === 0")
        if button.get_attribute("data-cmd-main"):
            continue
        key = button.get_attribute("data-cmd") or button.get_attribute("data-cmd-car")
        if button.get_attribute("aria-haspopup") != "menu":
            found.append(key)
            continue
        opener = button.element_handle()
        press("Enter")
        menu = pg.locator("#stmenu")
        rows = menu.locator('[role^="menuitem"]:visible')
        ids = rows.evaluate_all("bs => bs.map(b => b.dataset.cmd)")
        assert ids and rows.evaluate_all("bs => bs.every(b => b.tabIndex < 0)")
        assert menu.locator("button:focus").count() == 1
        assert sum(menu.get_by_role(role, name=re.compile(r"\S")).count()
                   for role in ("menuitem", "menuitemradio")) == len(ids)
        found.extend(ids)
        if key in ("chemistry", "more"):
            displaced.extend(ids)
        press("Escape")
        assert opener.evaluate("b => document.activeElement === b")
    expected = ["file", "libraries", "addloss", "ptable", "search"]      # Libraries opens its window (libs and lists are tabs of it)
    if loaded:
        expected.extend(("hdr", "lst"))
    assert sorted(found) == sorted(expected), found
    assert sorted(pg.evaluate("BARRA.notInBar().map(c => c.id)")) == sorted(displaced)
    press("End")
    press("Enter")
    pg.wait_for_selector("#pal-in:focus")
    names = pg.evaluate("ids => ids.map(id => BARRA.name(BARRA.byId(id)))", displaced)
    assert sorted(pg.locator("#pal-l .pal-t").all_inner_texts()) == sorted(names)
    press("Escape")
    assert pg.locator("#tb-search:focus").count() == 1
    return displaced


def dispatch(pg):
    pg.evaluate("""() => {
        window.calls = [];
        for (const id of ['mrm', 'ptable']) {
            const c = BARRA.byId(id), run = c.run;
            c.run = (...args) => { calls.push(id); return run(...args); };
        }
    }""")
    press = pg.keyboard.press
    press("Enter")
    pg.wait_for_selector("#pal-in:focus")
    pg.keyboard.type("MRM")
    selected = pg.locator('#pal-l [aria-selected=true]')
    selected.locator(".pal-t").filter(has_text="MRM").wait_for(timeout=15000)
    assert selected.get_attribute("aria-disabled") == "true"
    assert selected.get_attribute("title") == pg.evaluate("BARRA.why(BARRA.byId('mrm'))")
    press("Enter")
    frames(pg)
    assert pg.evaluate("calls") == [] and pg.locator("#pal-in:focus").count()
    press("Control+a")
    pg.keyboard.type("Periodic table")
    selected.locator(".pal-t").filter(has_text="Periodic table").wait_for(timeout=15000)
    press("Enter")
    pg.wait_for_selector("#refdlg[open]")
    frames(pg)
    assert pg.evaluate("calls") == ["ptable"]
    press("Escape")


r = Run(port=19081, wd="/tmp/wd_command_access")
try:
    with sync_playwright() as p:
        pg = r.page(p, touch=True, viewport={"width": 1440, "height": 900})
        inventory(pg)
        routes(pg)
        pg.evaluate("PROGRESSO.begin('Synthetic', 100)")
        try:
            assert pg.evaluate("PROGRESSO.busy()")
            inventory(pg)
            routes(pg)
        finally:
            pg.evaluate("PROGRESSO.end('Synthetic')")
        sample = Path(SH) / "commands-t0.mzML"
        write_full(sample, 0)
        pg.set_input_files("#pick", str(sample))
        pg.click("text=Load data")
        ready(pg)
        # Half the desktop CSS viewport exercises reflow equivalent to 200% zoom.
        sizes = [(1440, 900), (1180, 820), (1024, 768), (820, 1180), (720, 450), (390, 844)]
        for width, height in sizes:
            pg.set_viewport_size({"width": width, "height": height})
            pg.evaluate("BARRA.show('file', {noFocus:true})" if width == 1180 else "BARRA.close(false)")
            if width == 1024:
                pg.evaluate("""() => {
                    document.documentElement.dataset.theme = 'dark';
                    for (const span of document.querySelectorAll('#stbar .tl'))
                        span.textContent += ' with an extended translation';
                }""")
            frames(pg, 4)
            assert pg.evaluate("BARRA.isOpen()") == (width == 1180)
            inventory(pg, loaded=True)
            displaced = routes(pg, loaded=True)
        assert displaced, "Expected phone overflow"
        dispatch(pg)
        pg.locator("#stbar [data-cmd=libraries]").tap()
        pg.wait_for_selector("#libdlg[open]")
        pg.keyboard.press("Escape")
        assert pg.locator("#stbar [data-cmd=libraries]:focus").count()
        assert not [e for e in r.errs if e[0] in ("pageerror", "console.error")], r.errs
finally:
    r.close()
    r.report()
