"""Reference for the parity test of the Rust `.wiff` / `.wiff.scan` reader (crates/mzlab-core/tests/wiff_parity.rs).

    python3 tools/wiff_riferimento.py OUT

Writes into OUT/ synthetic pairs in the layout of the 3200 QTRAP files (`one.wiff` + `.wiff.scan`: one sample with two experiments, a full scan and a
product-ion scan, with a method; `two.wiff` + `.wiff.scan`: a scan sample and an MRM sample without method; `lonely.wiff`: no `.scan`; `gaps.wiff`: sample 2 in the table with no Idx stream (an injection that acquired nothing); `serie.wiff`: 80 profile scans with a chromatographic peak; `prodotto.wiff`: two samples of product-ion scans: one precursor 305.0, and two (229.1, 305.0), no reference entry), built with
tools/cfb_write.py, and OUT/riferimento.json: what the reader must give (spectra with m/z = start + bin * step, intensity = count * scale; MRM
chromatograms), computed here from the inputs with an encoder of the nibble stream that shares no code with the reader. No laboratory data is used.
The variants of the readers module (feature `estesi`): `variante.wiff` (Log model QTRAP 5500; survey scan V1, enhanced product ion V3, precursor-ion scan V1, neutral-loss scan V1,
under "variante" in the JSON) and the files the module refuses (under "rifiuti": name -> the cause as the tests spell it: `periods=N`, `scan type code C (experiment E)` for `err.file.wiffPeriods` / `wiffScanType`, else the `detail` of `err.file.wiff`): two periods, a TOF scan type, a TOF block, a block version 4.
`dadmetodo.wiff`: a 3200 QTRAP variant (version-1 blocks) with an optical detector and an LC method (under "dadmetodo"); `dispositivi.wiff`: the same with device traces (tools/wiff_dispositivi.py).
"""
import json
import math
import random
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cfb_write  # noqa: E402
import wiff_dispersione  # noqa: E402
import wiff_dispositivi  # noqa: E402

MARKER = b"\xfe\xff\xff\xff\x02\x00\x00\x00"
HEAD = [100.02, 300.0, 0.06, 16666.667, 250.02, 400.0, 0.06, 50000.0]  # start1 end1 step scale1 start2 end2 step2 scale2


def encode(points) -> bytes:
    """Nibble stream: 1..7 a point; 0 + long a point; 8 + long a skip; 9..15 a short skip. A long is one byte, or 0 and a u32, on a byte boundary."""
    nibs = []

    def long(v):
        if len(nibs) % 2:
            nibs.append(0)
        raw = bytes([v]) if 1 <= v <= 255 else b"\0" + struct.pack("<I", v)
        for b in raw:
            nibs.extend((b >> 4, b & 15))

    pos = 0
    for b, c in points:
        gap = b - pos
        if 0 < gap <= 7:
            nibs.append(8 + gap)
        elif gap > 7:
            nibs.append(8)
            long(gap)
        if 1 <= c <= 7:
            nibs.append(c)
        else:
            nibs.append(0)
            long(c)
        pos = b + 1
    if len(nibs) % 2:
        nibs.append(0)
    return bytes(nibs[i] << 4 | nibs[i + 1] for i in range(0, len(nibs), 2))


RANGES = {1: [HEAD[:4]], 2: [HEAD[:4], HEAD[4:]], 3: [HEAD[:4], HEAD[4:], [320.02, 500.0, 0.06, 100000.0]],
          4: [HEAD[:4], HEAD[4:], [320.02, 500.0, 0.06, 100000.0], [450.02, 800.0, 0.06, 150000.0]]}  # 4: a version no real file verified (one more range)  # the ranges of the block versions (the 3200 writes 2)


def scan_block(points, version=2) -> bytes:
    data = encode(points)
    block = MARKER[:4] + struct.pack("<I", version) + b"".join(struct.pack("<4d", *r) for r in RANGES.get(version, RANGES[2])) + struct.pack("<I", len(points)) + data
    return block if points else block + bytes(4)


def expected_scan(points, version=2):
    rs = RANGES[version]
    mz = [rs[0][0] + b * rs[0][2] for b, _ in points]
    return mz, [c * ([rs[0][3]] + [r[3] for r in rs[1:] if m > r[0]])[-1] for (_, c), m in zip(points, mz)]


def idx_row(offset, size, time_ms, tic, n) -> bytes:
    return struct.pack("<IId", offset, size, time_ms) + b"\x01\x00" + struct.pack("<dd", tic, float(n)) + bytes(20)


def header(code, precursor, polarity=None) -> bytes:
    d = bytearray(180)
    if polarity is not None:
        d[86:90] = struct.pack("<I", polarity)  # 0 positive, 1 negative
    d[42:50] = struct.pack("<d", precursor)
    d[122:126] = struct.pack("<I", code)
    return bytes(d)


def mass_range(*ces) -> bytes:
    """A `MassRangeEx` stream of a scan experiment: each collision energy as the UTF-16 tag `CE` (length 4) and a float32."""
    return bytes(8) + b"".join(b"\x04\x00C\x00E\x00" + struct.pack("<f", ce) + bytes(4) for ce in ces)


def ion_spray(volts) -> bytes:
    return bytes(24) + "IS".encode("utf-16le") + struct.pack("<ff", volts, volts) + bytes(4)


