"""An image, `.imzML` with its `.ibd` (invented numbers, written here), opens on the site as one native sample: the two files picked together, in a folder and inside a .zip. One file alone, or the `.ibd` of another image,
is told and opens nothing (imzml-pair.js, shell.js, lettore-esterno.js; docs/agenti/imzml.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/imzml-pair.js, mzlab/web/nativo.js, mzlab/web/lettore-esterno.js, crates/mzlab-lettori/src/open/imzml.rs
import os, shutil, struct, sys, tempfile, zipfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()

cv = lambda acc, name, value="": f'<cvParam cvRef="{acc.split(":")[0]}" accession="{acc}" name="{name}" value="{value}"/>'


def image(folder, name, first):
    """Six pixels of five points, each with its own m/z array (64-bit) and intensities (32-bit); `first` starts the identifier of the pair."""
    folder.mkdir(parents=True, exist_ok=True)
    uid = bytes([first, *range(1, 16)]); ibd = bytearray(uid); spectra = ""
    for k in range(6):
        arrays = ""
        for kind, num, fmt, v in ((cv("MS:1000514", "m/z array"), cv("MS:1000523", "64-bit float"), "<5d", [200 + 10 * k + i for i in range(5)]),
                                  (cv("MS:1000515", "intensity array"), cv("MS:1000521", "32-bit float"), "<5f", [10 * (k + 1) + i for i in range(5)])):
            at, raw = len(ibd), struct.pack(fmt, *v); ibd += raw
            arrays += f'<binaryDataArray encodedLength="0">{kind}{num}{cv("MS:1000576", "no compression")}{cv("IMS:1000101", "external data", "true")}{cv("IMS:1000102", "external offset", at)}{cv("IMS:1000103", "external array length", 5)}{cv("IMS:1000104", "external encoded length", len(raw))}<binary/></binaryDataArray>'
        place = cv("IMS:1000050", "position x", k % 3 + 1) + cv("IMS:1000051", "position y", k // 3 + 1)
        spectra += f'<spectrum id="spectrum={k + 1}" index="{k}" defaultArrayLength="0">{cv("MS:1000511", "ms level", 1)}{cv("MS:1000127", "centroid spectrum")}<scanList count="1"><scan>{place}</scan></scanList><binaryDataArrayList count="2">{arrays}</binaryDataArrayList></spectrum>\n'
    head = cv("IMS:1000080", "universally unique identifier", "{" + uid.hex() + "}") + cv("IMS:1000031", "processed")
    (folder / f"{name}.imzML").write_text(f'<?xml version="1.0" encoding="ISO-8859-1"?>\n<mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1"><fileDescription><fileContent>{head}</fileContent></fileDescription><run id="r"><spectrumList count="6">\n{spectra}</spectrumList></run></mzML>\n')
    (folder / f"{name}.ibd").write_bytes(ibd)
    return [str(folder / f"{name}.imzML"), str(folder / f"{name}.ibd")]


d = Path(tempfile.mkdtemp(prefix="e2e_imzml_"))
slide, other = image(d / "a", "slide", 1), image(d / "b", "other", 2)
image(d / "tissue", "cut", 3); inside = image(d / "c", "zipped", 4)
shutil.copy(other[1], d / "mixed.ibd"); shutil.copy(slide[0], d / "mixed.imzML")
archive = d / "images.zip"
with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
    for f in inside: z.write(f, "run/" + Path(f).name)

r = Run(port=free_port(), wd="/tmp/wd_imzml")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        names = lambda: pg.evaluate("ST.files.map(f => f.name)")
        def scans(name):
            pg.wait_for_function("n => UPBUSY === 0 && ST.files.some(f => f.name === n)", arg=name, timeout=120000)
            return pg.evaluate("n => { const f = ST.files.find(x => x.name === n); return f.n_spectra || f.scans; }", name)
        said = lambda text: pg.wait_for_function("t => UPBUSY === 0 && document.body.innerText.includes(t)", arg=text, timeout=60000)
        def together():
            pg.set_input_files("#pick", slide[::-1])
            assert scans("slide.mzML") == 6 and names() == ["slide.mzML"], names()
            assert pg.evaluate("(async () => (await window.MZLAB_RUST_READY).isNative('slide.mzML'))()")
        step("the two files are one native sample of six spectra", together)
        def points():
            pg.click("#opbtn"); pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
            s = pg.evaluate("(async () => (await (await fetch('api/scan?k=0&sid=2')).json()))()")
            assert s["mz"] == [220, 221, 222, 223, 224] and s["y"] == [30, 31, 32, 33, 34], s
        step("a pixel has the points of the .ibd", points)
        def folder():
            pg.set_input_files("#pickdir", str(d / "tissue")); assert scans("cut.mzML") == 6, names()
        step("a folder with the pair opens", folder)
        def zipped():
            pg.set_input_files("#pick", str(archive)); assert scans("zipped.mzML") == 6, names()
        step("a .zip with the pair opens", zipped)
        def alone():
            had = names()
            for half in other:
                pg.set_input_files("#pick", half); said(Path(half).name)
                assert "open both together" in pg.evaluate("document.body.innerText")
            assert names() == had, names()
        step("one file alone asks for the two and opens nothing", alone)
        def foreign():
            had = names()
            pg.set_input_files("#pick", [str(d / "mixed.imzML"), str(d / "mixed.ibd")]); said("belongs to another image")
            assert names() == had, names()
        step("the .ibd of another image is refused", foreign)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
