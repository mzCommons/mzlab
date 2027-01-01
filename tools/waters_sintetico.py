"""Synthetic Waters MassLynx .raw folder (_FUNCTNS.INF, _FUNC001/002 .DAT + .IDX, _HEADER.TXT), written with the layout of docs/agenti/waters.md: no laboratory data.
    python3 tools/waters_sintetico.py <out folder> [name.raw] [scans]
Function 1 scans m/z 100-1000 (12-byte records, centroids): a chromatographic peak of m/z 150.1 (and a flat m/z 300.3) at 1.5 min; function 2 is an MRM function with two channels
(200.1 > 100.2 and 300.3 > 150.4, 4-byte values) with a peak at the same time. The same folder as `crates/mzlab-lettori/tests/common_waters/mod.rs` builds, with more scans.
`write_flags` writes a folder with the index marks set both ways (0x18 calibrated by mzLab, 0x4C stored calibrated)."""
import math
import struct
import sys
from pathlib import Path


def word_mz(mz: float) -> int:
    e = math.floor(math.log2(mz)) + 1
    return (e << 27) | (round(mz / 2.0**e * (1 << 27)) & 0x07FFFFFF)


def word_int(i: int) -> int:
    e = i.bit_length()
    return (e << 22) | (round(i * 2.0 ** (21 - e)) & 0x1FFFFF)


def idx_row(offset: int, count: int, tic: float, rt: float) -> bytes:
    return struct.pack("<IIff", offset, count | 0x18000000, tic, rt) + bytes(6)


def func_record(tipo: int, below: int, cycle: float, slots) -> bytes:
    r = bytearray(416)
    r[0], r[1] = tipo, below
    r[2:6] = struct.pack("<f", cycle)
    for k, (q1, q3, dwell) in enumerate(slots):
        r[0x20 + 4 * k : 0x24 + 4 * k] = struct.pack("<f", dwell)
        r[0xA0 + 4 * k : 0xA4 + 4 * k] = struct.pack("<f", q1)
        r[0x120 + 4 * k : 0x124 + 4 * k] = struct.pack("<f", q3)
    return bytes(r)


def write(root: Path, name: str = "synt.raw", n: int = 40, mrm=((200.1, 100.2), (300.3, 150.4))) -> Path:
    d = root / name
    d.mkdir(parents=True, exist_ok=True)
    dat1, idx1, dat2, idx2 = bytearray(), bytearray(), bytearray(), bytearray()
    for k in range(n):
        rt = 0.5 + 2.0 * k / max(1, n - 1)
        g = math.exp(-(((rt - 1.5) / 0.15) ** 2))
        peaks = [(150.1, 100 + round(8000 * g)), (300.3, 500), (450.4, 300)]
        off = len(dat1)
        for mz, it in peaks:
            dat1 += struct.pack("<III", word_int(it), word_mz(mz), 0)
        idx1 += idx_row(off, len(peaks), float(sum(p[1] for p in peaks)), rt)
        vals = [50 + round(4000 * g), 20 + round(1500 * g)]
        off = len(dat2)
        for v in vals:
            dat2 += struct.pack("<I", (21 << 22) | v)
        idx2 += idx_row(off, 2, float(sum(vals)), rt)
    inf = func_record(0x12, 0x25, 1.0, [(100.0, 1000.0, 0.0)]) + func_record(0x29, 0x01, 1.0, [(q1, q3, 0.05) for q1, q3 in mrm])
    head = (
        "$$ Version: 01.00\r\n$$ Acquired Name: SYNT_001\r\n$$ Acquired Date: 30-Apr-2022\r\n$$ Acquired Time: 00:26:58\r\n"
        "$$ Instrument: XEVO-TQXS#SYN0001\r\n$$ Sample Description: synthetic sample\r\n$$ Bottle Number: 1:34\r\n$$ Cal Function 1: 0,1,T1\r\n"
    )
    for f, b in (("_FUNCTNS.INF", inf), ("_FUNC001.DAT", dat1), ("_FUNC001.IDX", idx1), ("_FUNC002.DAT", dat2), ("_FUNC002.IDX", idx2), ("_HEADER.TXT", head.encode("latin-1"))):
        (d / f).write_bytes(bytes(b))
    return d


FLAGS_CAL = (0.0005, 1.0001)


