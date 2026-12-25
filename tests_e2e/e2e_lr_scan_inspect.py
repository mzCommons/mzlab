"""A low-resolution file opens Scan header and Scan list in the side panel, like a high-resolution one (#4944).
Run from the repo root: python3 tests_e2e/e2e_lr_scan_inspect.py"""
# covers: mzlab/web/barra.js, mzlab/web/banco.js
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

SAMPLE = str(ROOT / "mzlab" / "web" / "esempi" / "FullScan-10min.mzML")
VIEWS = [("desktop-1280", 1280, 800), ("desktop-1440", 1440, 900), ("tablet-land", 1180, 820), ("tablet-port", 820, 1180), ("tablet-fold", 820, 1180)]      # fold: the toolbar has no room for the Scan button
steps = []


def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))


r = Run(port=free_port(), wd="/tmp/wd_lr_scan_inspect")
with sync_playwright() as p:
    for tag, w, h in VIEWS:
        pg = r.page(p, viewport={"width": w, "height": h})
        errs = []
        pg.on("console", lambda m, errs=errs: errs.append(m.text) if m.type == "error" else None)
        pg.set_input_files("#pick", [SAMPLE])
        pg.click("text=Load data")
        ready(pg)
        if tag == "tablet-fold": pg.evaluate("Q('#stbar').style.maxWidth = '200px'; BARRA.fit()"); assert not pg.is_visible("[data-cmd-main=scan]")

        def scan(button, command):
            """The button of the Scan menu, or «More» where the menu folds into it (the fonts of the system decide it on a tablet in portrait)."""
            if pg.is_visible(button): pg.click(button); return button.startswith("[data-cmd-main")
            pg.click("#stbar [data-cmd=more]"); pg.click(f"#stmenu [data-cmd={command}]"); return True

        def header():
            assert pg.evaluate("!BANCO.on()"), "the file must be low resolution"
            scan("[data-cmd-main=scan]", "hdr")
            pg.wait_for_selector("#hrinfo:not([hidden]) table", timeout=30000)
            txt = pg.inner_text("#hrinfo")
            assert "Polarity" in txt and "RT (min)" in txt, txt[:300]

        def lst():
            if not scan("[data-cmd-car=scan]", "lst"): pg.get_by_text('List of the scans', exact=True).first.click()
            pg.wait_for_selector("#hrinfo:not([hidden]) .r, #hrinfo:not([hidden]) tr", timeout=30000)

        def clean():
            assert not errs, errs[:3]
            assert pg.evaluate("document.documentElement.scrollWidth <= innerWidth + 1"), "horizontal overflow"

        step(tag + " header", header)
        step(tag + " list", lst)
        step(tag + " clean", clean)
        pg.close()
for n, s in steps: print(n, s)
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
