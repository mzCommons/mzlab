"""Helpers of the e2e tests that drive a campaign folder through Flow (the «Confidence level» node): open_campaign(pg, folder) opens Flow, adds the node and gives it the folder."""
import json
from pathlib import Path
from lib import wait_for_js

FOLDER_INPUT = ".fl-insp input[type=file][webkitdirectory]"


def open_campaign(pg, folder, timeout=180000):
    """Flow tab -> node «Confidence level» (added once per page) -> the folder; returns when the table has rows."""
    if not pg.locator(FOLDER_INPUT).count():
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=120000); pg.click('#nav button[data-v="flow"]')
        pg.wait_for_selector(".fl-add"); place_step(pg, "annot.level")
        pg.click('.fln:has-text("Confidence level")')
        wait_for_js(pg, "document.querySelector('.fl-insp h3').textContent === 'Confidence level'")
    pg.set_input_files(FOLDER_INPUT, str(folder))
    name = json.dumps(Path(folder).name + " (campaign folder)")
    wait_for_js(pg, f"[...document.querySelectorAll('h3')].some(h => h.textContent.includes({name})) && document.querySelectorAll('.flx-res .tp tbody tr.clk').length > 0", timeout)


def choose_table_during_refresh(pg):
    more(pg, "Start from template")
    # File facets can refresh the plan while a template is being chosen on a canvas with add-ons.
    pg.evaluate("document.querySelector('.flx-list').__flow.refresh(null, true)")
    assert pg.locator('.flx-tpl.show .flx-tc[data-tpl="table"]').is_visible()
    pg.click('.flx-tc[data-tpl="table"]')
    wait_for_js(pg, "document.querySelectorAll('.fln').length === 6")
    assert pg.locator(".flx-tpl").is_hidden()


def more(pg, item):
    """An entry of the menu «More» of the bar: the templates, the list of the steps, the plan as text, the command for the terminal."""
    pg.click("#flx-more"); pg.click(f'.flx-pop [role=menuitem]:has-text("{item}")')


def template(pg, tid):
    """The plan of a template: More -> Start from template -> its card."""
    if not pg.locator(".flx-tpl.show").count(): more(pg, "Start from template")
    card = pg.locator(f'.flx-tc[data-tpl="{tid}"]')
    if not card.is_visible(): pg.click(".flx-more summary")
    card.click()


MSP = {"name": "mine.msp", "mimeType": "text/plain", "buffer": b"NAME: Invented A\nPRECURSORMZ: 250.1000\nNum Peaks: 2\n100.0500 40\n150.0700 100\n\n"}
LISTS = {"name": "mine.mzsus", "mimeType": "application/octet-stream", "buffer": b"MZSU\x01\x00\x00\x00"}


def pick_row(pg, name):
    """The row of an analysis or a step in the open menu «Add step»; «More steps» is opened when the row is in it."""
    row = pg.locator(".flx-pick-row", has=pg.locator(f'.flx-pick-t:text-is("{name}")'))
    if row.count() and not row.is_visible(): pg.click(".flx-pick details:not([open]) > summary")
    return row


def add_step(pg, name, files=None):
    """«Add step» of the column that offers `name`: gives the files the menu asks for (`files`: by what they are for, as {"library": MSP}), ticks the row and adds it."""
    for col in ("find", "align", "identify", "export"):
        pg.click(f'.fl-add[data-add="{col}"]'); row = pick_row(pg, name)
        if row.count():
            for key, f in (files or {}).items(): pg.set_input_files(f'.flx-pick [data-give="{key}"]', files=[f]); pg.wait_for_selector(f'.flx-pick [data-give="{key}"]', state="detached")
            box = row.locator("input[type=checkbox]"); assert box.get_attribute("aria-disabled") is None, row.inner_text()
            if not box.is_checked(): box.check()
            pg.click(".flx-pick-foot button"); pg.wait_for_selector(".flx-pick", state="detached"); return
        pg.keyboard.press("Escape")
    raise AssertionError(f"no column offers {name}")


def place_step(pg, step_id):
    """A step alone, also when something it needs is missing: from «List of steps», then back to the columns."""
    more(pg, "List of steps"); it = f'.fl-it[data-step="{step_id}"]'
    pg.evaluate("s => { document.querySelector(s).closest('details').open = true; }", it); pg.click(it); pg.click("#flx-steps")


def add_library(pg, data, name="lib.msp"):
    """Adds a library file to the Libraries of this browser, as the Libraries window does: Flow lists it and searches it."""
    text = data.decode() if isinstance(data, bytes) else data
    pg.wait_for_function("() => !!window.LIB")
    pg.evaluate("""async ([name, text]) => { await LIB.call("add", { file: new File([text], name) }); }""", [name, text])