def write_flags(root: Path, name: str = "flags.raw", n: int = 20) -> Path:
    """The index marks set both ways (as `flags_folder` of crates/mzlab-lettori/tests/common_waters): function 1 continuum scans stored uncalibrated (mark 0x18,
    8-byte records, odd scans with bit 22 set above the 22-bit count), function 2 centroid scans the acquisition stored calibrated (mark 0x4C, 12-byte records);
    both have a Cal Function line, applied only to function 1."""
    d = root / name
    d.mkdir(parents=True, exist_ok=True)
    dat1, idx1, dat2, idx2 = bytearray(), bytearray(), bytearray(), bytearray()
    for k in range(n):
        rt = 0.5 + 2.0 * k / max(1, n - 1)
        peaks = [(150.1 + k, 1000 + 10 * k), (300.25, 5000), (450.5, 250 * (k + 1))]
        tic = float(sum(p[1] for p in peaks))
        flag = (1 << 22) if k % 2 else 0
        idx1 += struct.pack("<IIff", len(dat1), 0x18000000 | flag | 3, tic, rt) + bytes(6)
        idx2 += struct.pack("<IIff", len(dat2), 0x4C000000 | 3, tic, rt) + bytes(6)
        for mz, it in peaks:
            dat1 += struct.pack("<II", word_int(it), word_mz(mz))
            dat2 += struct.pack("<III", word_int(it), word_mz(mz), 0)
    inf = func_record(0x12, 0x25, 1.0, [(100.0, 1000.0, 0.0)]) + func_record(0x0D, 0x25, 1.0, [(100.0, 1000.0, 0.0)])
    a, b = FLAGS_CAL
    head = f"$$ Acquired Name: FLAGS_001\r\n$$ Cal Function 1: {a},{b},T1\r\n$$ Cal Function 2: {a},{b},T1\r\n"
    for f, x in (("_FUNCTNS.INF", inf), ("_FUNC001.DAT", dat1), ("_FUNC001.IDX", idx1), ("_FUNC002.DAT", dat2), ("_FUNC002.IDX", idx2), ("_HEADER.TXT", head.encode("latin-1"))):
        (d / f).write_bytes(bytes(x))
    return d


def write_lockmass(root: Path, name: str = "lock.raw", n: int = 6, lead: float = 0.0, product_of: float = 0.0) -> Path:
    """Function 1 continuum scans stored as measured (mark 0x18) and function 2, the lock spray reference (bit 7 of its subtype): leucine enkephalin sprayed 50 ppm high.
    Each reference scan is `lead` minutes before the sample scan of the same number.
    With `product_of`, function 1 is a product ion scan (MS2) of that mass."""
    d = root / name
    d.mkdir(parents=True, exist_ok=True)
    dat1, idx1, dat2, idx2 = bytearray(), bytearray(), bytearray(), bytearray()
    for k in range(n):
        rt = 0.5 + 2.0 * k / max(1, n - 1)
        idx1 += struct.pack("<IIff", len(dat1), 0x18000000 | 1, 900.0, rt) + bytes(6)
        dat1 += struct.pack("<II", word_int(900), word_mz(300.0 + k))
        idx2 += struct.pack("<IIff", len(dat2), 0x18000000 | 1, 4000.0, rt - lead) + bytes(6)
        dat2 += struct.pack("<II", word_int(4000), word_mz(556.2766 * (1 + 50e-6)))
    inf = func_record(0x12, 0x25, 1.0, [(100.0, 1000.0, 0.0)]) + func_record(0x12, 0xA5, 1.0, [(100.0, 1000.0, 0.0)])
    head = "$$ Acquired Name: LOCK_001\r\n$$ Cal Function 1: 0,1,T1\r\n$$ Cal Function 2: 0,1,T1\r\n"
    for f, x in (("_FUNCTNS.INF", inf), ("_FUNC001.DAT", dat1), ("_FUNC001.IDX", idx1), ("_FUNC002.DAT", dat2), ("_FUNC002.IDX", idx2), ("_HEADER.TXT", head.encode("latin-1"))):
        (d / f).write_bytes(bytes(x))
    if product_of:
        (d / "_extern.inf").write_bytes(f"Function Parameters - Function 1 - TOF MSMS FUNCTION\r\nSet Mass\t\t{product_of}\r\n".encode("latin-1"))
    return d