class Writer:
    def __init__(self, joined=False):
        self.joined = joined  # as in a real file: a section follows the last block of the one before with nothing between. False: 20 empty bytes before each section (the pinned pairs)
        self.scan, self.streams, self.table, self.expect = bytearray(), {}, [], {}

    def sample(self, n, blocks, method=None, log=None, dad=None, data_name=None):
        """blocks: [("scan", points, time_ms, tic[, version]) | ("mrm", values, time_ms, tic)] in file order; `log`: the model of the Log; `dad`: (times in min, first nm, step nm, rows of absorbance in mAU) for the optical detector; a method path that starts with `Period` is taken whole."""
        self.scan += bytes(0 if self.joined and self.scan else 20)
        start = len(self.scan)
        self.scan += bytes(24)
        idx, off = bytearray(32), 0
        for kind, content, t, tic, *ver in blocks:
            block = scan_block(content, *ver) if kind == "scan" else struct.pack(f"<{len(content)}f", *content)
            idx += idx_row(off, len(block), t, tic, len(content) if kind == "scan" else 0)
            self.scan += block
            off += len(block)
        self.table.append((n, start))
        self.streams[f"SampleSubtree/Sample{n}/Idx"] = bytes(idx)
        if data_name is not None:
            enc = data_name.encode("utf-16le")
            self.streams[f"SampleSubtree/Sample{n}/SampleDABE/DATA"] = struct.pack("<H", len(enc)) + enc
        for path, data in (method or {}).items():
            self.streams[f"MethodSubtree/Method{n}/DeviceMethod0/{path if path.startswith('Period') else 'Period0/' + path}"] = data
        if dad:
            ts, wl0, step, rows = dad
            nch = len(rows[0]); h = bytearray(86)
            struct.pack_into("<IIf", h, 34, len(ts), nch, ts[-1]); struct.pack_into("<fff", h, 50, wl0, wl0 + (nch - 1) * step, step)
            idx = bytearray(32)
            for t, r in zip(ts, rows): idx += struct.pack("<ff", t, sum(r))
            base = f"SampleSubtree/Sample{n}/Devices/Device_0/DAD/"
            self.streams[base + "DADSampleHeader"] = bytes(h); self.streams[base + "DADIdx"] = bytes(idx)
            self.streams[base + "DADRealTimeData"] = bytes(32) + b"".join(struct.pack(f"<{nch}f", *r) for r in rows)
        if log:
            self.streams[f"SampleSubtree/Sample{n}/Log"] = b"\0\0" + f"Mass Spectrometer: Config Table, Component ID: {log}, Version: 1".encode("utf-16le") + b"\0\0"

    def unindexed(self, n, blocks, cut=0):
        """A section the `.wiff` index does not list (a copy made while Analyst was acquiring): the section marker with sample number `n`, then the MRM blocks (lists of values)
        with no table row and no Idx stream; `cut` bytes of a last block are missing (the copy ended inside it)."""
        self.scan += b"\x11\x11\x11\x11\x82\x05\x00\x00" + struct.pack("<I", n) + bytes(12)
        for v in blocks:
            self.scan += struct.pack(f"<{len(v)}f", *v)
        if cut:
            del self.scan[-cut:]

    def save(self, out: Path, name: str):
        t = bytearray(32)
        for n, base in self.table:
            t += struct.pack("<II", n, base) + bytes(8)
        self.streams["SampleSubtree/SampleIdxTable"] = bytes(t)
        cfb_write.write(self.streams, out / f"{name}.wiff")
        (out / f"{name}.wiff.scan").write_bytes(bytes(self.scan))


FULL = [(41, 1), (50, 200), (300, 341), (301, 70000), (1500, 20000000), (3000, 2), (9000, 5000000000 % (1 << 32))]
PRODUCT = [(10, 3), (20, 123), (21, 124), (22, 255), (23, 256), (2000, 65535), (2001, 65536), (2002, (1 << 24) - 1), (2010, 7), (2018, 5)]
LATE = [(1000, 0xFFFFFF), (1400, 0xFFFF)]
MRM = [[1.5, 20000.25, 0.0], [3.0, 4.5e6, 12.0], [0.0, 0.0, 0.0], [7.25, 1.0, 99999.0]]


def spectrum(id_, level, prec, t_ms, pts, version=2, term=None):
    mz, it = expected_scan(pts, version)
    return {"id": id_, "level": level, "precursor": prec, "rt": t_ms / 60000.0, "mz": mz, "intensity": it, "term": term}


