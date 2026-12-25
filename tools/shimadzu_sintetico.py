"""Synthetic Shimadzu files (invented numbers, no laboratory data) for tests_e2e/e2e_shimadzu.py: an OLE2 container writer and a `.qgd` / `.lcd` (LCMS-2020) in the layout of
docs/agenti/shimadzu.md. `qgd(n)` and `lcd(n)` return (bytes, tic per scan)."""
import math
import struct

END, FREE, FATSECT = 0xFFFFFFFE, 0xFFFFFFFF, 0xFFFFFFFD


def ole(streams):
    """An OLE2 container of 512-byte sectors, every stream a regular chain (mini-stream cutoff 0); `streams` = [(path, bytes)], a path with `/` makes its storage."""
    ents = [dict(n="Root Entry", t=5, p=0, s=END, d=0, c=FREE, r=FREE)]
    data = []
    for path, b in streams:
        parts, par = path.split("/"), 0
        for i, n in enumerate(parts):
            last = i + 1 == len(parts)
            j = next((k for k in range(1, len(ents)) if ents[k]["p"] == par and ents[k]["n"] == n and ents[k]["t"] == (2 if last else 1)), None)
            if j is None:
                ents.append(dict(n=n, t=2 if last else 1, p=par, s=END, d=0, c=FREE, r=FREE))
                j = len(ents) - 1
                if last:
                    data.append(b)
            par = j
    prev = {}
    for j in range(1, len(ents)):
        p = ents[j]["p"]
        if p in prev:
            ents[prev[p]]["r"] = j
        else:
            ents[p]["c"] = j
        prev[p] = j
    nd = -(-len(ents) // 4)
    sec = lambda n: -(-n // 512)
    nf = 1
    while nf * 128 < nf + nd + sum(sec(len(b)) for b in data):
        nf += 1
    assert nf <= 109
    fat = [FREE] * (nf * 128)
    fat[:nf] = [FATSECT] * nf
    for i in range(nd):
        fat[nf + i] = nf + i + 1 if i + 1 < nd else END
    at, body, k = nf + nd, b"", 0
    for e in ents[1:]:
        if e["t"] != 2:
            continue
        b = data[k]; k += 1
        e["d"] = len(b)
        n = sec(len(b))
        if n:
            e["s"] = at
            for i in range(n):
                fat[at + i] = at + i + 1 if i + 1 < n else END
            body += b + b"\0" * (n * 512 - len(b)); at += n
    h = bytearray(512)
    h[:8] = bytes([0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1])
    struct.pack_into("<HHHHH", h, 0x18, 0x3E, 3, 0xFFFE, 9, 6)
    struct.pack_into("<IIIIII", h, 0x2C, nf, nf, 0, 0, END, 0)
    struct.pack_into("<II", h, 0x3C, END, 0)
    struct.pack_into("<II", h, 0x44, END, 0)
    for i in range(109):
        struct.pack_into("<I", h, 0x4C + 4 * i, i if i < nf else FREE)
    out = bytes(h) + struct.pack("<%dI" % len(fat), *fat)
    d = b""
    for e in ents:
        u = e["n"].encode("utf-16-le")
        r = bytearray(128); r[:len(u)] = u
        struct.pack_into("<HBB", r, 0x40, len(u) + 2, e["t"], 1)
        struct.pack_into("<III", r, 0x44, FREE, e["r"], e["c"])
        struct.pack_into("<II", r, 0x74, e["s"], e["d"])
        d += bytes(r)
    return out + d.ljust(nd * 512, b"\0") + body


def qgd(n=12):
    """`n` EI scans (m/z 50, 51, 55 and a fourth that moves), 2-byte intensities; times 1 s apart."""
    raw, off, tic = b"", [], []
    for i in range(n):
        off.append(len(raw))
        pts = [(1000, 100 + i), (1020, 7), (1100, 3000 + 10 * i), (1200 + i, 1)]
        r = bytearray(32); struct.pack_into("<HH", r, 20, 2, len(pts))
        raw += bytes(r) + b"".join(struct.pack("<HH", m, y) for m, y in pts)
        tic.append(sum(y for _, y in pts))
    return ole([("GCMS Raw Data/MS Raw Data", raw), ("GCMS Raw Data/Spectrum Index", struct.pack("<%dI" % n, *off)),
                ("GCMS Raw Data/Retention Time", struct.pack("<%dI" % n, *[1000 * i for i in range(n)])),
                ("GCMS Raw Data/TIC Data", struct.pack("<%dQ" % n, *tic))]), tic


def lcd(n=12):
    """`n` scans of an LCMS-2020 `.lcd`, event 0, 4-byte intensities."""
    raw, off, tic = b"", [], []
    for i in range(n):
        off.append(len(raw))
        pts = [(2000 + 100 * j, 10 * (j + 1) + i) for j in range(8)]
        r = bytearray(64); struct.pack_into("<H", r, 8, 0); struct.pack_into("<HH", r, 52, 4, len(pts))
        raw += bytes(r) + b"".join(struct.pack("<HI", m, y) for m, y in pts)
        tic.append(sum(y for _, y in pts))
    return ole([("Mass Raw Data/MS Raw Data", raw), ("Mass Raw Data/Spectrum Index", struct.pack("<%dI" % n, *off)),
                ("Mass Raw Data/Retention Time", struct.pack("<%dI" % n, *[1000 * i for i in range(n)])),
                ("Mass Raw Data/TIC Data", struct.pack("<%dQ" % n, *tic)), ("LSS Raw Data/x", b"\1\2\3")]), tic


def lcd_profiles(n=12):
    """`n` cycles of an LCMS-2020 `.lcd`: a centroid scan (event 1) and a profile scan (event 2, 1201 samples over m/z 100-220) of the same five ions, whose peaks agree. The Rust tests write the same layout (tests/common/shimadzu_profile.rs)."""
    ions = [(110.0, 900), (125.0, 20000), (150.5, 800), (180.0, 700), (205.0, 600)]
    pts = sorted([(2010 + 110 * k, 9) for k in range(20)] + [(round(m * 20), y) for m, y in ions])
    low = [100 + (j - 12) / 10 for j in range(12 + 1201 + 14)]
    prof = [int(sum(y * math.exp(-((x - m) / 0.3) ** 2) for m, y in ions)) for x in low]
    raw, off, tic = [], [], []
    at = 0
    for i in range(2 * n):
        r = bytearray(64); r[0:4] = struct.pack("<I", i)
        if i % 2:
            r[8], r[44] = 1, 0x51; struct.pack_into("<I", r, 60, len(prof))
            b = bytes(r) + struct.pack("<%dH" % len(prof), *prof); tic.append(sum(prof) * 2 // 3)
        else:
            r[44] = 0x41; struct.pack_into("<HH", r, 52, 3, len(pts))
            b = bytes(r) + b"".join(struct.pack("<H", m) + struct.pack("<I", y)[:3] for m, y in pts); tic.append(sum(y for _, y in pts))
        off.append(at); at += len(b); raw.append(b)
    status = bytearray(64); struct.pack_into("<HHH", status, 12, 2, 100, 220)
    g = "Mass Raw Data/"
    return ole([(g + "MS Raw Data", b"".join(raw)), (g + "Spectrum Index", struct.pack("<%dI" % len(off), *off)),
                (g + "Retention Time", struct.pack("<%dI" % len(off), *[300 * i for i in range(len(off))])),
                (g + "TIC Data", struct.pack("<%dQ" % len(tic), *tic)), (g + "Status", bytes(status))])


def pda():
    """A container with only the UV part: recognised and refused."""
    return ole([("LSS Raw Data/x", b"\1\2\3")])


def _varint(v):
    b = b""
    while v > 127:
        b += bytes([v & 127 | 128]); v >>= 7
    return b + bytes([v])


def _msg(*fields):
    """A message in the wire format of protocol buffers: (field, int or bytes)."""
    return b"".join(_varint(f << 3) + _varint(v) if isinstance(v, int) else _varint(f << 3 | 2) + _varint(len(v)) + v for f, v in fields)


def qtof(n=12):
    """`n` survey scans of a Q-TOF `.lcd` (m/z 100-400, two peaks), centroids and profiles, positive; sqrt(m/z) = raw time / 10^13. Returns the sum of the profile intensities (counts x 100 / 50) of each scan. The Rust tests write the same layout (tests/common/shimadzu_qtof.rs)."""
    slope, width, block = 1e-13, 1 << 32, 512
    def at(mz): return round(mz ** 0.5 / slope / width)
    first, last = at(100), at(400)
    b0, b1 = first // block, last // block + 1
    def head(i, profile, size, w):
        h = bytearray(64)
        struct.pack_into("<I", h, 0, i + 1); struct.pack_into("<II", h, 0x14, i, size)
        struct.pack_into("<HHHHI", h, 0x1C, 1, 1, 0, profile, w); struct.pack_into("<IIII", h, 0x28, first, last, b0, b1)
        return bytes(h)
    p, c, pi, ci, sums, tic = b"", b"", b"", b"", b"", []
    for i in range(n):
        peaks = [(at(150) + i, (20, 1000 + i, 40)), (at(220) + i, (40, 2000 + i, 80))]
        pi += struct.pack("<Q12xI", len(p), 1); ci += struct.pack("<Q12xI", len(c), 1)
        words, bin_ = [], b0 * block
        for start, ys in peaks + [(b1 * block, ())]:
            while bin_ < start:
                k = min(start - bin_, 256); words.append(0x800000 | k - 1); bin_ += k
            if ys: words += [2, *ys]; bin_ += 3
        data = bytes(16 + -(-2 * (b1 - b0) // 16) * 16) + b"".join(struct.pack("<I", w)[:3] for w in words)
        p += head(i, 1, len(data), 3) + data
        data = b"".join(struct.pack("<Q", (s + 1) * width) for s, _ in peaks) + b"".join(struct.pack("<I", y[1]) for _, y in peaks)
        c += head(i, 0, len(data), 4) + data
        sums += struct.pack("<Q", sum(sum(y) for _, y in peaks)); tic.append(2 * sum(sum(y) for _, y in peaks))
    event = _msg((10, 71), (20, 1), (30, 1), (80, 100 * 10**9), (90, 400 * 10**9), (140, 50))
    table = _msg(*[(20, _msg((10, mz * 10**9), (20, round(mz ** 0.5 / slope)))) for mz in (100, 225, 400)])
    return ole([("QTFL RawData/Profile Data", p), ("QTFL RawData/Profile Index", pi), ("QTFL RawData/Profile TIC", sums), ("QTFL RawData/Centroid Data", c), ("QTFL RawData/Centroid Index", ci),
                ("QTFL RawData/Retention Time", b"".join(struct.pack("<I8x", 1000 * i) for i in range(n))),
                ("QTFL RawData/Mass Parameters", bytes(64) + _msg((80, _msg((10, _msg((10, 71), (20, 1))))), (120, _msg((10, event))))),
                ("LCMSQTOF Tuning/TOF Calibration Table", _msg((10, table), (10, table), (10, table)))]), tic


def ittof(n=12):
    """`n` survey scans of an LCMS-IT-TOF `.lcd` (two peaks), profiles, positive; sqrt(m/z) = 0.1 + sample / 1000. Returns the total of each scan. The Rust tests write the same layout (tests/common/shimadzu_ittof.rs)."""
    start, samples = 9000, 20000
    raw, index, tic = b"", b"", []
    for i in range(n):
        ys = [(10 + i, 50 + i, 20), (30, 200 + 5 * i, 40)]
        words = [3000, 0x8003, *ys[0], 4997, 0x8003, *ys[1], samples - 8003, 0x8000]
        total = 128 * sum(map(sum, ys)); tic.append(total)
        h = bytearray(256)
        struct.pack_into("<IIII", h, 0, i, i, 1000 * i, 1000 * i); struct.pack_into("<HHHH", h, 16, 0, 0, 0, 1)
        struct.pack_into("<II", h, 144, samples, start); struct.pack_into("<H", h, 154, 128); struct.pack_into("<IQ", h, 164, len(words), total)
        index += struct.pack("<IIIi", len(raw), 0, i, -1); raw += bytes(h) + struct.pack("<%dH" % len(words), *words)
    masses = (150, 300, 450, 600, 750)
    tuning = bytearray(8000); struct.pack_into("<5I", tuning, 3022, *[m * 10**5 for m in masses])
    struct.pack_into("<5d", tuning, 3022 + 128, *[(m ** 0.5 - 0.1) * 1000 for m in masses])
    return ole([("Mass Raw Data/MS Raw Data", b""), ("TTFL Tuning/Tuning Result 01", bytes(tuning)), ("TTFL Raw Data/Data Index", index), ("TTFL Raw Data/MS Raw Data", raw)]), tic
