"""Keyboard return from the sample table to the control that opened it. Synthetic files only."""
# covers: mzlab/web/area-lavoro.js
import sys, os, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import synth

steps = Steps()
r = Run(port=free_port(), wd="/tmp/wd_back_work_focus")
try:
    with sync_playwright() as pw, tempfile.TemporaryDirectory() as folder:
        pg = r.page(pw, viewport={"width": 1440, "height": 900})
        wait_for_js(pg, "window.qqReady === true", 90000)
        pg.set_input_files("#pick", synth.make_series(folder, [0, 5], False, False))
        wait_for_js(pg, "E.files.length === 2 && !UPBUSY && !OPENNOW.busy()", 90000)
        ready(pg)

        def visit(opener, key):
            pg.focus(opener)
            pg.keyboard.press("Enter")
            pg.wait_for_selector("#backwork")
            if key == "Enter":
                pg.focus("#backwork")
            pg.keyboard.press(key)
            pg.wait_for_selector("#backwork", state="hidden")
            frames(pg, 3)
            assert pg.evaluate("s => document.activeElement.matches(s)", opener), pg.evaluate("document.activeElement.tagName + '#' + document.activeElement.id")

        for button in ("#samptab", "#addf"):
            for key in ("Enter", "Escape"):
                steps(f"{button} gets focus back after {key}", lambda: visit(button, key))
finally:
    r.close()
r.report()
for step in steps: print(" ", step)
if any(result != "ok" for _, result in steps): sys.exit(1)