def main():
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    method = {
        "Experiment0/ExperimentHeader": header(15, 30.0),
        "Experiment1/ExperimentHeader": header(11, 123.4),
        "Experiment0/IonSourceParamsTable/Parameter0/ParameterData": ion_spray(5500.0),
    }
    w = Writer()
    w.sample(1, [("scan", FULL, 1180.0, 1.5e6), ("scan", [], 1630.0, 0.0), ("scan", LATE, 2500.0, 3.0), ("scan", PRODUCT, 3000.0, 4.5e3)], method)
    one = {"1": {"polarity": 1, "spectra": [spectrum("sample=1 period=1 cycle=1 experiment=1", 1, None, 1180.0, FULL),
                                             spectrum("sample=1 period=1 cycle=2 experiment=1", 1, None, 2500.0, LATE),
                                             spectrum("sample=1 period=1 cycle=2 experiment=2", 2, 123.4, 3000.0, PRODUCT)],
                  # one TIC and one BPC for the sample, a point for every index row of both experiments, a zero for the empty scan (as msconvert writes them)
                  "chromatograms": [{"id": "TIC", "time": [1180.0 / 60000.0, 1630.0 / 60000.0, 2500.0 / 60000.0, 3000.0 / 60000.0], "intensity": [1.5e6, 0.0, 3.0, 4.5e3]},
                                    {"id": "BPC", "time": [1180.0 / 60000.0, 1630.0 / 60000.0, 2500.0 / 60000.0, 3000.0 / 60000.0],
                                     "intensity": [max(expected_scan(FULL)[1]), 0.0, max(expected_scan(LATE)[1]), max(expected_scan(PRODUCT)[1])]}]}}
    w.save(out, "one")
    w = Writer()
    w.sample(1, [("scan", FULL, 600.0, 1.0)])
    times = [500.0, 1000.0, 1500.0, 2100.5]
    w.sample(2, [("mrm", v, t, sum(v)) for v, t in zip(MRM, times)])
    two = {"1": {"polarity": 0, "spectra": [spectrum("sample=1 period=1 cycle=1 experiment=1", 1, None, 600.0, FULL)], "chromatograms": []},
           "2": {"polarity": 0, "spectra": [], "chromatograms": [{"id": "TIC", "time": [t / 60000.0 for t in times], "intensity": [sum(v) for v in MRM]}]
                 + [{"id": f"SRM SIC sample=2 period=1 experiment=1 transition={j}", "time": [t / 60000.0 for t in times], "intensity": [v[j] for v in MRM]} for j in range(3)]}}
    w.save(out, "two")
    w = Writer()
    w.sample(1, [("scan", FULL, 600.0, 1.0)], data_name="Sample_A")
    w.sample(2, [("scan", FULL, 600.0, 1.0)], data_name="  Sample_B  ")
    w.sample(3, [("scan", FULL, 600.0, 1.0)], data_name="")
    w.sample(4, [("scan", FULL, 600.0, 1.0)])
    w.sample(5, [("scan", FULL, 600.0, 1.0)], data_name="Sample_A")
    w.save(out, "nomi")
    w = Writer()  # an injection that acquired nothing: sample 2 is in the sample table with no Idx stream
    w.sample(1, [("scan", FULL, 600.0, 1.0)])
    w.sample(2, [])
    w.sample(3, [("scan", FULL, 600.0, 1.0)])
    del w.streams["SampleSubtree/Sample2/Idx"]
    w.save(out, "gaps")
    cfb_write.write({"SampleSubtree/Sample1/Idx": bytes(32)}, out / "lonely.wiff")
    w, series = Writer(), []
    for k in range(80):  # a peak at m/z ~229.1 (9 bins wide) eluting at 4 min, on sparse noise: enough points per scan for the profile step
        height = round(60000 * math.exp(-((k - 40) / 8.0) ** 2))
        pts = [(2151 + j, 5 + round(height * math.exp(-(j / 2.5) ** 2))) for j in range(-4, 5)] + [(100 + 37 * j + k % 5, 3 + j % 4) for j in range(40)]
        pts.sort()
        series.append(("scan", pts, 6000.0 * k, float(sum(c for _, c in pts))))
    w.sample(1, series, {"Experiment0/ExperimentHeader": header(15, 30.0), "Experiment0/IonSourceParamsTable/Parameter0/ParameterData": ion_spray(5500.0)})
    w.save(out, "serie")
    big = {"1": {"polarity": 1, "spectra": [spectrum(f"sample=1 period=1 cycle={k + 1} experiment=1", 1, None, 6000.0 * k, series[k][1]) for k in range(80)],
                  "chromatograms": [{"id": "TIC", "time": [6000.0 * k / 60000.0 for k in range(80)], "intensity": [series[k][3] for k in range(80)]},
                                    {"id": "BPC", "time": [6000.0 * k / 60000.0 for k in range(80)], "intensity": [max(expected_scan(series[k][1])[1]) for k in range(80)]}]}}
    w = Writer()  # product-ion scans: sample 1 one precursor (305.0); sample 2 two (229.1 every cycle, 305.0 in about one cycle of four, the other scans empty), irregular times, dense scans
    rnd = random.Random(7)
    for n, precs in ((1, (305.0,)), (2, (229.1, 305.0))):
        blocks, t = [], 0.0
        for k in range(300):
            t += 1500.0 * (0.5 + rnd.random())
            for e in range(len(precs)):
                height = round(60000 * math.exp(-((k - 150) / 30.0) ** 2) * (1 if e == 0 else 0.5))
                dense = [(100 + 11 * j + rnd.randrange(5), 1 + rnd.randrange(6)) for j in range(300)]
                pts = sorted(set([(1500 + 100 * e + j, 5 + round(height * math.exp(-(j / 2.5) ** 2))) for j in range(-4, 5)] + dense))
                pts = [] if e == 1 and len(precs) == 2 and rnd.random() < 0.75 else pts
                blocks.append(("scan", pts, t + 200 * e, float(sum(c for _, c in pts))))
        w.sample(n, blocks, {f"Experiment{e}/ExperimentHeader": header(11, pr) for e, pr in enumerate(precs)} | {"Experiment0/IonSourceParamsTable/Parameter0/ParameterData": ion_spray(5500.0)})
    w.save(out, "prodotto")
    energia = energy(out)
    dispersione = wiff_dispersione.spread(out, Writer, header, ion_spray, FULL, PRODUCT)
    wiff_dispersione.damaged(out, Writer, header, FULL, PRODUCT)
    unindexed(out)
    transizioni = transitions(out)
    programmati = scheduled(out)
    variante, refusals = variants(out)
    total = full_tic(out)
    blocchi = blocks_v13(out)
    nuova = newer_block_version(out)
    ms3 = ms3_file(out)
    dad = dad_method(out)
    ida = ida_file(out)
    (out / "riferimento.json").write_text(json.dumps({"dispositivi": wiff_dispositivi.devices_file(out, Writer, header), "ida": ida, "dadmetodo": dad, "one": one, "two": two, "serie": big, "energia": energia, "dispersione": dispersione, "transizioni": transizioni, "programmati": programmati, "variante": variante, "rifiuti": refusals, "totale": total, "blocchi": blocchi, "nuova": nuova, "ms3": ms3}))


