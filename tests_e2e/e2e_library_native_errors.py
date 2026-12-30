"""Desktop library download failures use the fields in the native command response."""
# covers: mzlab/web/libreria-corpo.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port


pkg = dict(id="sample", name="Sample", version="1", size=1, sha256="a" * 64, spectra=1,
           pieces=[dict(file="sample/001.bin", size=1, sha256="b" * 64)])
catalog = {"format": "libraries/2", "libraries": [pkg], "external": []}
with sync_playwright() as pw:
    run = Run(port=free_port())
    try:
        page = run.page(pw)
        # Native commands return JSON text. A catalogue failure stops the command before any package is tried.
        page.evaluate("""catalog => {
          window.MZLAB_AUTO_CATALOGS = true;
          window.__TAURI__ = {core: {invoke: async (cmd, args) => {
            if (cmd === "lib_catalog") return JSON.stringify({status:"ok", catalog});
            if (cmd === "lib_get_config") return {external:false};
            if (cmd === "lib_auto_plan") return JSON.stringify({ids:[]});
            if (cmd === "lib_install_zip") return JSON.stringify({status:"error", error_key:"lib.dl.err.version", detail:"4>3"});
            if (cmd !== "lib_download") return "{}";
            const {error_key, detail, whole} = window.failure;
            return JSON.stringify(whole ? {status:"error", error_key, detail} :
              {status:"ok", done:[], failed:[{id:args.ids[0], error_key, detail}]});
          }}};
        }""", catalog)
        page.evaluate("LIB.open()")
        status = page.locator("#lib-avail-st")
        for key, detail, whole, message in (
            ("hash", "sample/001.bin", False, "Invalid piece or file (sample/001.bin): try again."),
            ("version", "4>3", False, "The package sample needs a newer version of the program: update mzLab."),
            ("http", "503", True, "The server answered 503."),
            ("http", "too many redirects", True, "The operation failed: too many redirects."),
            ("io", "disk full", False, "Write error in the folder (disk full)."),
        ):
            page.evaluate("failure => { window.failure = failure; }",
                          dict(error_key="lib.dl.err." + key, detail=detail, whole=whole))
            page.locator('#libdlg [data-one="sample"]').click()
            expect(status).to_contain_text(message)
            assert "{" not in status.inner_text()
        page.locator("#lib-zip-go").click()
        expect(page.locator("#lib-zip-st")).to_contain_text("The operation failed: 4>3.")
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
    finally:
        run.close()
print("OK Desktop library download failures")