def write_temperature(root: Path, name: str = "warm.raw", n: int = 6, cal: bool = True) -> Path:
    """Function 1 continuum scans whose `.STS` asks for the temperature correction (tube 4 degrees above the calibration, 25 ppm per degree); every other scan does not ask. `cal` False: the header gives no calibration temperature."""
    d = root / name
    d.mkdir(parents=True, exist_ok=True)
    dat, idx = bytearray(), bytearray()
    columns = ((0x67, 0, 0, b"Use temp correction"), (0x68, 3, 1, b"Temperature correction"), (0x69, 3, 5, b"Temperature coefficient"))
    sts = bytearray(struct.pack("<HHHH", 32 + 48 * len(columns), 0, 9, len(columns)) + bytes(24))
    for code, kind, offset, label in columns:
        sts += struct.pack("<HHH", code, kind, offset) + label.ljust(42, b"\0")
    for k in range(n):
        rt = 0.5 + 2.0 * k / max(1, n - 1)
        idx += struct.pack("<IIff", len(dat), 0x18000000 | 1, 900.0, rt) + bytes(6)
        dat += struct.pack("<II", word_int(900), word_mz(300.0 + k))
        sts += struct.pack("<Bff", 1 - k % 2, 34.0, 25.0)
    head = "$$ Acquired Name: WARM_001\r\n$$ Cal Function 1: 0,1,T1\r\n" + ("$$ Cal Temperature: 30.0\r\n" if cal else "")
    inf = func_record(0x12, 0x25, 1.0, [(100.0, 1000.0, 0.0)])
    for f, x in (("_FUNCTNS.INF", inf), ("_FUNC001.DAT", dat), ("_FUNC001.IDX", idx), ("_FUNC001.STS", sts), ("_HEADER.TXT", head.encode("latin-1"))):
        (d / f).write_bytes(bytes(x))
    return d


def write_sir(root: Path, name: str = "sir.raw", n: int = 8) -> Path:
    """One SIR function (type 1): a channel of one mass, m/z 163, with 2-byte records (13-bit mantissa above a 3-bit power of 4)."""
    d = root / name
    d.mkdir(parents=True, exist_ok=True)
    dat, idx = bytearray(), bytearray()
    for k in range(n):
        idx += struct.pack("<IIff", len(dat), 0x08000000 | 1, float(100 + k), 0.5 + 0.25 * k) + bytes(6)
        dat += struct.pack("<H", (100 + k) << 3)
    for f, x in (("_FUNCTNS.INF", func_record(0x21, 0x09, 0.5, [(163.0, 0.1, 0.05)])), ("_FUNC001.DAT", dat), ("_FUNC001.IDX", idx)):
        (d / f).write_bytes(bytes(x))
    return d


def uv_record(nm: float, counts: int, power: int) -> bytes:
    """A 6-byte record: absorbance (i16) or ion count, then the wavelength or m/z as a 4-byte word with the power of 4 of the first number in its low nibble."""
    e = math.floor(math.log2(nm)) + 1
    return struct.pack("<hB", counts, e << 4 | power) + struct.pack("<I", round(nm / 2**e * 2**24))[:3]