def ida_file(out: Path):
    """`ida.wiff`: two samples of one method (survey, two product-ion experiments whose headers hold 500.0 and 321.0) over three cycles. Sample 1 was
    acquired by IDA (it has a `DDERealTimeData` stream: 32-byte header, one 32-byte row per dependent slot with other masses), so its product-ion scans
    carry the precursor of their slot (slot 3 was not triggered: mass 0, no precursor), and its index rows hold no point count at +26 (finding WF-14b); sample 2 has no such stream and keeps the fixed masses of the header."""
    method = {"Experiment0/ExperimentHeader": header(15, 30.0), "Experiment1/ExperimentHeader": header(11, 500.0), "Experiment2/ExperimentHeader": header(11, 321.0),
              "Experiment0/IonSourceParamsTable/Parameter0/ParameterData": ion_spray(5500.0)}
    blocks = [("scan", FULL if e == 0 else PRODUCT, 1000.0 * c + 100.0 * e, 1.0) for c in range(3) for e in range(3)]
    w = Writer()
    w.sample(1, blocks, method)
    w.sample(2, blocks, method)
    w.streams["SampleSubtree/Sample1/DDERealTimeData"] = bytes(32) + b"".join(struct.pack("<d8sd8s", 0.0 if k == 3 else 200.0 + k, bytes(8), 1e5, bytes(8)) for k in range(6))
    # the IDA sample's index rows hold at +26 a value that is not the point count of the block (here its highest intensity): the reader must not take it as one
    idx = bytearray(w.streams["SampleSubtree/Sample1/Idx"])
    for i, (_, content, *_rest) in enumerate(blocks):
        struct.pack_into("<d", idx, 32 + 54 * i + 26, float(max(v for _, v in content)))
    w.streams["SampleSubtree/Sample1/Idx"] = bytes(idx)
    w.save(out, "ida")
    precs = {"1": [None, 200.0, 201.0, None, 202.0, None, None, 204.0, 205.0], "2": [None, 500.0, 321.0] * 3}
    return {n: [{"id": f"sample={n} period=1 cycle={c + 1} experiment={e + 1}", "level": 1 if e == 0 else 2, "precursor": precs[n][3 * c + e]} for c in range(3) for e in range(3)] for n in precs}


def unindexed(out: Path):
    """Pairs whose `.wiff.scan` is newer than its `.wiff`: indexed MRM samples (two transitions per block, 1 s per cycle), then sections the index does not list.
    `unindexed`: sections 3 (4 blocks) and 4 (8 blocks, more than the donor has, the last one cut by 3 bytes); `unindexed_scansione`: the donor holds full scans, so the
    section cannot be read (left out); `unindexed_guasto`: a block with a NaN count is not what the layout says (left out); `unindexed_negativo`: negative baseline is valid (recovered); `unindexed_in_coda`: queued table rows without a section do not hide the section. Written to unindexed.json."""
    trs = [(300.0, 100.0, 50.0, "q1", 30.0, 9.0, 15.0, 4.0), (300.0, 80.0, 50.0, "q2", 30.0, 9.0, 25.0, 4.0)]
    method = {"Experiment0/ExperimentHeader": header(4, 0.0), "Experiment0/MassRangeEx/MassRangeEx": mrm_method(trs), "Experiment0/IonSourceParamsTable/Parameter0/ParameterData": ion_spray(5500.0)}
    mine = [[float(10 * (k + 1)), float(k)] for k in range(6)]
    w = Writer()
    for n in (1, 2):
        w.sample(n, [("mrm", v, 1000.0 * k, sum(v)) for k, v in enumerate(mine)], method)
    a = [[100.0 + k, 50.0 + k] for k in range(4)]
    b = [[200.0 + k, 0.0] for k in range(8)]
    w.unindexed(3, a)
    w.unindexed(4, b, cut=3)
    w.save(out, "unindexed")
    w = Writer()
    w.sample(1, [("scan", FULL, 1000.0, 1.0), ("scan", FULL, 2000.0, 1.0)], {"Experiment0/ExperimentHeader": header(15, 30.0)})
    w.unindexed(2, a)
    w.save(out, "unindexed_scansione")
    from wiff_riferimento_coda import unindexed_more; unindexed_more(out, Writer, method, mine, a)  # noqa: E402,E702
    t = [1000.0 * k / 60000.0 for k in range(8)]
    ref = {"sections": {"3": {"time": t[:4], "q1": [v[0] for v in a], "q2": [v[1] for v in a]}, "4": {"time": t[:7], "q1": [v[0] for v in b[:7]], "q2": [v[1] for v in b[:7]]}}}
    (out / "unindexed.json").write_text(json.dumps(ref))
    return ref


