"""High-resolution settings must save the same exponent that passed field validation."""
# covers: mzlab/web/settings.js
from lib import Run, free_port, ready, sync_playwright, wait_for_js
from lib_hr import load, synth

data = synth("settings_exponent")
with sync_playwright() as pw:
    run = Run(port=free_port(), wd="/tmp/wd_settings_exponent")
    try:
        pg = run.page(pw, flow_hidden=True)
        load(pg, [data / "HR_DDA-Exploris-t30.mzML"], 6000, 2)
        ready(pg)
        pg.click("#np-set")
        for selector, key, text, expected in (
            ("#uip-ppm", "hrPpm", "20e−1", 2),
            ("#uip-ppm", "hrPpm", "15,0e-1", 1.5),
            ("#uip-hdec", "hrDec", "30e−1", 3),
        ):
            field = pg.locator(selector)
            field.fill(text)
            field.press("Tab")
            assert field.input_value() == str(expected), (text, field.input_value())
            wait_for_js(pg, f"JSON.parse(localStorage.getItem('mzlab.prefs')).{key} === {expected}", 5000)
    finally:
        run.close()