def write_uv(root: Path, name: str = "uv.raw", scans: int = 4, uv_scans: int = 10) -> Path:
    """An MSe folder of a Q-TOF with a diode array (as `folder` of crates/mzlab-lettori/tests/waters_uv.rs): functions 1 and 2 low and high energy, 3 lock mass,
    4 the UV spectra (210-214 nm); one analog trace is the band at 212 nm in millionths of AU."""
    d = root / name
    d.mkdir(parents=True, exist_ok=True)
    files = {"_FUNCTNS.INF": b"".join(func_record(0x32, b, 0.3, [(100.0, 1200.0, 0.0)]) for b in (0x35, 0x35, 0xB5)) + func_record(0x0C, 0x24, 0.0, [(210.0, 214.0, 0.0)])}
    for f in (1, 2, 3):
        dat, idx = bytearray(), bytearray()
        for k in range(scans):
            idx += idx_row(len(dat), 2, 3000.0, 0.1 * (k + 1) + 0.01 * f)
            for mz, i in ((150.25 + f, 1000), (300.5, 2000)):
                dat += struct.pack("<II", word_int(i), word_mz(mz))
        files[f"_FUNC{f:03d}.DAT"], files[f"_FUNC{f:03d}.IDX"] = dat, idx
    dat, idx, trace = bytearray(), bytearray(), bytearray(128)
    for k in range(uv_scans):
        row = [(-120 - k, 0), (100 + k, 0), (200 + k, 0), (300 + k, 0), (3000 + k, 2)]
        idx += idx_row(len(dat), len(row), float(sum(c * 4**p for c, p in row)), 0.05 * k)
        dat += b"".join(uv_record(210.0 + j, c, p) for j, (c, p) in enumerate(row))
        trace += struct.pack("<ff", 0.05 * k, float(row[2][0]))
    files["_FUNC004.DAT"], files["_FUNC004.IDX"], files["_CHRO001.DAT"] = dat, idx, trace
    files["_CHROMS.INF"] = bytes(132) + b"(1) PDA Ch1 212nm@1.2nm\0$CC$,1000000.000000,3,0,1,AU".ljust(81, b"\0")
    files["_HEADER.TXT"] = ("$$ Acquired Name: UV_001\r\n$$ Instrument: XEVO-G2QTOF#SYN0002\r\n" + "".join(f"$$ Cal Function {f}: 0,1,T1\r\n" for f in (1, 2, 3))).encode()
    mode = "Function Parameters - Function {} - TOF PARENT FUNCTION\r\n"
    files["_extern.inf"] = "".join(mode.format(f) + "Polarity\t\t\tES-\r\n" for f in (1, 2, 3)).encode()
    for f, b in files.items():
        (d / f).write_bytes(bytes(b))
    return d


def write_continuum(root: Path, name: str = "continuum.raw", n: int = 12) -> Path:
    """Continuum product ion scans of a tandem quadrupole (as `folder` of crates/mzlab-lettori/tests/waters_six_bytes.rs): 6-byte records whose ion count is a number
    of 15 bits times a power of 4, with counts above 65535. The precursor (m/z 320.5) is in the function record, the calibration a polynomial of the m/z (`T0`)."""
    d = root / name
    d.mkdir(parents=True, exist_ok=True)
    dat, idx = bytearray(), bytearray()
    for k in range(n):
        peaks = [(150.5, 40 + k), (200.25, 32000), (200.5, 80000 + 4 * k), (300.75, 1280000)]
        idx += idx_row(len(dat), len(peaks), float(sum(p[1] for p in peaks)), 0.1 * (k + 1))
        for mz, count in peaks:
            power = 0
            while count > 0x7FFF:
                count, power = count >> 2, power + 1
            dat += uv_record(mz, count, power)
    head = "$$ Acquired Name: SCAN_001\r\n$$ Instrument: XEVO-TQS#SYN0003\r\n$$ Cal Function 1: 0.01,1.0007,T0\r\n"
    function = bytearray(func_record(0x06, 0x25, 1.0, [(50.0, 850.0, 0.0)]))
    function[0x18:0x1C] = struct.pack("<f", 320.5)
    for f, b in (("_FUNCTNS.INF", function), ("_FUNC001.DAT", dat), ("_FUNC001.IDX", idx), ("_HEADER.TXT", head.encode())):
        (d / f).write_bytes(bytes(b))
    return d


BINS, PUSHER_HZ = 60, 16000