def energy(out: Path):
    """Four experiments (full scan; product ions with CE 25, with CE 35, with two energies) over two cycles: the collision energy of each product-ion experiment, None where the method has no single value."""
    ces = [None, 25.0, 35.0, None]
    method = {"Experiment0/ExperimentHeader": header(15, 30.0), "Experiment1/ExperimentHeader": header(11, 55.5), "Experiment2/ExperimentHeader": header(11, 120.0),
              "Experiment3/ExperimentHeader": header(11, 77.7), "Experiment0/IonSourceParamsTable/Parameter0/ParameterData": ion_spray(5500.0),
              "Experiment0/MassRangeEx/MassRangeEx": bytes(8), "Experiment1/MassRangeEx/MassRangeEx": mass_range(25.0), "Experiment2/MassRangeEx/MassRangeEx": mass_range(35.0),
              "Experiment3/MassRangeEx/MassRangeEx": mass_range(20.0, 40.0)}
    blocks = [("scan", FULL if e == 0 else PRODUCT, 1000.0 * cycle + 100.0 * e, 1.0) for cycle in range(2) for e in range(4)]
    w = Writer()
    w.sample(1, blocks, method)
    w.save(out, "energia")
    return {"ce": ces, "precursors": [None, 55.5, 120.0, 77.7]}


def full_tic(out: Path):
    """A full scan experiment over three cycles: the header TIC of a block is not the sum of its profile nor a float32 value (cycle 1), is missing (cycle 2, 0.0: the sum is written) or is the sum (cycle 3)."""
    ys = [expected_scan(p)[1] for p in (FULL, LATE, LATE)]
    method = {"Experiment0/ExperimentHeader": header(15, 30.0), "Experiment0/IonSourceParamsTable/Parameter0/ParameterData": ion_spray(5500.0)}
    w = Writer()
    w.sample(1, [("scan", FULL, 1000.0, 1234567.891), ("scan", LATE, 2000.0, 0.0), ("scan", LATE, 3000.0, sum(ys[2]))], method)
    w.save(out, "totale")
    return {"bpc": [max(y) for y in ys], "tic": [1234567.891, sum(ys[1]), sum(ys[2])], "time": [1000.0 / 60000.0, 2000.0 / 60000.0, 3000.0 / 60000.0]}


def mrm_method(trs) -> bytes:
    """A `MassRangeEx` stream of an MRM experiment: per transition Q1, Q3, dwell (ms), the name and the compound parameters DP, EP, CE, CXP (float32 after their UTF-16 tag)."""
    out = bytearray()
    for q1, q3, dwell, name, dp, ep, ce, cxp in trs:
        nm = name.encode("utf-16le")
        out += struct.pack("<f", q1) + bytes(4) + struct.pack("<ff", q3, dwell) + bytes(4) + bytes([len(nm), 0]) + nm
        out += b"\x04\x00D\x00P\x00" + struct.pack("<f", dp) + b"\x04\x00E\x00P\x00" + struct.pack("<f", ep)
        out += b"\x04\x00C\x00E\x00" + struct.pack("<f", ce) + b"\x06\x00C\x00X\x00P\x00" + struct.pack("<f", cxp) + bytes(4)
    return bytes(out)


def transitions(out: Path):
    """One MRM experiment with three transitions (Q1, Q3, dwell ms, name, DP, EP, CE, CXP) over four cycles: what the method says about each."""
    trs = [(364.5, 176.0, 50.0, "tpA", 40.0, 10.0, 25.0, 5.0), (364.5, 159.0, 25.5, "tpB", 41.0, 10.5, 35.0, 6.0), (250.25, 100.5, 100.0, "ref", 30.0, 9.0, 15.0, 4.0)]
    method = {"Experiment0/ExperimentHeader": header(4, 0.0), "Experiment0/MassRangeEx/MassRangeEx": mrm_method(trs), "Experiment0/IonSourceParamsTable/Parameter0/ParameterData": ion_spray(5500.0)}
    w = Writer()
    w.sample(1, [("mrm", v, 1000.0 * k, sum(v)) for k, v in enumerate(MRM)], method)
    w.save(out, "transizioni")
    # a batch run: only Method1 exists, samples 2 and 3 take their transitions from it
    batch = Writer()
    batch.sample(1, [("mrm", v, 1000.0 * k, sum(v)) for k, v in enumerate(MRM)], method)
    for n in (2, 3):
        batch.sample(n, [("mrm", v, 1000.0 * k, sum(v)) for k, v in enumerate(MRM)], None)
    batch.save(out, "transizioni_lotto")
    # a batch that mixes methods: Method1 is the MRM one, Method2 a full scan used by sample 4 only; samples 2 and 3 run the MRM method (named in their DATA)
    # and sample 2 must not take Method2 for being its number
    mixed = Writer()
    full = {"Experiment0/ExperimentHeader": header(15, 30.0)}
    mixed.sample(1, [("mrm", v, 1000.0 * k, sum(v)) for k, v in enumerate(MRM)], method, data_name="a\x01mrm_batch.dam")
    for n in (2, 3):
        mixed.sample(n, [("mrm", v, 1000.0 * k, sum(v)) for k, v in enumerate(MRM)], full if n == 2 else None, data_name="b\x01mrm_batch.dam")
    mixed.sample(4, [], full, data_name="blank\x01full_blank.dam")
    for k, dam in ((1, "mrm_batch.dam"), (2, "full_blank.dam")):
        mixed.streams[f"MethodSubtree/Method{k}/AcqMethodFileInfoStm"] = bytes(6) + ("D:\\Methods\\" + dam).encode("utf-16le") + bytes(4)
    mixed.save(out, "transizioni_misto")
    # a negative-mode run: Analyst stores the energies with their sign (one left at 0); the chromatograms carry the magnitude, none for 0
    neg = [t[:6] + (-t[6] if k < 2 else 0.0,) + t[7:] for k, t in enumerate(trs)]
    w = Writer()
    w.sample(1, [("mrm", v, 1000.0 * k, sum(v)) for k, v in enumerate(MRM)], method | {"Experiment0/ExperimentHeader": header(4, 0.0, 1), "Experiment0/MassRangeEx/MassRangeEx": mrm_method(neg)})
    w.save(out, "transizioni_neg")
    return {"transitions": [{"q1": t[0], "q3": t[1], "dwell": t[2], "name": t[3], "ce": t[6]} for t in trs],
            "negative": [{"q1": t[0], "q3": t[1], "dwell": t[2], "name": t[3], "ce": abs(t[6]) or None} for t in neg]}


