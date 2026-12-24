"""The drawing of a Flow run that goes on (flow/lazy/flow-button-signals.js), as e2e_flow_button.py checks it."""
import re

from playwright.sync_api import expect


def check_drawing(pg, page):
    """The drawing of the run: the signals of the files already read, with the numbers of the one under the pointer."""
    canvas, words = page.get_by_role("img", name=re.compile("signals in")), page.locator(".flow-signals output")
    expect(canvas).to_have_accessible_name("1,200 signals in 1 of 2 files")
    expect(words).to_be_hidden()
    box = canvas.bounding_box()
    # the last signal is at the right end of the line of its file, the first of two rows
    zoom = box["width"] / canvas.evaluate("c => c.clientWidth")
    end = {"x": box["width"] - 14 * zoom, "y": (box["height"] - 13 * 2.9 * zoom) / 2 - 3 * zoom}
    canvas.hover(position=end)
    expect(words).to_have_text(re.compile(r"222\.2222, 3\.00 min, a\.mzML"))
    pg.mouse.move(0, 0)
    expect(words).to_be_hidden()
    pg.evaluate("window.both = true; window.event({group:'one',passo:'det',stato:'running',parte:2,di:2})")
    expect(canvas).to_have_accessible_name("2,400 signals in 2 of 2 files")
    pg.evaluate("window.both = false")
