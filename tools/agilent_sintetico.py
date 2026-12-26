"""Synthetic Agilent MassHunter .D folder (MSScan.bin + MSPeak.bin + the small files), written with the layout of MSScan.xsd: no laboratory data.
    python3 tools/agilent_sintetico.py <out folder> [name.D] [scans]
A chromatographic peak of m/z 84 and 86 (ratio 3:2) at 3.2 min on a flat background of m/z 51 and 207, 3.0 to 3.4 min."""
import math
import struct
import sys
from pathlib import Path

REC = struct.Struct("<iiidiidddiiiiddddddd" + "ii" + "i" + "q" + "ii" + "dddd")


def scans(n):
    out = []
    for k in range(n):
        t = 3.0 + 0.4 * k / max(1, n - 1)
        g = math.exp(-((t - 3.2) / 0.03) ** 2)
        out.append((t, [(51.0, 40.0), (84.0, 20.0 + 5000.0 * g), (86.0, 15.0 + 3300.0 * g), (207.0, 60.0)]))
    return out


def write(root: Path, name: str = "synt.D", n: int = 120, method_file: str = "", sim: tuple = ()) -> Path:
    """`method_file`: the acquisition method file name the run records (sequence.xml); `sim`: the SIM ions of a method written for them (acqmeth.txt), none = no method report."""
    d = root / name
    (d / "AcqData").mkdir(parents=True, exist_ok=True)
    peak = bytearray(68)
    head = bytearray(160)
    head[0:2] = b"\x01\x01"
    head[88:92] = struct.pack("<i", 160)
    recs = bytearray()
    for k, (t, pts) in enumerate(scans(n)):
        off = len(peak)
        peak += b"".join(struct.pack("<d", p[0]) for p in pts) + b"".join(struct.pack("<d", float(p[1])) for p in pts)
        tic = sum(p[1] for p in pts)
        bp = max(pts, key=lambda p: p[1])
        recs += REC.pack(k + 1, 1, 0, t, 1, 1, tic, bp[0], bp[1], k + 1, 0, 2, 0, 0.0, 0.0, 0.0, 0.0, 0.0, 1050.0, 0.0, 0, 0, 1, off, len(pts) * 16, len(pts), 1.7e308, bp[1], 0.0, 0.0)
    (d / "AcqData/MSScan.bin").write_bytes(bytes(head + recs))
    (d / "AcqData/MSPeak.bin").write_bytes(bytes(peak))
    (d / "AcqData/MSTS.xml").write_text(f'<?xml version="1.0"?><TimeSegments><Version>3</Version><TimeSegment TimeSegmentID="1"><StartTime>3</StartTime><EndTime>3.4</EndTime><NumOfScans>{n}</NumOfScans></TimeSegment></TimeSegments>', encoding="utf-8")
    (d / "AcqData/Devices.xml").write_text('<Devices><Device DeviceID="1"><Name>SingleQuadrupole</Name><ModelNumber>5977</ModelNumber><SerialNumber>SYNTH0001</SerialNumber></Device></Devices>', encoding="utf-8")
    (d / "AcqData/Contents.xml").write_text("<Contents><AcquiredTime>2025-01-02T10:11:12.5+01:00</AcquiredTime><SeparationTechnique>2</SeparationTechnique><AcqSoftwareVersion>MassHunter GC/MS Acquisition  10.0.1.1</AcqSoftwareVersion></Contents>", encoding="utf-8")
    if method_file:
        (d / "AcqData/sequence.xml").write_text(f"<SequenceTableDataSet><Sequence><AcqMethodFileName>{method_file}</AcqMethodFileName></Sequence></SequenceTableDataSet>", encoding="utf-8")
    if sim:
        ions = "  ".join(f"({m:8.2f},70  )" for m in sim)
        text = ("oven\nHold Time 1 min\nMS Information\nAcquisition Mode         : SIM\nSolvent Delay (minutes)  : 1\n[SIM Parameters]\nGroup 1               Group ID                  : A\n"
                f"Resolution                : 1\nGroup Start Time          : 1\nDwell In Group            :(  Mass,  Dwell) (  Mass,  Dwell)\n                           {ions}\n\n[MSZones]\nMS Source : 230 C\n")
        (d / "acqmeth.txt").write_bytes(text.encode("utf-16"))
    return d


