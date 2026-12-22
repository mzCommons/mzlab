"""Compare report input diagnostics in the shared web module, CLI and MCP.

Supply --flowtab with the wasm-bindgen web output directory and --cli with
the native executable. Only synthetic invalid requests are sent to the tools.
"""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile

from playwright.sync_api import sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab/web"


def cases():
    invalid = dict(schema="flow-report-input/1")
    yield dict(invalid, reports={"unknown": {}}), "unknown", {"report": "unknown"}
    yield dict(invalid, reports={"quality": {"typo": True}}), "setting", {
        "report": "quality", "setting": "typo", "valid": "sources, ions"}
    for key in ("samples", "files"):
        data = dict(invalid, reports={"quality": {}}, attrib={"files": []}, samples={"samples": []})
        data["samples" if key == "samples" else "attrib"][key] = [{"file": "same"}] * 2
        yield data, "duplicateFile", {"file": "same"}


def native(cli, root, data):
    path = root / "request.json"
    path.write_text(data, encoding="utf-8")
    kw = dict(cwd=root, capture_output=True, timeout=60)
    call = subprocess.run([cli, "flow", "report", "--inputs", path.name, "--json"], **kw)
    assert call.returncode == 2, (call.returncode, call.stderr)
    err = json.loads(call.stdout)
    assert err["schema"] == "error/1" and err["code"] == 2 and err["hint"]
    tool = dict(name="flow_report", arguments=dict(args=[path.name], flags=dict(inputs=True)))
    rpc = dict(jsonrpc="2.0", id=1, method="tools/call", params=tool)
    server = subprocess.run([cli, "mcp", "--root", root, "--share", "tables"], check=True,
                            input=(json.dumps(rpc) + "\n").encode(), **kw)
    reply = json.loads(server.stdout)["result"]
    assert reply["isError"] and json.loads(reply["content"][0]["text"]) == err
    return err


def check(page, args, root):
    def serve(route):
        name = route.request.url.rsplit("/", 1)[-1]
        if not name:
            route.fulfill(content_type="text/html", body="<html lang='en'></html>")
        elif name in ("mzlab_feat_wasm.js", "mzlab_feat_wasm_bg.wasm"):
            route.fulfill(path=args.flowtab / name, content_type=(
                "application/wasm" if name.endswith(".wasm") else "text/javascript"))
        else:
            route.abort()

    page.route("http://localhost/**", serve)
    page.goto("http://localhost/")
    for name in ("i18n.js", "lang/en/errors-flow.js"):
        page.add_script_tag(path=WEB / name)
    page.evaluate("""async () => {
      const mod = await import('/mzlab_feat_wasm.js');
      await mod.default();
      const cache = new mod.ReportSession();
      window.diagnostic = text => {
        try { cache.run(new TextEncoder().encode(text)); }
        catch (e) {
          const {error_key, params} = JSON.parse(String(e));
          return {error_key, params, message: I18N.t(error_key, params)};
        }
        throw Error('accepted invalid input');
      };
    }""")
    for req, suffix, params in cases():
        data = json.dumps(req)
        web = page.evaluate("data => diagnostic(data)", data)
        err = native(args.cli.resolve(), root, data)
        assert err["error_key"] == web["error_key"] == "err.flow.report." + suffix, err
        assert err["params"] == web["params"] == params, err
        assert web["message"] in err["message"] and web["message"] != web["error_key"], (web, err)
        print(suffix, "OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, required=True)
    parser.add_argument("--flowtab", type=Path, required=True)
    parser.add_argument("--chromium")
    options = parser.parse_args()
    with tempfile.TemporaryDirectory() as folder, sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=options.chromium)
        check(browser.new_page(), options, Path(folder))
        browser.close()
