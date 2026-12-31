"""Browser tab title in administrator mode: every view (Data, Drawing, Flow) sets its own document.title when the tab is switched, with no reload."""
# covers: mzlab/web/logo-piccone.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

step = steps = Steps()
r = Run(port=8871, wd="/tmp/wd_titolo")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.context.route("http://127.0.0.1:8765/**", lambda rt: rt.fulfill(status=200, content_type="application/json", headers={"access-control-allow-origin": "*"}, body='{"ok": false}'))
        pg.click("button.hq[data-help=header]"); pg.wait_for_selector("#helppop img.logo")
        for _ in range(5): pg.click("#helppop img.logo")
        pg.wait_for_selector("#nav [data-v=flow]", timeout=30000)
        app = pg.evaluate("window.APP_NAME")
        def title(view, name):
            def f():
                pg.click(f"#nav [data-v={view}]")
                wait_for_js(pg, f"document.title === {name!r}".replace("'", '"'), 10000)
            step(f"title of {view}", f)
        for view, name in [("flow", f"Flow · {app}"), ("draw", pg.evaluate("I18N.t('nav.draw')") + f" · {app}"), ("data", None)]:
            if name: title(view, name)
            else:
                def d():
                    pg.click("#nav [data-v=data]"); wait_for_js(pg, 'document.querySelector("#v-data") && !document.querySelector("#v-data").hidden || !document.querySelector("#start").hidden', 10000); assert pg.title() == pg.evaluate("I18N.t('app.title', {app: APP_NAME})") and pg.title().endswith(f" · {app}"), pg.title()
                step("title of data", d)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