def scheduled(out: Path):
    """Two MRM experiments over four cycles (one minute apart): 0 dense with two transitions, 1 scheduled (sMRM, window 60 s) with three transitions whose dwell field is the target RT (0.5, 1.5, 2.5 min) and sparse blocks."""
    dense = [(300.0, 100.0, 50.0, "d0", 30.0, 9.0, 15.0, 4.0), (301.0, 101.0, 50.0, "d1", 30.0, 9.0, 16.0, 4.0)]
    sched = [(364.5, 176.0, 0.5, "s0", 40.0, 10.0, 25.0, 5.0), (364.5, 159.0, 1.5, "s1", 41.0, 10.0, 35.0, 6.0), (250.25, 100.5, 2.5, "s2", 30.0, 9.0, 15.0, 4.0)]
    sparse = [[-3.01, 10.0, -2.01], [-3.01, 20.0, 30.0, -1.01], [-3.01, -1.01, 40.0, 50.0], [-3.01, 5.0, -1.01, 60.0]]
    method = {"Experiment0/ExperimentHeader": header(4, 0.0), "Experiment0/MassRangeEx/MassRangeEx": mrm_method(dense), "Experiment1/ExperimentHeader": header(4, 0.0),
              "Experiment1/MassRangeEx/MassRangeEx": mrm_method(sched), "Experiment1/sMRM": bytes(36) + struct.pack("<II", 1, 60) + bytes(8),
              "Experiment0/IonSourceParamsTable/Parameter0/ParameterData": ion_spray(5500.0)}
    blocks = []
    for c in range(4):
        blocks.append(("mrm", [100.0 + c, 200.0 + c], 60000.0 * c, 300.0 + 2 * c))
        blocks.append(("mrm", sparse[c], 60000.0 * c, 10.0 * (c + 1)))
    w = Writer()
    w.sample(1, blocks, method)
    w.save(out, "programmati")
    # the same run with a window for each transition: the flag and the default window in `sMRMEX`, the windows (s) in `MassRangeExEx`; the targets have
    # more than one decimal, the last transition has counts one cycle out of its window and its window opens after the end of the run
    own = [(364.5, 176.0, 0.5468, "s0", 40.0, 10.0, 25.0, 5.0), (364.5, 159.0, 1.5312, "s1", 41.0, 10.0, 35.0, 6.0), (250.25, 100.5, 9.25, "s2", 30.0, 9.0, 15.0, 4.0)]
    names = [t[3].encode("utf-16le") for t in own]
    entries = b"".join(struct.pack("<H", len(n)) + n + struct.pack("<dIdd", s, 1, 1.0, 1.0) for n, s in zip(names, (40.0, 130.0, 40.0)))
    method |= {"Experiment1/MassRangeEx/MassRangeEx": mrm_method(own), "Experiment1/sMRMEX": bytes(28) + struct.pack("<IIII", 30, 0, 1, 40),
               "Experiment1/MassRangeExEx/MassRangeExEx": bytes(32) + entries}
    w = Writer()
    w.sample(1, blocks, method)
    w.save(out, "programmati_finestre")
    # and with the times (ms) each transition was really acquired: the second one had less time than its window
    adw = "SampleSubtree/Sample1/SampleDAM/sMRMPro_adw2/sMRMPro_adw_"
    w.streams |= {adw + "Info": bytes(36) + struct.pack("<I", 3), adw + "Times": bytes(32) + struct.pack("<6I", 12000, 175000, 58000, 118000, 121000, 180000)}
    w.save(out, "programmati_prolungati")
    return {"targets": [t[2] for t in sched], "window_s": 60}


