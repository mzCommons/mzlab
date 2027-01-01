"""The idle load of the Flow package (tpmine-loader.js) waits while a file is picked or opening, so it does not delay the first chart; the Flow tab loads it at once."""
# covers: mzlab/web/tpmine-loader.js
from lib import Run, frames, free_port, sync_playwright, wait_for_js

# what holds the load from the start of a page: a file "opening", as shell.js counts it, or a file input that keeps changing
HOLD = """{const how=sessionStorage.getItem('hold');
const busy=how==='busy'&&setInterval(()=>{if(typeof UPBUSY!=='undefined'){UPBUSY++;clearInterval(busy)}},5);
if(how==='pick')window.__pick=setInterval(()=>{if(!document.documentElement)return;const i=document.createElement('input');i.type='file';document.documentElement.append(i);i.dispatchEvent(new Event('change',{bubbles:true}));i.remove()},200);
const ric=window.requestIdleCallback;window.requestIdleCallback=(f,o)=>ric.call(window,d=>{f(d);if(o?.timeout===3000)window.__idle=true},o)}"""      # __idle: the idle moment of tpmine-loader.js has come
LOADED = "!!window.QTOOLS?.ctx && QTOOLS.list().length > 0"

with sync_playwright() as pw:
    run = Run(port=free_port(), wd="/tmp/wd_flow_waits")
    try:
        page = run.page(pw, service_workers="block")
        page.add_init_script(HOLD)
        asked = []
        page.on("request", lambda r: asked.append(r.url) if "/mzfinder/indice.json" in r.url else None)
        for how, release in (("busy", "UPBUSY--"), ("pick", "clearInterval(window.__pick)")):
            page.evaluate("how => sessionStorage.setItem('hold', how)", how)
            asked.clear()
            page.reload()
            wait_for_js(page, "!!window.qqReady", 60000)
            wait_for_js(page, "window.__idle", 60000)
            frames(page, 60)
            assert not asked and not page.evaluate("!!QTOOLS.ctx"), (how, asked)
            page.evaluate(release)
            wait_for_js(page, LOADED, 60000)
        page.evaluate("sessionStorage.setItem('hold', 'busy')")
        page.reload()
        wait_for_js(page, "!!window.qqReady", 60000)
        page.click("#flow-start")
        wait_for_js(page, LOADED, 60000)
        assert page.evaluate("UPBUSY") > 0, "the file was still opening"
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
    finally:
        run.close()
print("OK   the Flow package waits for the files that are opening, not when its tab is asked for")
