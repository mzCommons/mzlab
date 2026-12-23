"""A SCIEX .wiff whose method is damaged says so in the list of the files: the transitions are read, their masses are not known. A wrong length of a name inside the
container changes nothing. Synthetic pair of tools/wiff_riferimento.py. Needs the site and the .wasm: python tools/build_site.py."""
# covers: mzlab/web/lr, mzlab/web/lista-file, crates/mzlab-core/src/wiff/losses, crates/mzlab-core/src/ole
import os, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
from lib import ROOT, Run, wait_for_js

D = Path(tempfile.mkdtemp(prefix="wiffmethod_e2e_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_riferimento.py"), str(D)], check=True, capture_output=True)
wiff, scan = (D / "transizioni.wiff").read_bytes(), (D / "transizioni.wiff.scan").read_bytes()
at = wiff.index("DeviceMethod0\0".encode("utf-16-le"))


def write(name, byte, value):
    b = bytearray(wiff)
    b[at + byte] = value
    (D / f"{name}.wiff").write_bytes(b)
    (D / f"{name}.wiff.scan").write_bytes(scan)
    return [str(D / f"{name}.wiff"), str(D / f"{name}.wiff.scan")]


run = Run()
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
        for name, byte, value, damaged in (("length", 0x40, 3, False), ("letter", 0, ord("E"), True)):
            pg = b.new_context(viewport={"width": 1440, "height": 900}).new_page()
            pg.set_default_timeout(60000)
            errors = []
            pg.on("pageerror", lambda e, to=errors: to.append(str(e)))
            pg.add_init_script("localStorage.setItem('mzlab.tour.lr', JSON.stringify({state: 'skipped'}))")
            pg.goto(f"http://127.0.0.1:{run.port}/")
            wait_for_js(pg, "window.MZLAB_LR !== undefined && !!document.getElementById('pick')?.onchange")
            pg.set_input_files("#pick", write(name, byte, value))
            wait_for_js(pg, "ST.files.length > 0 && ST.files.every(f => f.kind)", timeout=20000)
            wait_for_js(pg, "!!document.querySelector('#flst .fl') && !document.querySelector('#flst .fl.pend')")      # the finished row: the notice comes with it
            file = pg.evaluate("ST.files[0].name")
            seen = pg.evaluate("n => [MZLAB_LR.missing.get(n) || 0, MZLAB_LR.noteKey(n)]", file)
            text = pg.evaluate("document.querySelector('#flst [data-partial]')?.title || ''")
            print("  ", name, seen)
            assert (seen[0] > 0, seen[1]) == ((True, "conv.row.noMasses") if damaged else (False, "")), seen
            assert ("MRM transitions without their masses" in text) == damaged, name
            if len(sys.argv) > 1:
                pg.screenshot(path=f"{sys.argv[1]}/{name}.png")
            assert not errors, errors
        b.close()
    print("OK a damaged method of a .wiff is told in the list, a wrong name length is read around")
finally:
    run.close()
