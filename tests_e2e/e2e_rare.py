"""The files of rare instruments (invented numbers) open on the site through the module `misc` alone: a gas analysis, an image of a cytometer, a SHRIMP run in an `.xml`, an Advion `.datx`, a TRIFT `.raw`; a cut file and an `.xml` of another program
are told (lettori-famiglie.js; docs/agenti/rare.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/lettori-famiglie.js, mzlab/web/lettori-modulo.js, mzlab/web/lettore-esterno.js, mzlab/web/nativo.js, mzlab/web/shell.js, mzlab/web/upload-helpers.js, mzlab/web/cartella-carica.js, mzlab/web/formati-noti.js, crates/mzlab-lettori/src/rare
import os, shutil, struct, sys, tempfile, zipfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()

d = Path(tempfile.mkdtemp(prefix="e2e_rare_"))
# a Quadstar run: two cycles of three masses, one point each
at = 0xc8 + 9; first = at + 137; cycle = 6 + 6 + 3 * 4
sac = bytearray(first)
sac[6:14] = bytes([4, 22, 5, 4, 3, 2, 1, 120]); struct.pack_into("<IHI", sac, 0x64, 2, 1, cycle)
struct.pack_into("<BII", sac, 0xc8, 0x11, at, first + 6); struct.pack_into("<fHB", sac, at + 122, 27.0, 3, 1)
for seconds, y in ((0, (1, 8, 2)), (30, (2, 6, 1))): sac += struct.pack("<IHIh3f", seconds, 0, 0, 3, *y)
(d / "gas.sac").write_bytes(sac); (d / "cut.sac").write_bytes(sac[:first - 90])
# a slide with two pixels of one channel
mcd = bytes(16) + struct.pack("<8f", 0, 0, 0, 5, 1, 0, 1, 7)
chan = "".join(f"<AcquisitionChannel><ChannelName>{c}</ChannelName><OrderNumber>{n}</OrderNumber><AcquisitionID>1</AcquisitionID><ChannelLabel>{c}</ChannelLabel></AcquisitionChannel>" for n, c in enumerate(("X", "Y", "Z", "Ir(191)")))
text = f"<MCDSchema><Acquisition><ID>1</ID><Description>R1</Description><AblationFrequency>200</AblationFrequency><DataStartOffset>16</DataStartOffset><DataEndOffset>48</DataEndOffset><ValueBytes>4</ValueBytes></Acquisition>{chan}</MCDSchema>"
(d / "slide.mcd").write_bytes(mcd + text.encode("utf-16-le"))
par = lambda n, v: f'<par name="{n}" value="{v}"/>'
one = lambda t, y: f'<measurement>{par("time_stamp_sec", t)}<data name="a">{y}</data><data name="SBM">500</data></measurement>'
(d / "spot.xml").write_text(f'<?xml version="1.0"?><prawn_file><run>{par("title", "A-1")}{par("scans", 2)}<run_table><entry>{par("label", "204Pb")}{par("amu", 203.97)}</entry></run_table><set><scan number="1">{one(1.5, "1,2")}</scan><scan number="2">{one(31.5, "4,4")}</scan></set></run></prawn_file>')
(d / "other.xml").write_text("<?xml version='1.0'?><settings/>")
# a TRIFT run: two passes in one block, sqrt(m/z) = microseconds; the names of a Thermo file
head = "SOFH\r\nFileType: RDSSM\r\nMass/Time: 1.0\r\nMassOffset: 0.0\r\nSpecBinSize: 0.5\r\nSecIonPolarity: +\r\nRawFileFormatVersion: 3.0\r\nHeaderSize: 512\r\nEOFH\r\n"
ions = [(1 << 31 | 2000000, 5), (1 << 31 | 2000000, 6), (1 << 31, 1 << 30), (1 << 31 | 3000000, 5)]
block = lambda kind, ms, v: struct.pack("<HI6xI", kind, ms, 8 * len(v)) + b"".join(struct.pack("<2I", *i) for i in v)
(d / "surface.RAW").write_bytes(head.encode().ljust(512) + block(1, 900, ions) + block(0, 1000, []))

# a run of the ICP-MS ChemStation with its tuning: twelve sweeps over two masses (m/z in twentieths, seconds, counts), then the table of their places
ore = d / "ore.D"; ore.mkdir(); (ore / "ACQINFO.ICP").write_bytes(b"\x01\x32\x00\x00\x15ICP-MS Tune Step Info" + bytes(900))
row = lambda t, a, b: struct.pack("<HdHHHHHf", 28, t, 17, 1, 0, 2, 1120, a) + struct.pack("<Hff", 4160, 0.1, b) + struct.pack("<Hff", 1120, 0.1, a) + bytes([5, 0, 4, 0, 0, 0]) + struct.pack("<f", a + b)
rows = [row(k * 0.5, 100 + k, 7) for k in range(12)]; begin = 0x2f2 + 2 * 24
icp = bytearray(begin); icp[:21] = b"\x01\x32\x00\x00\x10ICP-MS DATA 3201"
icp += b"".join(rows); table = len(icp); struct.pack_into("<II", icp, 0x104, table // 2 + 1, begin // 2 + 1); struct.pack_into("<I", icp, 0x116, 12)
for k, r in enumerate(rows): icp += struct.pack("<Idff", (begin + k * len(r)) // 2 + 1, k * 0.5, 0.2, 0)
(ore / "DATA01.ICP").write_bytes(icp); (d / "book.imexp").write_bytes(b"\x07" * 4096)

# a run of an Advion expression CMS: two scans of four points, a number for each point
rows = "".join(f"<scan><time>{t}</time><index>{at}</index><size>16</size><tic>{y}</tic></scan>" for t, at, y in ((0.5, 0, 9), (1.5, 16, 7)))
with zipfile.ZipFile(d / "flow.datx", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("flow/flow.scans", f"<scans><dataType>continuum</dataType><samplesPerScan>4</samplesPerScan><storeAsFloat>false</storeAsFloat>{rows}</scans>")
    z.writestr("flow/flow.masses", struct.pack("<4f", 100, 100.5, 101, 101.5)); z.writestr("flow/flow.spectra", struct.pack("<8I", 0, 6, 3, 0, 0, 5, 2, 0))

# a line of a Nu Instruments image, with the raw samples beside it
nu = d / "img" / "00001"; nu.mkdir(parents=True)
(nu / "run.info").write_text('{"SampleName":"x","MassCalCoefficients":[0.5,0.001],"SegmentInfo":[{"AcquisitionPeriodNs":30000.0,"AcquisitionCount":9999,"AcquisitionTriggerDelayNs":4100.0}]}')
(nu / "integrated.index").write_text('[{"FileNum":1,"FirstAcqNum":100}]'); (nu / "1.raw").write_bytes(b"samples")
(nu / "1.integ").write_bytes(b"".join(struct.pack("<4I2f5x2f5x", 1, 1, 100 * k, 2, 200, 5 * k, 600, 9) for k in (1, 2)))

r = Run(port=free_port(), wd="/tmp/wd_rare")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []; pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori" in q.url and q.url.endswith(".wasm") else None)
        def drop():
            pg.set_input_files("#pick", [str(d / n) for n in ("gas.sac", "slide.mcd", "spot.xml", "flow.datx")])
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 4", timeout=120000)
            f = pg.evaluate("ST.files.map(f => f.n_spectra || f.scans || 0).sort()"); assert f == [0, 2, 2, 2], f
            assert asked and all("/misc/" in u or "/misc." in u for u in asked), asked
        step("a gas analysis, a slide, a SHRIMP run and an Advion run are four samples", drop)
        def opens():
            pg.click("#opbtn"); pg.wait_for_function("E.files.length >= 2 && E.pending.length === 0", timeout=120000)
            def scan(name):
                k = pg.evaluate("n => E.files.findIndex(f => f.file.startsWith(n))", name); assert k >= 0, name
                s = pg.evaluate("(async k => (await (await fetch('api/scan?k=' + k + '&sid=0')).json()))", k)
                return [y for y in s.get("py", s.get("y", [])) if y]
            assert scan("gas") == [1, 8, 2], scan("gas")
        step("their spectra are read", opens)   # the slide, of another resolution, is set aside until one asks for it
        def folder():
            pg.set_input_files("#pickdir", str(d / "img"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 5", timeout=120000)
            f = pg.evaluate("ST.files.filter(f => f.name === '00001.mzML').map(f => f.n_spectra || f.scans)"); assert f == [2], f
        step("the folder of an ICP-TOF line is a sample", folder)
        def icpms():
            pg.set_input_files("#pickdir", str(ore))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 5", timeout=120000)
            assert pg.evaluate("ST.files.some(f => f.name === 'ore.mzML')")
            pg.set_input_files("#pick", str(d / "book.imexp"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('export the LabBook as CSV')", timeout=60000)
        step("the .D of an ICP-MS ChemStation is a sample, a LabBook of Qtegra is told to be encrypted", icpms)
        def surface():
            pg.set_input_files("#pick", str(d / "surface.RAW"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 6", timeout=120000)
            f = pg.evaluate("ST.files.filter(f => f.name === 'surface.mzML').map(f => f.n_spectra || f.scans)"); assert f == [2], f
            assert all("/misc/" in u or "/misc." in u for u in asked), asked
        step("a .raw of a TRIFT is told from a Thermo .raw by its first bytes", surface)
        def told():
            pg.set_input_files("#pick", str(d / "cut.sac"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('cut.sac')", timeout=60000)
            pg.set_input_files("#pick", str(d / "other.xml"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('other.xml')", timeout=60000)
            assert pg.evaluate("ST.files.length") == 5
        step("a cut file and an .xml of another program are told by name", told)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
