"""Unregistered view names fall back to Data on navigation, history traversal and reload."""
# covers: mzlab/web/stato.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port, wait_for_js

with sync_playwright() as pw:
    run = Run(port=free_port(), wd="/tmp/wd_hash_view_fallback")
    try:
        page = run.page(pw, flow_hidden=True)
        wait_for_js(page, "window.qqReady === true", 90000)
        base = page.url.split("#")[0]

        def view(name):
            expect(page.locator("#nav button.on")).to_have_attribute("data-v", name)
            expect(page.locator("#v-" + name)).to_be_visible()

        page.goto(base + "#/draw")
        view("draw")
        page.goto(base + "#/constructor")
        view("data")
        page.go_back()
        view("draw")
        page.go_forward()
        view("data")
        page.reload()
        wait_for_js(page, "window.qqReady === true", 90000)
        view("data")
        page.goto(base + "#/toString")
        view("data")
    finally:
        run.close()
