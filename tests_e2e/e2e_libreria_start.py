"""A fresh library worker shares its first engine load, including a failed start."""
# covers: mzlab/web/libreria-worker.js
from playwright.sync_api import sync_playwright
from lib import ROOT

# Hold initialization until a second engine command has entered the worker.
MODULE = """
export function total_cache_budget() { return 1048576; }
export default async function init() {
    postMessage({type:"loading"});
    await new Promise(resolve => addEventListener("message", e => {
        if (e.data.reqId === 3) resolve();
    }));
    if (self.location.search === "?fail") throw Error("synthetic start failure");
}
"""


def serve(route):
    name = route.request.url.split("?")[0].split("/")[-1]
    if not name:
        return route.fulfill(body="<!doctype html>", content_type="text/html")
    if name == "mzlab_lib_wasm.js":
        return route.fulfill(body=MODULE, content_type="text/javascript")
    path = ROOT / "mzlab/web" / name
    return route.fulfill(path=path) if path.is_file() else route.abort()


def check(page, fail):
    page.evaluate("""fail => {
        const worker = new Worker("/libreria-worker.js" + (fail ? "?fail" : ""));
        const engine = reqId => worker.postMessage({cmd:"engine", reqId});
        const config = reqId => worker.postMessage({cmd:"config", reqId, wasm:true});
        window.results = {};
        window.starts = 0;
        worker.onmessage = ({data}) => {
            if (data.type === "loading") {
                if (++window.starts === 1) engine(2);
                config(3);
            } else if ([1, 2, 4].includes(data.reqId)) {
                window.results[data.reqId] = data;
                if (Object.keys(window.results).length === 2) engine(4);
                if (data.reqId === 4) worker.terminate();
            }
        };
        config(0);
        engine(1);
    }""", fail)
    page.wait_for_function("window.results[4]")
    assert page.evaluate("window.starts") == 1
    for result in page.evaluate("Object.values(window.results)"):
        assert result["type"] == "done" and result["wasm"] is (not fail), result
        assert result["error"] == ("synthetic start failure" if fail else ""), result
        assert result["cache_mb"] == (0 if fail else 1), result


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        page = browser.new_page()
        page.context.route("**/*", serve)
        page.goto("https://example.test/")
        for fail in (False, True):
            check(page, fail)
        browser.close()