def write_old(root: Path, name: str = "vecchia.D", n: int = 60, gc: bool = False) -> Path:
    """An older run: only the ChemStation data.ms (big-endian records, m/z in twentieths), same peak as `write`.
    `gc`: the shape of a GC/MS folder copied whole but for the converted index: data.ms on top, AcqData holding only Contents.xml, and the side files (acqmeth.txt, checksum.xml, GC.ini, runstart.txt)."""
    d = root / name
    d.mkdir(parents=True, exist_ok=True)
    if gc:
        (d / "AcqData").mkdir(exist_ok=True)
        (d / "AcqData/Contents.xml").write_text("<Contents><AcquiredTime>2025-01-02T10:11:12.5+01:00</AcquiredTime><SeparationTechnique>2</SeparationTechnique><AcqSoftwareVersion>MassHunter GC/MS Acquisition  10.0.1.1</AcqSoftwareVersion></Contents>", encoding="utf-8")
        (d / "acqmeth.txt").write_bytes("synthetic method\r\n".encode("utf-16"))
        (d / "checksum.xml").write_text("<checksum/>", encoding="utf-8")
        (d / "GC.ini").write_text("[GC]\n", encoding="utf-8")
        (d / "runstart.txt").write_text("2025-01-02 10:11:12\n", encoding="utf-8")
    b = bytearray(0x140)
    b[0:2] = b"\x01\x32"
    for o, t in ((0x04, "GC / MS Data File"), (0x18, "vecchia")):
        b[o] = len(t)
        b[o + 1 : o + 1 + len(t)] = t.encode()
    b[0x10A:0x10C] = struct.pack(">H", (0x140 + 2) // 2)
    b[0x116:0x11A] = struct.pack(">I", n)
    for t, pts in scans(n):
        peaks = [(round(m * 20), min(int(a), 0x3FFF)) for m, a in pts]
        b += struct.pack(">HIHHHH", (24 + 4 * (len(peaks) + 1)) // 2, round(t * 60000), 12, 1, 0, len(peaks))
        b += struct.pack(">HH", *max(peaks, key=lambda p: p[1]))
        for m, a in reversed(peaks):
            b += struct.pack(">HH", m, a)
        b += struct.pack(">HHHI", 5, 4, 0, sum(a for _, a in peaks))
    (d / "data.ms").write_bytes(bytes(b))
    return d


XSD = """<?xml version="1.0" encoding="utf-8"?><xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"><xs:complexType name="ScanRecordType"><xs:sequence>""" + "".join(
    f'<xs:element name="{n}" type="xs:{t}"/>'
    for n, t in (
        ("ScanID", "int"), ("ScanMethodID", "int"), ("TimeSegmentID", "int"), ("ScanTime", "double"), ("MSLevel", "int"), ("ScanType", "int"), ("TIC", "double"),
        ("BasePeakMZ", "double"), ("BasePeakValue", "double"), ("CalibrationID", "int"), ("CycleNumber", "int"), ("IonMode", "int"), ("IonPolarity", "int"),
        ("Fragmentor", "double"), ("CollisionEnergy", "double"), ("MzOfInterest", "double"), ("AbundanceLimit", "double"), ("SamplingPeriod", "double"),
        ("Threshold", "double"), ("ChargeState", "int"), ("ChromScaleFactor", "float"), ("MassCalOffset", "long"), ("ActualsOffset", "long"), ("NumOfActualsPerScan", "int"),
    )
) + """<xs:element name="DataDependentScanParamType" type="DataDependentScanParamType"/><xs:element name="SpectrumParamValues" type="SpectrumParamsType" maxOccurs="unbounded"/></xs:sequence></xs:complexType>
<xs:complexType name="SpectrumParamsType"><xs:sequence><xs:element name="SpectrumFormatID" type="xs:int"/><xs:element name="SpectrumOffset" type="xs:long"/><xs:element name="ByteCount" type="xs:int"/><xs:element name="PointCount" type="xs:int"/><xs:element name="UncompressedByteCount" type="xs:int"/><xs:element name="MinX" type="xs:double"/><xs:element name="MaxX" type="xs:double"/><xs:element name="MinY" type="xs:double"/><xs:element name="MaxY" type="xs:double"/><xs:element name="MeasuredNoise" type="xs:double"/></xs:sequence></xs:complexType>
<xs:complexType name="DataDependentScanParamType"><xs:sequence><xs:element name="DDScanID" type="xs:int"/><xs:element name="DDScanParamMz" type="xs:double"/></xs:sequence></xs:complexType></xs:schema>"""
LREC = struct.Struct("<iiidiiddd" "iiii" "dddddd" "i" "f" "qq" "i" "id" "iqiii" "ddddd")
assert LREC.size == 220


def write_lcmsd_uv(root: Path, name: str = "lcsynth.D", n: int = 60, cut: int = 0) -> Path:
    """An LC/MSD run of two signals (the scans of `write_old`, positive and negative) with its diode array: `dad1.uv`, the UV spectra from 200 to 300 nm by 5 with one peak at 260 nm
    (`cut` bytes missing at the end), and `dad1A.ch`, the trace at 260 nm. Layouts: docs/agenti/agilent-detectors.md."""
    d = write_old(root, name, n)
    (d / "MSD2.MS").write_bytes((d / "data.ms").read_bytes())
    (d / "data.ms").rename(d / "MSD1.MS")
    (d / "ACQ.M").mkdir(exist_ok=True)
    (d / "ACQ.M/ACQ.MS").write_bytes(b"[General]\r\nSignal Summary=EPos\r\nSignal Summary 2=ENeg\r\n")

    def text(b, at, s):
        b[at : at + 1 + 2 * len(s)] = bytes([len(s)]) + s.encode("utf-16-le")

    times = [round(t * 60000) for t, _ in scans(n)]
    top = lambda k: 2000 * math.exp(-0.5 * ((k - n / 2) / 4) ** 2)
    rows = [[round(top(k) * math.exp(-0.5 * ((nm - 260) / 12) ** 2)) for nm in range(200, 301, 5)] for k in range(n)]
    uv = bytearray(0x1000)
    uv[0:4] = b"\x03131"
    uv[0x116:0x11A] = struct.pack(">I", n)
    uv[0xC0D:0xC15] = struct.pack(">d", 0.05)
    text(uv, 0xC15, "mAU")
    for t, row in zip(times, rows):
        uv += struct.pack("<HHIHHH8x", 67, 22 + 2 * len(row), t, 4000, 6000, 100)
        uv += struct.pack(f"<{len(row)}h", *(b - a for a, b in zip([0, *row], row)))
    (d / "dad1.uv").write_bytes(bytes(uv[: len(uv) - cut]))
    ch = bytearray(0x1800)
    ch[0:4] = b"\x03130"
    ch[0x11A:0x122] = struct.pack(">ii", times[0], times[-1])
    text(ch, 0x104C, "mAU")
    text(ch, 0x1075, "DAD A, Sig=260,4 Ref=off")
    ch[0x127C:0x1284] = struct.pack(">d", 0.05)
    y = [row[12] for row in rows]
    for a in range(0, n, 100):
        part = [b - c for b, c in zip(y[a : a + 100], [y[a - 1] if a else 0, *y[a:]])]
        ch += struct.pack(f">BB{len(part)}h", 0x10, len(part), *part)
    (d / "dad1A.ch").write_bytes(bytes(ch + b"\0\0"))
    return d


def lzf_literal(b: bytes) -> bytes:
    """An LZF stream that has only literal runs (the shortest valid encoder)."""
    return b"".join(bytes([len(b[i : i + 32]) - 1]) + b[i : i + 32] for i in range(0, len(b), 32))


def write_lcms(root: Path, name: str, kind: str, n: int = 40) -> Path:
    """An LC/MS run with the layout of the Q-TOF/QqQ xsd. kind "mrm": one MRM visit per cycle, two transitions of the precursor 301.1 (Q3 150.05 and 200.05), negative polarity;
    kind "profile": MS1 profile scans (MSProfile.bin, LZF, calibration of DefaultMassCal.xml) with a peak at m/z 297.6 and a centroided MS2 scan every 10 cycles;
    kind "mixed": the visits of "mrm" in MSPeak.bin and, every other cycle, the profile scans of "profile" in MSProfile.bin."""
    d = root / name
    (d / "AcqData").mkdir(parents=True, exist_ok=True)
    data, head, recs = bytearray(), bytearray(160), bytearray()
    peak = bytearray(68) if kind == "mixed" else data
    head[0:2] = b"\x01\x01"
    head[88:92] = struct.pack("<i", 160)
    a, x0, dx, npts = 0.1, 170.0, 0.05, 100
    for k in range(n):
        t = 1.0 + 0.05 * k
        g = math.exp(-(((t - 2.0) / 0.2) ** 2))
        visit = kind == "mrm" or (kind == "mixed" and k % 2 == 0)
        off = len(peak if visit else data)
        if visit:
            mz, ys = [150.05, 200.05], [100.0 + 4000.0 * g, 60.0 + 2500.0 * g]
            peak += b"".join(struct.pack("<d", m) for m in mz) + b"".join(struct.pack("<f", y) for y in ys)
            recs += LREC.pack(k + 1, 1, 1, t, 2, 256, sum(ys), mz[0], ys[0], 1, k + 1, 0, 1, 120.0, 20.0, 301.1, 0.0, 0.0, 0.0, 0, 1.0, 0, 0, 0, 0, 0.0,
                              3, off, 24, 2, 24, mz[0], mz[1], min(ys), max(ys), 0.0)
        elif kind == "profile" and k % 10 == 9:
            mz, ys = [105.07, 150.1], [80.0, 900.0 * (1 + g)]
            data += b"".join(struct.pack("<d", m) for m in mz) + b"".join(struct.pack("<f", y) for y in ys)
            recs += LREC.pack(k + 1, 2, 1, t, 2, 512, sum(ys), mz[1], ys[1], 1, k + 1, 1, 0, 175.0, 20.0, 297.6, 0.0, 0.0, 0.0, 0, 1.0, 0, 0, 0, 0, 297.6,
                              2, off, 24, 2, 24, mz[0], mz[1], min(ys), max(ys), 0.0)
        else:
            ys = [int(30 + 6000 * g * math.exp(-(((i - 50) / 3.0) ** 2))) for i in range(npts)]
            raw = struct.pack("<dd", x0, dx) + b"".join(struct.pack("<i", y) for y in ys)
            blk = lzf_literal(raw)
            data += blk
            recs += LREC.pack(k + 1, 1, 1, t, 1, 1, float(sum(ys)), 297.6, float(max(ys)), 1, k + 1, 1, 0, 175.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0, 1.0, 0, 0, 0, 0, 0.0,
                              1, off, len(blk), npts, len(raw), 0.0, 0.0, 0.0, 0.0, 0.0)
    (d / "AcqData/MSScan.bin").write_bytes(bytes(head + recs))
    (d / "AcqData" / ("MSPeak.bin" if kind == "mrm" else "MSProfile.bin")).write_bytes(bytes(data))
    if kind != "mrm":
        (d / "AcqData" / "MSPeak.bin").write_bytes(bytes(peak) if kind == "mixed" else b"")   # a profile-only run keeps an empty MSPeak.bin
    (d / "AcqData/MSScan.xsd").write_text(XSD, encoding="utf-8")
    (d / "AcqData/MSTS.xml").write_text(f'<?xml version="1.0"?><TimeSegments><Version>3</Version><TimeSegment TimeSegmentID="1"><StartTime>1</StartTime><EndTime>{1 + 0.05 * n}</EndTime><NumOfScans>{n}</NumOfScans></TimeSegment></TimeSegments>', encoding="utf-8")
    (d / "AcqData/Devices.xml").write_text('<Devices><Device DeviceID="1"><Name>QTOF</Name><ModelNumber>G6550A</ModelNumber><SerialNumber>SYNTH0002</SerialNumber></Device></Devices>', encoding="utf-8")
    (d / "AcqData/Contents.xml").write_text("<Contents><AcquiredTime>2025-02-03T09:10:11.5+01:00</AcquiredTime><SeparationTechnique>1</SeparationTechnique></Contents>", encoding="utf-8")
    if kind != "mrm":
        (d / "AcqData/DefaultMassCal.xml").write_text(
            f'<?xml version="1.0"?><DefaultMassCal><DefaultCalibration DefaultCalibrationID="1"><Step StepNumber="1"><CalibrationFormula>Traditional</CalibrationFormula><Value Number="1">{a}</Value><Value Number="2">0</Value></Step></DefaultCalibration></DefaultMassCal>',
            encoding="utf-8",
        )
    return d


if __name__ == "__main__":
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    print(write(out, sys.argv[2] if len(sys.argv) > 2 else "synt.D", int(sys.argv[3]) if len(sys.argv) > 3 else 120))


def _packed(path: Path, start: int, at: int, of: str, fields: dict, rows: list) -> None:
    """A file of packed records and the xsd that lays them out: `fields` name -> xs type, `rows` dicts by name (0 for the others); the place of the first record is the i32 at `at`."""
    code = {"short": "h", "int": "i", "long": "q", "double": "d"}
    st = struct.Struct("<" + "".join(code[t] for t in fields.values()))
    head = bytearray(start)
    head[at:at + 4] = struct.pack("<i", start)
    path.write_bytes(bytes(head) + b"".join(st.pack(*(r.get(n, 0) for n in fields)) for r in rows))
    els = "".join(f'<xs:element name="{n}" type="xs:{t}"/>' for n, t in fields.items())
    path.with_suffix(".xsd").write_text(f'<xs:schema><xs:complexType name="{of}"><xs:sequence>{els}</xs:sequence></xs:complexType></xs:schema>', encoding="utf-8")


def write_icp(root: Path, name: str = "icp.d", sweeps: int = 12, pairs: bool = False) -> Path:
    """An ICP-MS run of invented counts: `sweeps` sweeps over three elements, 0.1 s on each; `pairs`: of a triple quadrupole, whose masses are in `MSTS_XAddition.xml`.
    Layout: docs/agenti/agilent-icp.md."""
    d = root / name
    (d / "AcqData").mkdir(parents=True, exist_ok=True)
    masses, q3 = [(44, "Ca"), (75, "As"), (202, "Hg")], [60, 91, 202]
    scan, prof = bytearray(208), bytearray(68)
    scan[88:92] = struct.pack("<i", 208)
    for k in range(sweeps):
        ys = [round(1000 * (m + 1) * math.exp(-(((k - sweeps / 2) / 2) ** 2))) / 1.0 for m in range(3)]
        t, off, top = 0.01 * (k + 1), len(prof), max(range(3), key=ys.__getitem__)
        prof += struct.pack("<3f", *((1, 2, 3) if pairs else (m for m, _ in masses))) + struct.pack("<9d", *ys, *ys, 5e3, 5e3, 5e3)
        scan += struct.pack("<3idii3d3idiqii4dqi", k + 1, 1, 1, t, 2 if pairs else 1, 1, sum(ys), masses[top][0], ys[top], 2, 1024, 0, 0.05, 1, off, 84, 3, 44, 202, min(ys), max(ys), 72 + 36 * k, 36)
    (d / "AcqData/MSScan.bin").write_bytes(bytes(scan))
    (d / "AcqData/MSProfile.bin").write_bytes(bytes(prof))
    (d / "AcqData/MSTS.xml").write_text(f'<TimeSegments><TimeSegment TimeSegmentID="1"><StartTime>0</StartTime><EndTime>1</EndTime><NumOfScans>{sweeps}</NumOfScans></TimeSegment></TimeSegments>', encoding="utf-8")
    ions = "".join(f"<Masses><Mass>{k + 1 if pairs else m}</Mass><Name>{e}</Name><AccumulationTime>0.1</AccumulationTime></Masses>" for k, (m, e) in enumerate(masses))
    (d / "AcqData/MSTS_XSpecific.xml").write_text(f'<IonRecords><IonRecord TimeSegmentID="1">{ions}</IonRecord></IonRecords>', encoding="utf-8")
    (d / "AcqData/Devices.xml").write_text(f'<Devices><Device DeviceID="1"><Name>{"ICPQQQ" if pairs else "ICPMS"}</Name><ModelNumber>G0000A</ModelNumber><SerialNumber>SYNTH0003</SerialNumber></Device></Devices>', encoding="utf-8")
    if pairs:
        two = "".join(f"<MSTS_XAddition_IndexedMasses><Index>{k + 1}</Index><PrecursorIonMZ>{m}</PrecursorIonMZ><ProductIonMZ>{q3[k]}</ProductIonMZ></MSTS_XAddition_IndexedMasses>" for k, (m, _) in enumerate(masses))
        (d / "MSTS_XAddition.xml").write_text(f'<ArrayOfMSTS_XAddition><MSTS_XAddition TimeSegmentID="1"><ScanType>MS_MS</ScanType><IndexedMasses>{two}</IndexedMasses></MSTS_XAddition></ArrayOfMSTS_XAddition>', encoding="utf-8")
    return d


def write_ims(root: Path, name: str = "ims.d", frames: int = 3) -> Path:
    """An ion-mobility run (docs/agenti/agilent-ims.md): `frames` frames of four drift bins of 0.25 ms, a peak of 60 + 100 + 40 counts in the bins 2 and 3 of each."""
    d = root / name / "AcqData"
    d.mkdir(parents=True)
    n, scans, rows, prof = 500, [], [], bytearray(68)
    for f in range(1, frames + 1):
        for b, k in enumerate((2, 0, 1, 1, 0)):        # the stored sum, then the bins
            ys = [60 * k, 100 * k, 40 * k] if k else []
            blk = struct.pack("<ddI", 30000.0, 2.0, n | 0x90000000)
            blk += struct.pack("<ii3i", -200, -3, *ys) if k else b""
            scans.append({"ScanID": len(scans), "FrameID": f, "DriftBin": b, "TIC": sum(ys), "BaseAbund": max(ys, default=0),
                          "MsProfByteCount": len(blk), "MsProfOffset": len(prof), "MsProfPointCount": n})
            prof += blk
        rows.append({"FrameId": f, "FrameMethodId": 1, "TimeSegmentId": 1, "FragClass": 1, "FrameScanTime": 0.5 * f, "FrameTic": 400})
    _packed(d / "MSScan.bin", 296, 88, "ScanRecordType", {"ScanID": "int", "FrameID": "short", "DriftBin": "short", "TIC": "double", "BaseAbund": "int", "MsProfByteCount": "int", "MsProfOffset": "long", "MsProfPointCount": "int"}, scans)
    _packed(d / "IMSFrame.bin", 100, 72, "FrameRecordType", {"FrameId": "short", "FrameMethodId": "short", "TimeSegmentId": "short", "FragClass": "short", "FrameScanTime": "double", "FrameTic": "double"}, rows)
    (d / "MSProfile.bin").write_bytes(bytes(prof))
    (d / "IMSFrameMeth.xml").write_text('<FrameMethods><FrameMethod FrameMethId="1"><DefMassCalId>1</DefMassCalId><FrameDtPeriod>0.25</FrameDtPeriod><IonPolarity>0</IonPolarity></FrameMethod></FrameMethods>', encoding="utf-8")
    (d / "DefaultMassCal.xml").write_text('<DefaultMassCal><DefaultCalibration DefaultCalibrationID="1"><Step StepNumber="1"><CalibrationFormula>Traditional</CalibrationFormula><Value Number="1">0.0008</Value><Value Number="2">0</Value></Step></DefaultCalibration></DefaultMassCal>', encoding="utf-8")
    return d.parent


def write_method_m(root: Path, name: str = "metodo prova.m") -> Path:
    """A method folder *.m outside any run: only DaMethod/Quant/quantitative.xml with two made-up compounds (a target without m/z, qualifier ions, calibration levels)."""
    d = root / name / "DaMethod" / "Quant"
    d.mkdir(parents=True, exist_ok=True)
    comp = lambda i, nm, rt: (f"<TargetCompound><CompoundID>{i}</CompoundID><CompoundName>{nm}</CompoundName><CompoundType>Target</CompoundType>"
                              f"<ConcentrationUnits>ng/ml</ConcentrationUnits><CurveFit>fitLinear</CurveFit><CurveFitOrigin>originIgnore</CurveFitOrigin><CurveFitWeight>weightEqual</CurveFitWeight>"
                              f"<ISTDFlag>false</ISTDFlag><MZ>0</MZ><MZExtractionWindowFilterLeft>0.3</MZExtractionWindowFilterLeft><MZExtractionWindowFilterRight>0.7</MZExtractionWindowFilterRight>"
                              f"<MZExtractionWindowUnits>Thomsons</MZExtractionWindowUnits><RetentionTime>{rt}</RetentionTime><RetentionTimeWindow>10</RetentionTimeWindow>"
                              f"<RetentionTimeWindowUnits>Percent</RetentionTimeWindowUnits><ScanType>Ms1SIM</ScanType></TargetCompound>")
    q = lambda i, k, mz, r: f"<TargetQualifier><CompoundID>{i}</CompoundID><QualifierID>{k}</QualifierID><MZ>{mz}</MZ><RelativeResponse>{r}</RelativeResponse><QualifierRangeMinimum>{r - 5}</QualifierRangeMinimum><QualifierRangeMaximum>{r + 5}</QualifierRangeMaximum></TargetQualifier>"
    lv = lambda i, k, c: f"<Calibration><CompoundID>{i}</CompoundID><LevelName>{k}</LevelName><LevelConcentration>{c}</LevelConcentration><LevelEnable>true</LevelEnable></Calibration>"
    body = comp(0, "composto-a", 7.5) + comp(1, "composto-b", 10.25) + q(0, 0, 108.1, 25) + q(0, 1, 135.1, 15) + q(1, 0, 111, 35) + "".join(lv(0, k + 1, c) for k, c in enumerate((0.1, 1, 10)))
    (d / "quantitative.xml").write_text('﻿<?xml version="1.0" encoding="utf-8"?>\n<QuantitationDataSet DataVersion="2" ReferenceWindow="80" ReferenceWindowPercentOrMinutes="Percent" '
                                       f'NonReferenceWindow="70" CorrelationWindow="0.1" xmlns="Quantitation">{body}</QuantitationDataSet>', encoding="utf-8")
    return d.parent.parent
