"""The plan compiler of Flow (flowplan-wasm.js) runs after the scripts it writes to, also when these arrive late: no page error, and the compiler is there."""
# covers: flow/js/flow-tool.js
from lib import Run, frames, free_port, sync_playwright, wait_for_js

with sync_playwright() as pw:
    run = Run(port=free_port(), wd="/tmp/wd_flow_load_order")
    try:
        page = run.page(pw, service_workers="block")      # a service worker would answer before the route
        held, errors = [], []
        page.context.route("**/mzfinder/lazy/flow-registry.js*", lambda route: held.append(route))
        page.on("pageerror", lambda error: errors.append(str(error)))
        # the idle step of Flow has run (it asks for the late modules just before the compiler) and the package is in: only the held script is missing
        with page.expect_request("**/mzfinder/lazy/flow-results.js*", timeout=60000):
            page.reload(wait_until="commit")      # the held script can also hold the load event
        page.evaluate("TPLAZY.whenLoaded().then(() => true)")
        frames(page, 60)
        assert held and not page.evaluate("!!window.FLOW"), "flow-registry.js is held back"
        for route in held:
            route.continue_()
        wait_for_js(page, "!!window.FLOW?.planWasm", 60000)
        assert not errors, errors
    finally:
        run.close()
print("OK   the plan compiler waits for the scripts of Flow")
