# e2e_mzml_label: the site opens an mzML whatever encoding its prolog names. A Latin label over ASCII bytes (OpenMS, the first ProteoWizard, ReAdW) was taken
# by neither the module nor the engine. Each file gives the same spectra as its UTF-8 twin. Synthetic (tools/mzml_msconvert_synthetic.py), no laboratory data.
import gzip, os, shutil, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
sys.path.insert(0, str(ROOT / "tools"))
import mzml_msconvert_synthetic as gen
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
D = tempfile.mkdtemp(prefix="label_")
def files():
    base = os.path.join(D, "base.mzML")
    gen.scrivi(base, scans=60, peaks1=400, peaks2=40, variante="senza_wrapper")
    text = open(base, encoding="utf-8").read(); assert text.isascii() and len(text) > 1 << 17 and 'encoding="utf-8"' in text
    told = lambda label: text.replace('encoding="utf-8"', f'encoding="{label}"', 1)
    late = told("ISO-8859-1"); at = late.rindex("</spectrum>")
    late = late[:at] + '<userParam name="note" value="10 \u00b5L"/>' + late[at:]      # a Latin byte after the 64 KB head
    return {"utf8.mzML": text.encode(), "latin.mzML": told("ISO-8859-1").encode(), "cp1252.mzML": told("windows-1252").encode(), "usascii.mzML": told("us-ascii").encode(), "nolabel.mzML": text.replace(' encoding="utf-8"', "", 1).encode(),
            "utf16label.mzML": told("UTF-16").encode(),
            "latinhead.mzML": told("ISO-8859-1").replace("<mzML ", "<!-- \u00b5 --><mzML ", 1).encode("latin-1"), "latinlate.mzML": late.encode("latin-1"),
            "gz.mzML.gz": gzip.compress(told("ISO-8859-1").encode())}
SPECTRUM = "async k => { const s = await (await fetch(`api/scanlist?k=${k}&level=1`)).json(), d = await (await fetch(`api/spectrum?k=${k}&rt0=-1&rt1=1e4&level=1&sid=${s.sid[3]}`)).json(); return JSON.stringify([s.rt, d.mz, d.y]); }"
r = Run(port=free_port(), wd="/tmp/wd_label")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.wait_for_selector("#drop", timeout=60000)
        made = files()
        for n, b in made.items(): open(os.path.join(D, n), "wb").write(b)
        def opened():
            pg.set_input_files("#pick", [os.path.join(D, n) for n in made])
            pg.wait_for_function(f"UPBUSY === 0 && E.files.filter(f => !f._pre && !/#MS2$/.test(f.file)).length === {len(made)}", timeout=90000)
        step("every label opens", opened)
        def same():
            by = pg.evaluate("Object.fromEntries(E.files.filter(f => !/#MS2$/.test(f.file)).map(f => [f.file.split('#')[0], f.k]))"); got = {n: pg.evaluate(SPECTRUM, k) for n, k in by.items()}
            assert len(got) == len(made) and len(set(got.values())) == 1 and len(next(iter(got.values()))) > 1000, {n: (len(v), hash(v), v[:40]) for n, v in got.items()}
        step("each gives the spectra of its UTF-8 twin", same)
finally:
    r.close(); r.report(); shutil.rmtree(D, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
