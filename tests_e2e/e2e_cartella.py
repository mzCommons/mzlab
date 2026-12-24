"""Loading a whole folder (cartella-carica.js) on the start screen, synthetic mzML only (no laboratory data, no Pyodide, dev server):
the «Load a folder» input reads the subfolders too, ignores the unknown files with a summary (N files ignored), tells two equal names apart,
and a dropped folder (simulated entries in the real drop handler) is read recursively as well."""
# covers: mzlab/web/cartella-carica.js, mzlab/web/agilent-d.js
import sys, os, base64, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pathlib import Path
from lib import *
import synth
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
D = Path(tempfile.mkdtemp(prefix="cartella_e2e_")); top = D / "serie"
for rel, seed in (("a.mzML", 1), ("sub/b.mzML", 2), ("sub/deeper/c.mzML", 3), ("altra/a.mzML", 4)):
    (top / rel).parent.mkdir(parents=True, exist_ok=True); synth.write_full(top / rel, 5 * seed, seed=seed)
for rel in ("note.txt", "msconvert.log", "sub/x.log", "sub/figura.pdf", ".nascosto.mzML"): (top / rel).write_text("x")   # .log/.txt are tool by-products: skipped silently
src = (top / "a.mzML").read_bytes()
import re
def names(pg): return pg.evaluate("Array.from(document.querySelectorAll('#flist tr:not(.grp)')).slice(1).map(tr=>tr.querySelector('.ldname').title)")      # the cell shows the name without its extension; its title is the file name
def count(pg): return pg.evaluate("document.querySelectorAll('#flist input[data-k=use]').length")
r = Run(port=8830 + 140, wd="/tmp/wd_cartella")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.wait_for_selector("#cartpick", timeout=60000)
        b = pg.locator("#cartpick"); assert (b.get_attribute("aria-label") or b.inner_text().strip()) and b.get_attribute("title") is None and b.get_attribute("data-i18n-title") is None and not pg.query_selector("#pickdirbtn, #cartcard"), "link with its visible label and no tooltip repeating it, old button and card gone"
        bx = b.bounding_box(); assert bx["width"] >= 24 and bx["height"] >= 24, bx
        def folder():
            pg.set_input_files("#pickdir", str(top))
            pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length>=4", timeout=90000)
            n = sorted(names(pg)); assert n in (["a (altra).mzML", "a.mzML", "b.mzML", "c.mzML"], ["a (serie).mzML", "a.mzML", "b.mzML", "c.mzML"]), n
            t = pg.inner_text("#cartinfo"); assert "serie" in t and "4" in t and "2 files ignored" in t, t
            assert pg.is_visible("#cartinfo") and pg.get_attribute("#cartinfo", "role") == "status"
        step("folder input: subfolders read, 2 unknown files ignored with a summary, .log/.txt by-products not counted", folder)
        def dup():
            n = names(pg); assert len(set(x.lower() for x in n)) == 4, n
            assert sum(1 for x in n if x.startswith("a")) == 2 and any("(" in x for x in n), n
        step("two files named a.mzML in different folders both appear, told apart", dup)
        def again():
            n = names(pg); pg.set_input_files("#pickdir", str(top))
            pg.wait_for_function("document.getElementById('cartinfo').textContent.includes('already loaded')", timeout=60000)
            assert names(pg) == n, names(pg)
        step("the same folder given again adds no row and says the files are loaded", again)
        def same_size():
            # another run with the name and the size of a row (one digit of a value changed near the start) is another file
            i = next(k for k in range(200, len(src)) if src[k:k + 14] == b'defaultArrayLe'); k = src.rindex(b"value=\"", 0, i) + 7
            while not chr(src[k]).isdigit(): k = src.rindex(b"value=\"", 0, k - 7) + 7
            other = src[:k] + (b"1" if src[k:k + 1] != b"1" else b"2") + src[k + 1:]; assert len(other) == len(src) and k < 65536, k
            before = count(pg); f = D / "a.mzML"; f.write_bytes(other); pg.set_input_files("#pick", str(f))
            pg.wait_for_function(f"document.querySelectorAll('#flist input[data-k=use]').length=={before + 1}", timeout=60000)
            assert "a_2.mzML" in names(pg), names(pg)
        step("a different file with the name and the size of a row enters under a free name", same_size)
        def drop():
            before = count(pg)
            b64 = base64.b64encode(src).decode()
            pg.evaluate("""b64 => { const bytes = Uint8Array.from(atob(b64), c => c.charCodeAt(0));
              const file = n => ({ isFile: true, isDirectory: false, name: n, file: ok => ok(new File([bytes], n)) });
              const dir = (n, kids) => ({ isFile: false, isDirectory: true, name: n, createReader() { let i = 0; return { readEntries(ok) { const b = kids.slice(i, i + 1); i += 1; ok(b); } }; } });
              const root = dir('caduta', [file('drop-A.mzML'), file('leggimi.pdf'), file('caduta.log'), dir('dentro', [file('drop-B.mzML')])]);
              const ev = new Event('drop', { bubbles: true, cancelable: true });
              Object.defineProperty(ev, 'dataTransfer', { value: { files: [], items: [{ kind: 'file', getAsFile: () => null, webkitGetAsEntry: () => root }] } });
              document.getElementById('drop').dispatchEvent(ev); }""", b64)
            pg.wait_for_function(f"document.querySelectorAll('#flist input[data-k=use]').length>={before + 2}", timeout=90000)
            n = names(pg); assert "drop-A.mzML" in n and "drop-B.mzML" in n, n
            t = pg.inner_text("#cartinfo"); assert "caduta" in t and "1 file ignored" in t, t
        step("dropped folder: read recursively through the drop handler", drop)
        def empty():
            pg.evaluate("CartCarica.load([new File(['x'],'solo.pdf')],'vuota')"); pg.wait_for_timeout(300)
            t = pg.inner_text("#cartinfo"); assert "vuota" in t and "no compatible file" in t, t
        step("a folder without compatible files says so", empty)
        def empty_d():
            t = pg.inner_text("#cartinfo"); assert ".D" in t and "Agilent" in t, t      # the message lists the Agilent .D folders among the accepted formats
        step("the «no compatible file» message names the Agilent .D folders", empty_d)
        def method_m():
            pg.evaluate("""CartCarica.load([CartCarica.setDir(new File(['x'], 'Acq.RTP.xml'), 'GC/Geosmin and MIB method for scan.m/'),
              CartCarica.setDir(new File(['x'], '7890Method.bin'), 'GC/Geosmin and MIB method for scan.m/'), CartCarica.setDir(new File(['x'], '.DS_Store'), 'GC/Geosmin and MIB method for scan.m/')], 'GC')""")
            pg.wait_for_function("document.getElementById('cartinfo').textContent.includes('recognized')", timeout=30000)
            t = pg.inner_text("#cartinfo"); assert "Geosmin and MIB method for scan.m" in t and "no compatible file" not in t and "ignored" not in t, t
            assert pg.evaluate("AgilentD.held.length") == 1 and pg.evaluate("AgilentD.held[0].files.length") == 2
        step("a .m method folder is recognised: neither «ignored» nor «no compatible file», its files are held", method_m)
        r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
for s in steps: print("  ", s)
r.report()
bad = [s for s in steps if s[1] != "ok"]
sys.exit(1 if bad or any(e for e in r.errs if e[0] in ("pageerror",)) else 0)