def variants(out: Path):
    """The files of the readers module. A QTRAP 5500 with four experiments (survey V1, enhanced product ion V3, precursor-ion scan V1, neutral-loss scan V1) over two cycles, and the refused files.
    The header mass is the selected ion of every MS2 scan, as ProteoWizard writes it (of a neutral loss: the loss, Da); survey, enhanced product ion, precursor ion and neutral loss give a TIC and a BPC."""
    ex = {"Experiment0/ExperimentHeader": header(15, 30.0), "Experiment1/ExperimentHeader": header(11, 55.5), "Experiment2/ExperimentHeader": header(5, 184.0),
          "Experiment3/ExperimentHeader": header(7, 217.3), "Experiment0/IonSourceParamsTable/Parameter0/ParameterData": ion_spray(5500.0)}
    pts = {1: FULL, 3: PRODUCT, 5: [(5, 4), (6, 9), (400, 12000)], 7: [(70, 1), (71, 2), (72, 7), (900, 300)]}
    blocks, want = [], []
    for cycle in range(2):
        for e, (code, level, prec, version, term) in enumerate([(15, 1, None, 1, None), (11, 2, 55.5, 3, None), (5, 2, 184.0, 1, ("MS:1000341", "precursor ion spectrum")),
                                                                (7, 2, 217.3, 1, ("MS:1000326", "constant neutral loss spectrum"))]):
            p = [pts[1], pts[3], pts[5], pts[7]][e]
            p = p if not (e == 3 and cycle == 1) else []  # an empty block (no spectrum)
            t = 1000.0 * cycle + 100.0 * e
            blocks.append(("scan", p, t, float(sum(c for _, c in p)), version))
            if p:
                want.append(spectrum(f"sample=1 period=1 cycle={cycle + 1} experiment={e + 1}", level, prec, t, p, version, term)
                            | {"loss": 217.3 if code == 7 else None})
    w = Writer()
    w.sample(1, blocks, ex, log="QTRAP 5500")
    w.save(out, "variante")
    w = Writer()  # a 3200 QTRAP whose enhanced product ion scan blocks are version 3: the engine's reader (version 2 only) would list no scans, so the file is a variant
    w.sample(1, [("scan", FULL, 100.0, 1.0, 2), ("scan", PRODUCT, 200.0, 1.0, 3)], {"Experiment0/ExperimentHeader": header(15, 30.0), "Experiment1/ExperimentHeader": header(11, 239.0)}, log="3200 QTRAP")
    w.save(out, "epi3200")
    # one TIC and one BPC with a point for every block in file order, a zero for the empty one
    traces = [{"id": k, "time": [b[2] / 60000.0 for b in blocks],
               "intensity": [(b[3] if k == "TIC" else max(expected_scan(b[1], b[4])[1])) if b[1] else 0.0 for b in blocks]} for k in ("TIC", "BPC")]
    variante = {"1": {"polarity": 1, "model": "QTRAP 5500", "spectra": want, "chromatograms": traces}}
    refusals = {}
    one = [("scan", FULL, 1000.0, 1.0)]
    w = Writer()  # two periods: the reader has no real file with one, so it refuses
    w.sample(1, one, {"Experiment0/ExperimentHeader": header(15, 30.0), "Period1/Experiment0/ExperimentHeader": header(15, 30.0)}, log="QTRAP 6500+")
    w.save(out, "periods")
    refusals["periods"] = "periods=2"
    w = Writer()  # one pair, three samples: read, acquired nothing (no Idx), refused (an enhanced-resolution experiment, a scan type no reader reads): the listing tells the refused one from the empty one
    w.sample(1, one, {"Experiment0/ExperimentHeader": header(15, 30.0)})
    w.sample(2, [])
    del w.streams["SampleSubtree/Sample2/Idx"]
    w.sample(3, one, {"Experiment0/ExperimentHeader": header(12, 0.0)})
    w.save(out, "rifiutato")
    w = Writer()  # an enhanced-resolution experiment (scan type 12: named in the table, never seen in a file)
    w.sample(1, one, {"Experiment0/ExperimentHeader": header(12, 0.0)}, log="QTRAP 5500")
    w.save(out, "er")
    refusals["er"] = "scan type code 12 (experiment 1)"
    w = Writer()  # an unknown code
    w.sample(1, one, {"Experiment0/ExperimentHeader": header(21, 0.0)}, log="QTRAP 5500")
    w.save(out, "code")
    refusals["code"] = "scan type code 21 (experiment 1)"
    w = Writer()  # a block of the TOF family under a scan experiment
    w.sample(1, one, {"Experiment0/ExperimentHeader": header(15, 30.0)}, log="QTRAP 5500")
    w.scan[44:48] = b"\xff\xff\xff\xff"
    w.save(out, "tofblock")
    refusals["tofblock"] = "TOF block"
    w = Writer()  # a scan block of a version nobody knows
    w.sample(1, one, {"Experiment0/ExperimentHeader": header(15, 30.0)}, log="QTRAP 5500")
    w.scan[48:52] = struct.pack("<I", 4)
    w.save(out, "version4")
    refusals["version4"] = "scan block version 4"
    return variante, refusals


def blocks_v13(out: Path):
    """A 3200-like sample (codes 15 and 11, no model name) whose scan blocks are V1, V3 and V2, with one negative experiment (polarity in the header, the ion spray voltage positive):
    what the site engine reads without the readers module. Per experiment: the polarity and the expected spectra."""
    ex = {"Experiment0/ExperimentHeader": header(15, 30.0), "Experiment1/ExperimentHeader": header(11, 55.5, 1),
          "Experiment2/ExperimentHeader": header(15, 30.0, 0), "Experiment0/IonSourceParamsTable/Parameter0/ParameterData": ion_spray(5500.0)}
    versions = [1, 3, 2]
    pts = [FULL, PRODUCT, FULL]
    blocks, want = [], []
    for cycle in range(2):
        for e in range(3):
            t = 1000.0 * cycle + 100.0 * e
            blocks.append(("scan", pts[e], t, float(sum(c for _, c in pts[e])), versions[e]))
            want.append(spectrum(f"sample=1 period=1 cycle={cycle + 1} experiment={e + 1}", 2 if e == 1 else 1, 55.5 if e == 1 else None, t, pts[e], versions[e]))
    w = Writer()
    w.sample(1, blocks, ex)
    w.save(out, "blocchi")
    return {"polarity": [1, -1, 1], "spectra": want}


