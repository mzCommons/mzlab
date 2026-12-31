"""The peak table an integration program left in an ANDI chromatography .cdf is shown in the Method window (method/1.vendor_peaks): a section of its own, only the columns
that hold something, the warnings in sight, keyboard access to the table; a file without it shows nothing new. Invented values."""
# covers: mzlab/web/metodo-picchi.js, mzlab/web/metodo-doc.js
import struct, sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import load

def chrom(path, peaks, short=False):
    """A netCDF-3 ANDI chromatogram: ten points and, with `peaks`, a table of two rows (the second without a name and without an amount); `short` gives the areas a third value."""
    pad = lambda b: b + b"\0" * (-len(b) % 4)
    name = lambda t: struct.pack(">I", len(t)) + pad(t.encode())
    dims = [("point_number", 10), ("peak_number", 2), ("name_length", 8), ("other", 3)]
    vars_ = [("actual_sampling_interval", [], 5, struct.pack(">f", 60.0)), ("ordinate_values", [0], 5, struct.pack(">10f", 1, 1, 9, 1, 1, 1, 7, 1, 1, 1))]
    if peaks:
        vars_ += [("peak_retention_time", [1], 5, struct.pack(">2f", 120, 300)), ("peak_amount", [1], 5, struct.pack(">2f", 0.001, -9999)),
                  ("peak_name", [1, 2], 2, b"alpha".ljust(16, b"\0")), ("peak_area", [3 if short else 1], 5, struct.pack(">3f", 10, 20, 30) if short else struct.pack(">2f", 10, 20))]
    def header(begins):
        h = b"CDF\x01" + struct.pack(">I", 0) + struct.pack(">II", 10, len(dims)) + b"".join(name(d) + struct.pack(">I", n) for d, n in dims)
        h += struct.pack(">II", 12, 1) + name("peak_amount_unit") + struct.pack(">II", 2, 3) + pad(b"ppm")
        h += struct.pack(">II", 11, len(vars_))
        for (v, d, kind, data), at in zip(vars_, begins):
            h += name(v) + struct.pack(">I", len(d)) + b"".join(struct.pack(">I", x) for x in d) + struct.pack(">II", 0, 0) + struct.pack(">III", kind, len(pad(data)), at)
        return h
    at, begins = len(header([0] * len(vars_))), []
    for *_, data in vars_:
        begins.append(at); at += len(pad(data))
    path.write_bytes(header(begins) + b"".join(pad(d) for *_, d in vars_))
    return path

step = steps = Steps()
D = Path("/tmp/wdvendorpeaks-files"); D.mkdir(parents=True, exist_ok=True)
with_t, without, odd = chrom(D / "table.cdf", True), chrom(D / "plain.cdf", False), chrom(D / "odd.cdf", True, short=True)
r = Run(port=8894, wd="/tmp/wdvendorpeaks")
try:
    with sync_playwright() as p:
        def open_method(path):
            global pg
            pg = r.page(p)      # one page per file: the window shows the file under the cursor
            load(pg, [path], 100, 1)
            pg.click("#np-method"); pg.wait_for_selector("#bigbody .msec h4:has-text('Method stored in the file')", timeout=60000)
        def shown():
            open_method(with_t)
            v = pg.evaluate("(() => { const s = document.querySelector('#m-vpeaks'); return { title: s.querySelector('h4').textContent, head: [...s.querySelectorAll('thead th')].map(x => x.textContent), rows: [...s.querySelectorAll('tbody tr')].map(r => [...r.cells].map(c => c.textContent)) } })()")
            assert v["title"] == "Peak table of the file's program", v
            assert v["head"] == ["RT (min)", "Name", "Amount (ppm)", "Area"], v
            assert v["rows"] == [["2.00", "alpha", "0.0010", "10.00"], ["5.00", "", "", "20.00"]], v
        step("its own section, the columns that hold something, a small amount not read as zero", shown)
        def keyboard():
            pg.focus("#m-vpeaks [role=region]")
            assert pg.evaluate("document.activeElement.getAttribute('aria-label')") == "Peak table of the file's program"
            for w, h in ((1280, 800), (1024, 768), (768, 1024)):
                pg.set_viewport_size({"width": w, "height": h})
                assert pg.evaluate("(() => { const d = document.querySelector('#bigbody'); return d.scrollWidth <= d.clientWidth + 1 })()"), (w, "the window scrolls sideways")
                pg.screenshot(path=f"/tmp/wdvendorpeaks-{w}.png")
            pg.set_viewport_size({"width": 1280, "height": 800})
        step("the table takes the keyboard focus and stays inside the window on desktop and tablet", keyboard)
        def warned():
            open_method(odd)
            t = pg.inner_text("#m-vpeaks")
            assert "peak_area" in t and pg.evaluate("document.querySelector('#m-vpeaks [role=note]') !== null"), t
            assert "Area" not in pg.evaluate("[...document.querySelectorAll('#m-vpeaks thead th')].map(x => x.textContent)")
        step("a column the reader could not read is said under the table", warned)
        def absent():
            open_method(without)
            assert pg.evaluate("document.querySelector('#m-vpeaks') === null")
        step("a file without the table shows nothing new", absent)
        def noerr():
            assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
        step("no page error", noerr)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
