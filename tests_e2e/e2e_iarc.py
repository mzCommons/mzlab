"""The archive of an isotope-ratio instrument of Elementar or Isoprime (`.iarc`, invented numbers) opens on the site: the module `aperti` converts it, each sample of the sequence is a sample of the page,
each collector has its trace in nA, a cut copy keeps what it has, and another file with the same extension is refused (lettori-famiglie.js; docs/agenti/iarc.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/lettori-famiglie.js, mzlab/web/lettori-modulo.js, mzlab/web/cartella-carica.js, crates/mzlab-lettori/src/iarc, crates/mzlab-lettori/src/tracerun.rs
import os, shutil, sys, tempfile, zipfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()

POINTS = Path(__file__).resolve().parents[1] / "crates/mzlab-lettori/tests/data/hdf5"
document = lambda t: ('\ufeff<?xml version="1.0" encoding="utf-16"?>\n' + t).encode()


def bag(values, inside=""):
    v = "".join(f"<PersistedPropertyBagProperty><Value>{b}</Value><Identifier>{a}</Identifier></PersistedPropertyBagProperty>" for a, b in values.items())
    return f"<SerialisablePropertyBag><SerialisedChildPropertyBags>{inside}</SerialisedChildPropertyBags><SerialisedPropertyBagProperties>{v}</SerialisedPropertyBagProperties></SerialisablePropertyBag>"


def task(name, minute, sets):
    s = "".join(f"<SerialisableDataSet><Id>{i}</Id><AcquireStartDate>2024-03-01T10:{minute}:{a:02}</AcquireStartDate><AcquireEndDate>2024-03-01T10:{minute}:{b:02}</AcquireEndDate>"
                f"<TypeIdentifier>Acquire</TypeIdentifier></SerialisableDataSet>" for i, a, b in sets)
    return document(f"<SerialisedTask><Name>{name}</Name><ProcessingListTypeIdentifier>L</ProcessingListTypeIdentifier><DataSets>{s}</DataSets></SerialisedTask>")


def archive(path, first="leaf"):
    """Two samples, packed as the program packs them: N2 and then CO2, and CO2 alone."""
    gases = ""
    for gas, ratios in (("N2", ("29/28", "30/28")), ("CO2", ("45/44", "46/44"))):
        inside = "".join(bag({"NumeratorBeamChannel": f"Beam{k + 2}", "DenominatorBeamChannel": "Beam1", "Label": r}) for k, r in enumerate(ratios))
        gases += bag({"Species": gas, "DetectionBeamChannel": "Beam1"}, inside)
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for name, file in (("1.hdf5", "iarc_n2.h5"), ("2.hdf5", "iarc_co2.h5"), ("3.hdf5", "iarc_co2.h5")):
            z.writestr(name, (POINTS / file).read_bytes())
        z.writestr("ProcessingList_1", document(f"<SerialisedProcessingList><DefinitionUniqueIdentifier>L</DefinitionUniqueIdentifier><PropertyBag><SerialisedChildPropertyBags>{gases}</SerialisedChildPropertyBags></PropertyBag></SerialisedProcessingList>"))
        z.writestr("Task_a", task(first, 10, [("1", 0, 24), ("2", 30, 50)]))
        z.writestr("Task_b", task("standard", 20, [("3", 0, 20)]))


d = Path(tempfile.mkdtemp(prefix="e2e_iarc_"))
archive(d / "run.iarc")
archive(d / "cut.iarc", "root")
whole = (d / "cut.iarc").read_bytes()
(d / "cut.iarc").write_bytes(whole[:whole.index(b"Task_b") - 30]); (d / "other.iarc").write_bytes(b"another program\n" * 40)

r = Run(port=free_port(), wd="/tmp/wd_iarc")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []
        pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori/" in q.url else None)
        def drop():
            pg.set_input_files("#pick", str(d / "run.iarc"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 2", timeout=120000)
            f = pg.evaluate("ST.files.map(f => f.name).sort()"); print("   ", f)
            assert any("leaf" in n for n in f) and any("standard" in n for n in f), f
        step("the two samples of the sequence are two samples of the page", drop)
        def opens():
            pg.click("#opbtn"); pg.wait_for_selector(".pnl.mrm canvas", timeout=120000)
            pg.wait_for_function("E.files.length >= 2 && E.pending.length === 0", timeout=120000)
            got = pg.evaluate("E.files.map(f => f.chromatograms).sort()"); assert got == [4, 8], got
        step("each collector of each gas is a trace", opens)
        def unit():
            got = pg.evaluate("""async () => {
                E.browse = false; E.files.forEach(f => { f.vis = true; });
                const p = E.panels.find(q => q.type === 'mrm' && q.tab === E.tab);
                p.tr = ''; p.mode = 'ovl'; await draw(p);
                return {n: p._a.sr.length, head: plotSheets(p)[0].head.filter(h => h.startsWith('Intensity'))};
            }""")
            assert got["n"] == 12 and all(h.startswith("Intensity (nA)") for h in got["head"]), got
        step("the traces are in nA", unit)
        def cut():
            pg.set_input_files("#pick", str(d / "cut.iarc"))
            # the sample whose document is gone keeps its points
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 4", timeout=60000)
        step("a cut copy opens with what is before the cut", cut)
        def other():
            pg.set_input_files("#pick", str(d / "other.iarc"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('other.iarc')", timeout=60000)
            assert pg.evaluate("ST.files.length") == 4
        step("another file with the same extension is refused", other)
        def module():
            fams = {u.split("wasm-lettori/")[1].split("/")[0].split(".")[0] for u in asked}
            fams.discard("manifest"); assert fams == {"aperti"}, fams
        step("only the module aperti was downloaded", module)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