def drift_points(k: int) -> list:
    """The points of frame `k` of `write_drift` as (channel, bin, counts): each peak of the scan over three bins, the last one of a peak in the first bin of the next."""
    out = []
    for j, y in enumerate((1000 + 10 * k, 5000, 250 * (k + 1))):
        b = 10 + 2 * j
        out += [(40000 + 70000 * j, b, y // 4), (40000 + 70000 * j, b + 1, y // 2), (40000 + 70000 * j, b + 2, y - y // 4 - y // 2)]
    return out


def packed(values, signed: bool) -> tuple:
    """(LZRW3 block of literals with the 16-bit differences inside each bin, their exceptions, bytes of exceptions per bin)."""
    near, far, wide = bytearray(), bytearray(), []
    for column in values:
        last, start = 0, len(far)
        for i, v in enumerate(column):
            d, last = v - last, v
            fits = -0x8000 <= d < 0x8000 if signed else 0 <= d < 0x10000
            near += struct.pack("<H", d & 0xFFFF if fits else 0)
            far += b"" if fits else struct.pack("<Ii", i, d)
        wide.append(len(far) - start)
    return literals(near), bytes(far), wide


def literals(b: bytes) -> bytes:
    return bytes(4) + b"".join(bytes(2) + bytes(b[i : i + 16]) for i in range(0, len(b), 16))


MOB_CAL = "* Coefficient: 300\r\n* Exponent: 0.5\r\n* RMS % CCS: 0.25\r\n* t0: 1\r\n* tc,OmegaC,m/z\r\n3,600,500.5\r\n8,900,900.25\r\n"


def write_drift(root: Path, name: str = "drift.raw", n: int = 6, version: int = 2, mob_cal: str = "") -> Path:
    """An ion-mobility folder (as `drift_folder` of crates/mzlab-lettori/tests/common_waters): function 1 has its frames over 60 drift bins of 0.0625 ms in `_func001.ind`
    and `_func001.cdt`, plain (version 0) or packed (version 2), and the same points summed over the bins in `_FUNC001.DAT`. `mob_cal` (`MOB_CAL`) is its CCS calibration."""
    d = root / name
    d.mkdir(parents=True, exist_ok=True)
    dat, idx, ind, cdt = bytearray(), bytearray(), bytearray(), bytearray()
    ind += bytes((2, 1, 2, 0x22) if version == 2 else (0, 1, 1, 0)) + struct.pack("<I", BINS) + bytes(28)
    for k in range(n):
        rt = 0.5 + 0.25 * k
        points = drift_points(k)
        counts = [sum(p[2] for p in points if p[0] == c) for c in sorted({p[0] for p in points})]
        idx += idx_row(len(dat), len(counts), float(sum(counts)), rt)
        for mz, y in zip((150.0 + k, 300.25, 450.5), counts):
            dat += struct.pack("<II", word_int(y), word_mz(mz))
        bins = [sorted(p for p in points if p[1] == b) for b in range(BINS)]
        channels, values = [[p[0] for p in b] for b in bins], [[p[2] for p in b] for b in bins]
        flags, wide = bytes(len(points)), []
        if version == 2:
            (a, far_a, wide_a), (c, far_c, wide_c) = packed(channels, False), packed(values, True)
            flags, wide = literals(flags), wide_a + wide_c
        else:
            a, c = (struct.pack(f"<{len(points)}I", *sum(v, [])) for v in (channels, values))
            far_a = far_c = b""
        ind += struct.pack(f"<{3 + len(wide)}I", len(a), len(c), len(flags), *wide) + struct.pack("<f", rt * 60) * BINS
        ind += struct.pack(f"<{BINS}I", *map(len, bins)) + bytes(4 * BINS)
        cdt += a + far_a + c + far_c + flags
    sts = struct.pack("<HHHH", 80, 0, 2, 1) + bytes(24) + struct.pack("<HHH", 0x4C, 1, 0) + b"Pusher Frequency".ljust(42, b"\0") + struct.pack("<h", PUSHER_HZ) * n
    head = "$$ Acquired Name: DRIFT_001\r\n$$ Instrument: SYNAPTG2#SYN0004\r\n$$ Cal Function 1: 0,1,T1\r\n"
    title = "Function Parameters - Function 1 - TOF PARENT FUNCTION\r\n[MOBILITY]\r\nMaintain Mobility Separation\t\t\tYES\r\nPolarity\t\t\tES+\r\n"
    files = {"_FUNCTNS.INF": func_record(0x12, 0x25, 1.0, [(100.0, 1000.0, 0.0)]), "_FUNC001.DAT": dat, "_FUNC001.IDX": idx, "_FUNC001.STS": sts}
    files |= {"_func001.ind": ind, "_func001.cdt": cdt, "_HEADER.TXT": head.encode(), "_extern.inf": title.encode()}
    files |= {"mob_cal.csv": mob_cal.encode()} if mob_cal else {}
    for f, b in files.items():
        (d / f).write_bytes(bytes(b))
    return d


if __name__ == "__main__":
    out = Path(sys.argv[1])
    print(write(out, *(sys.argv[2:3] or ["synt.raw"]), *(int(x) for x in sys.argv[3:4])))
