# e2e_mzml_array_width: an mzML whose arrays are labelled 32-bit but hold 64-bit values (an old 0.99 draft) opens on the site with a calm notice
# (conv.row.arrayWidth, not a partial read); the same file with consistent labels shows nothing. Synthetic (tools/mzml_msconvert_synthetic.py), no laboratory data.
import base64, re, zlib, os, sys, tempfile, shutil; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
sys.path.insert(0, str(ROOT / "tools"))
import mzml_msconvert_synthetic as gen
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
import numpy as np
D64, L32 = 'accession="MS:1000523" name="64-bit float"', 'accession="MS:1000521" name="32-bit float"'
def draft(t):
    """Every array labelled 32-bit but holding 64-bit values: the whole spectrum disagrees with its labels, as the 0.99 drafts do (one array alone is a damaged file)."""
    def one(m):
        a = m.group(0); b = re.search(r"<binary>([^<]*)</binary>", a)
        if not b: return a
        raw = zlib.decompress(base64.b64decode(b.group(1)))
        v = np.frombuffer(raw, dtype="<f8" if D64 in a else "<f4").astype("<f8")
        enc = base64.b64encode(zlib.compress(v.tobytes(), 1)).decode()
        return a.replace(D64, L32).replace(b.group(1), enc)
    return re.sub(r"<binaryDataArray .*?</binaryDataArray>", one, t, flags=re.S)
def summary(f, port):
    r = Run(port=port, wd=f"/tmp/wd_arraywidth_{port}")
    try:
        with sync_playwright() as p:
            pg = r.page(p); pg.set_input_files("#pick", [f])
            pg.wait_for_function("UPBUSY === 0 && (ST.files.length > 0 || MZLAB_LOADFAIL.size > 0)", timeout=300000)
            assert pg.evaluate("MZLAB_LOADFAIL.size") == 0, pg.evaluate("[...MZLAB_LOADFAIL]")
            open_first(pg); ready(pg, timeout=300000)
            return pg.evaluate("document.querySelector('#flist .cvsum')?.innerText || ''"), pg.evaluate("!!document.querySelector('#flist .cvsum li[data-cvmiss]')")
    finally: r.close()
def run():
    d = tempfile.mkdtemp(prefix="width_")
    try:
        good, bad = os.path.join(d, "good.mzML"), os.path.join(d, "draft.mzML")
        gen.scrivi(good, scans=6, peaks1=8, peaks2=4, variante="senza_wrapper")
        t = open(good, encoding="utf-8").read(); assert D64 in t
        open(bad, "w", encoding="utf-8").write(draft(t))           # label 32, data 64
        def drafted():
            txt, partial = summary(bad, 8861)
            assert "array widths corrected" in txt and not partial, (txt, partial)
        step("a draft whose arrays hold the other width shows the notice and is not a partial read", drafted)
        def consistent():
            txt, partial = summary(good, 8862)
            assert "array widths corrected" not in txt and not partial, (txt, partial)
        step("a file with consistent labels shows nothing", consistent)
    finally: shutil.rmtree(d, ignore_errors=True)
run()
print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