def newer_block_version(out: Path):
    """A sample whose scan blocks are version 4 (a head with four ranges, never seen on a real file): read with the nearest layout; the expected spectra."""
    w = Writer()
    w.sample(1, [("scan", FULL, 100.0 * k, float(sum(c for _, c in FULL)), 4) for k in range(3)], {"Experiment0/ExperimentHeader": header(15, 30.0)}, log="QTRAP 5500")
    w.save(out, "nuova")
    return {"spectra": [spectrum(f"sample=1 period=1 cycle={k + 1} experiment=1", 1, None, 100.0 * k, FULL, 4) for k in range(3)]}


def ms3_file(out: Path):
    """Three samples of a QTRAP 3200-like pair: a survey scan (code 15), an MS3 experiment (code 13: first precursor in `ExperimentHeader` +42, second one in `ExperimentHeaderQTrapEX` +64,
    scan blocks V3, one empty) and a sample of an unknown code (21): the third must not stop the first two from opening."""
    q = bytearray(136)
    q[64:72] = struct.pack("<d", 194.1)
    ms3 = [[(60, 5), (400, 70)], [], [(61, 9), (1300, 3000)]]
    w = Writer()
    w.sample(1, [("scan", FULL, 100.0, 1.0, 2)], {"Experiment0/ExperimentHeader": header(15, 30.0)}, data_name="ms2 sample")
    w.sample(2, [("scan", p, 100.0 * k, float(sum(c for _, c in p)), 3) for k, p in enumerate(ms3)],
             {"Experiment0/ExperimentHeader": header(13, 237.1), "Experiment0/ExperimentHeaderQTrapEX": bytes(q)}, data_name="*ms3 sample")
    w.sample(3, [("scan", FULL, 100.0, 1.0, 2)], {"Experiment0/ExperimentHeader": header(21, 0.0)}, data_name="odd sample")
    w.save(out, "ms3")
    spectra = [spectrum(f"sample=2 period=1 cycle={k + 1} experiment=1", 3, 194.1, 100.0 * k, p, 3) | {"parent": 237.1} for k, p in enumerate(ms3) if p]
    return {"spectra": spectra, "names": ["ms2 sample", "*ms3 sample", "odd sample"]}


def lc_method() -> bytes:
    """`DeviceMethod1/VendorAppMethod` of an LC with a PDA: the XML Analyst writes (pumps, time program, PDA, oven), wrapped in bytes that are not XML."""
    def par(n, v):
        return f"<Parameter><Name>{n}</Name><Value>{v}</Value><Unit></Unit></Parameter>"

    def row(*cells):
        return "<row>" + "".join(f"<Field{i}>{c}</Field{i}>" for i, c in enumerate(cells, 1)) + "</row>"
    prog = row("Time", "Module", "Device", "Event", "Value") + "".join(row(t, "Pump", "dev", ev, v) for t, ev, v in GRADIENT) + row("2.00", "Controller", "dev", "Stop", "")
    return ("junk<SCIEX_ANALYST_ACQUISITION_METHOD><Categories>"
            f"<Category><Title>Pumps</Title>{par('Total Flow', '0.3')}{par('B Concentration', '10')}</Category>"
            f"<Category><Title>System Controller</Title><Table><Name>Time Program</Name>{prog}</Table></Category>"
            f"<Category><Title>PDA Detector</Title>{par('Start WL', '210')}{par('Stop WL', '400')}{par('Wave Step', '1')}</Category>"
            f"<Category><Title>Oven</Title>{par('Temperature', '40')}</Category>"
            "</Categories></SCIEX_ANALYST_ACQUISITION_METHOD>tail").encode()


GRADIENT = [("0.50", "Pump B Conc.", "60"), ("1.50", "Pump B Conc.", "95")]


def dad_method(out: Path):
    """`dadmetodo.wiff`: a 3200 QTRAP full scan whose blocks are all version 1 (so the site sends it to the readers module), with an optical detector
    (191 wavelengths, 210-400 nm, on Device_1 as Analyst writes it) and the LC method in `DeviceMethod1/VendorAppMethod`. The module's mzML must carry both."""
    blocks = [("scan", [(100 + k, 50 + k)], 1000.0 * k, 50.0 + k, 1) for k in range(30)]
    ts = [0.05 * k for k in range(30)]
    rows = [[5 + 300 * math.exp(-((j - 44) / 10) ** 2) * math.exp(-((t - 0.8) / 0.2) ** 2) for j in range(191)] for t in ts]
    w = Writer()
    w.sample(1, blocks, {"Experiment0/ExperimentHeader": header(15, 30.0)}, log="3200 QTRAP", dad=(ts, 210.0, 1.0, rows))
    for k in [k for k in w.streams if "/Devices/Device_0/" in k]:
        w.streams[k.replace("Device_0", "Device_1")] = w.streams.pop(k)
    w.streams["MethodSubtree/Method1/DeviceMethod1/VendorAppMethod"] = lc_method()
    w.save(out, "dadmetodo")
    return {"points": len(ts), "nm": [210.0, 400.0, 191], "gradient": [[0.0, 10.0]] + [[float(t), float(v)] for t, _, v in GRADIENT]}


if __name__ == "__main__":
    main()
