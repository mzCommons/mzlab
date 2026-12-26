#!/usr/bin/env python3
"""The map of a Thermo .raw (versions 57 to 66) for `byte_use.py`: every byte with the block and the field it belongs to.

It walks the file as `raw_layout_check.py` does and names what it steps over. A field of a record that repeats (one per scan, one per peak) is one entry with a
range per record, so the question "is this field used" is asked once for all the scans. A byte with no name is a gap: nobody has described it.
"""
import struct

import raw_layout_check as layout
from byte_use_containers import ole_ranges

TEXTS_57 = ["text a", "text b", "sample id", "comment", "user label 1", "user label 2", "user label 3", "user label 4", "user label 5",
            "instrument method", "processing method", "file name", "path", "vial", "text c", "text d"]
PACKET_HEAD = ["windows", "profile size", "peak list size", "layout", "descriptor size", "resolution size", "noise size", "other size"]
INDEX = [("offset (32 bit)", 4), ("scan event number", 4), ("method event", 2), ("method segment", 2), ("scan number", 4), ("packet type", 2),
         ("packet type, high word", 2), ("packet size", 4), ("start time", 8), ("tic", 8), ("base peak intensity", 8), ("base peak m/z", 8), ("low m/z", 8),
         ("high m/z", 8)]
SDBL = 0x4C424453      # the mark of the pauses in the packet of an SRM scan
RUN_NUMBERS = ["unknown 1", "unknown 2", "first scan", "last scan", "status log records", "error log records", "unknown 3", "index (32 bit)", "data (32 bit)",
               "status log (32 bit)", "error log (32 bit)", "unknown 4"]


class Map(layout.Walker):
    """A walker that writes down what it reads: `parts[(block, field)]` holds the (offset, length) of each occurrence."""

    def __init__(self, data: bytes):
        super().__init__(data)
        self.parts: dict[tuple[str, str], list[tuple[int, int]]] = {}
        self.block = ""

    def mark(self, field: str, at: int, size: int, block: str = "") -> None:
        if size > 0:
            self.parts.setdefault((block or self.block, field), []).append((at, size))

    def named(self, field: str, form: str) -> tuple:
        at, out = self.at, self.take(form)
        self.mark(field, at, self.at - at)
        return out

    def over(self, field: str, size: int, step: int = 0) -> None:
        """Steps over `size` bytes under one name, or under one name per `step` bytes."""
        for i in range(0, size, step or max(size, 1)):
            n = min(step or size, size - i)
            self.mark(f"{field} +{i}" if step else field, self.at + i, n)
        self.at += size

    def string(self, field: str) -> str:
        at = self.at
        text = self.text()
        self.mark(field, at, self.at - at)
        return text

    def many(self, field: str, most: int) -> int:
        at, n = self.at, self.count(field, most)
        self.mark(field + " (count)", at, 4)
        return n

    def schema(self, what: str) -> list[tuple[str, int]]:
        """A field block: the label and the bytes of each field."""
        out, title = [], ""
        for _ in range(self.many("schema", 50_000)):
            at = self.at
            kind, length = self.take("II")
            label = self.text().strip().rstrip(":")
            self.mark("schema", at, self.at - at)
            size = layout.VALUE_BYTES.get(kind, length * (2 if kind == 13 else 1))
            title = title if size else label
            out.append((label or "(no label)", size))
        self.titles = what
        return out

    def records(self, fields: list[tuple[str, int]], n: int, head: str = "") -> None:
        for _ in range(n):
            if head:
                self.over(head, 4)
            for label, size in fields:
                self.mark(label, self.at, size)
                self.at += size

    def described_event(self) -> None:
        v = self.version
        self.over("preamble", 136 if v >= 66 else 128 if v >= 63 else 120 if v >= 62 else 80, 1)
        for _ in range(self.many("reactions", 50)):
            for name, size in [("precursor m/z", 8), ("isolation width", 8), ("energy", 8), ("flags", 4), ("unknown", 4)]:
                self.over("reaction " + name, size)
            if v >= 66:
                self.over("reaction tail", 24, 8)
        for name, most, size in [("mass range", 1000, 16), ("coefficient", 50, 8), ("source voltage", 1000, 8), ("source range", 1000, 16)]:
            for i in range(self.many(name, most)):
                self.over(f"coefficient {i}" if name == "coefficient" else name, size)
        if v >= 66:
            self.string("name")


def head(m: Map) -> list[tuple[int, int]]:
    """From the start to the embedded method; the controllers."""
    m.block = "file header"
    m.over("magic and signature", 20)
    m.over("unknown", 14, 4)
    m.named("file type", "H")
    (m.version,) = m.named("version", "I")
    for tag in ("created", "changed"):
        for name, size in [("time", 8), ("user", 50), ("user 2", 50), ("checksum", 4)]:
            m.over(f"{tag}: {name}", size)
    m.over("unknown after the tags", 64, 4)
    m.over("description", 1028)
    v = m.version
    m.block = "sequence row"
    for name, size in [("unknown 1", 4), ("row number", 4), ("sample type", 4), ("vial (short)", 12), ("injection volume", 8), ("sample weight", 8),
                       ("sample volume", 8), ("istd amount", 8), ("dilution factor", 8)]:
        m.over(name, size)
    for name in TEXTS_57:
        m.string(name)
    m.over("unknown long", 4)
    for i in range(15 if v >= 60 else 0):
        m.string(f"text {chr(ord('e') + i)}")
    m.block = "autosampler"
    m.over("numbers", 24, 4)
    m.string("text")
    m.block = "file info"
    start = m.at
    m.over("method present", 4)
    for name in ("year", "month", "week day", "day", "hour", "minute", "second", "millisecond"):
        m.over("date: " + name, 2)
    m.over("unknown", 8, 4)
    listed, n = m.take("II")
    m.mark("controllers", m.at - 8, 4)
    m.mark("controllers (again)", m.at - 4, 4)
    del listed
    out, wide = [], v >= 64
    table = start + (808 if wide else 36)
    if wide:
        m.over("area before the controllers", table - m.at)
        m.over("data address", 8)
    for _ in range(n):
        (device,) = m.named("controller type", "I")
        m.named("controller number", "I")
        (address,) = m.named("controller address", "q" if wide else "I")
        out.append((device, address))
    end = start + (28 + 8 + 12 + 760 + (1048 if v >= 66 else 1032) if wide else 804)
    m.over("area after the controllers", end - m.at)
    for i in range(5):
        m.string(f"user label title {i + 1}")
    m.string("computer")
    return out


def embedded_method(m: Map, end: int) -> None:
    """What lies between the file info and the first data: the instrument method, an OLE2 container after its size and name."""
    m.block = "embedded method"
    at = m.data.find(b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1", m.at, end)
    if at < 0:
        m.over("before the data", end - m.at)
        return
    m.over("size and names before the container", at - m.at)
    size = struct.unpack_from("<I", m.data, at - 4)[0]
    stop = min(at + size, end) if 512 < size else end
    for name, off, length in ole_ranges(m.data[at:stop]):
        m.mark(name, at + off, length)
    m.at = stop
    m.over("after the container", end - stop)


def run_header(m: Map, own: int, device: int, tag: str) -> dict:
    h = layout.run_header(m, own, device)
    end, wide = m.at, m.version >= 64
    m.block, m.at = f"{tag} run header", own
    for name in RUN_NUMBERS:
        m.over(name, 4)
    for name in ("highest intensity", "low m/z", "high m/z", "start time", "end time"):
        m.over(name, 8)
    m.over("unknown area", 56, 4)
    for i, size in enumerate((88, 40, 320)):
        m.over(f"tag {i + 1}", size)
    m.over("data unit area", 16)
    for i in range(13):
        m.over(f"file path {i + 1}", 520)
    for name in ("events (32 bit)", "trailer (32 bit)", "events", "trailers", "tune records", "device", "device number", "own address (32 bit)", "unknown 5", "unknown 6"):
        m.over(name, 4)
    if wide:
        for name in ("index", "data", "status log", "error log", "unknown address", "events", "trailer"):
            m.over(name + " address", 8)
        for name, size in (("device (again)", 4), ("device number (again)", 4), ("own address", 8)):
            m.over(name, size)
        m.over("area at the end", 96, 4)
    if m.at != end:
        raise layout.LayoutError(f"run header map ends at {m.at}, not at {end}")
    return h


def strings_and_logs(m: Map, h: dict, tag: str) -> None:
    m.block = f"{tag} instrument"
    m.over("numbers", 8, 4)
    (labels,) = m.named("channel labels", "I")
    for i in range(labels):
        m.string("channel label")
    for i in range(8):
        m.string(f"text {i + 1}")
    m.block = f"{tag} status log"
    m.records(m.schema("status log"), h["status"], "time")
    m.block = f"{tag} error log"
    m.over("records (count)", 4)
    for _ in range(h["errors"]):
        m.over("time", 4)
        m.string("text")


def ft_packet(m: Map, at: int, size: int, points: bool) -> None:
    """A packet of an ion trap or an Orbitrap: header, profile, peaks, their descriptors and resolutions, noise."""
    windows, profile, peaks, form, labels, resolutions, noise, other = struct.unpack_from("<8I", m.data, at)
    m.at = at
    for name in PACKET_HEAD:
        m.over("header: " + name, 4)
    m.over("header: mass ranges", 8 * windows)
    stop = m.at + 4 * profile
    if profile:
        for name, n in (("first value", 8), ("step", 8), ("chunks", 4), ("bins", 4)):
            m.over("profile: " + name, n)
        fudge = 4 if form & 0xFF else 0
        while points and m.at + 8 + fudge <= stop:
            bins = struct.unpack_from("<I", m.data, m.at + 4)[0]
            m.over("profile: first bin", 4)
            m.over("profile: bins of a chunk", 4)
            m.over("profile: shift of a chunk", fudge)
            m.over("profile: intensities", min(4 * bins, stop - m.at))
        m.over("profile: rest", stop - m.at)
    stop, wide = m.at + 4 * peaks, form & 0x10000
    for _ in range(windows if peaks else 0):
        n = struct.unpack_from("<I", m.data, m.at)[0]
        m.over("peaks: count", 4)
        step = 12 if wide else 8
        if points:
            for i in range(m.at, min(m.at + n * step, stop), step):
                m.mark("peaks: m/z", i, step - 4)
                m.mark("peaks: intensity", i + step - 4, 4)
            m.at = min(m.at + n * step, stop)
        else:
            m.over("peaks: all", min(n * step, stop - m.at))
    m.over("peaks: rest", stop - m.at)
    for i in range(labels if points else 0):
        m.mark("descriptors: position", m.at + 4 * i, 2)
        m.mark("descriptors: flags", m.at + 4 * i + 2, 1)
        m.mark("descriptors: charge", m.at + 4 * i + 3, 1)
    m.at = m.at + 4 * labels if points else m.at
    m.over("descriptors: all", 0 if points else 4 * labels)
    if resolutions:
        m.over("resolutions: first word", 4)
        m.over("resolutions: values", 4 * (resolutions - 1))
    for i in range(noise // 3 if points else 0):
        for k, name in enumerate(("m/z", "noise", "baseline")):
            m.mark("noise nodes: " + name, m.at + 12 * i + 4 * k, 4)
    m.at = m.at + 12 * (noise // 3) if points else m.at
    m.over("noise nodes: rest", 4 * (noise - 3 * (noise // 3)) if points else 4 * noise)
    # two layouts share the slot: one word for each peak and one record for each isotope envelope (Exploris, Astral, Tribrid), or the pauses of a scan
    # (`SDBL`: how many, then ms, Q1 and Q3 of each transition; what follows is memory left over). Any other keeps the old name.
    first = struct.unpack_from("<3I", m.data, m.at) if other >= 3 and m.at + 12 <= len(m.data) else (0, 0, 0)
    kind = "isotope envelopes of the instrument" if first[1] == 0x80000 else "pauses between the transitions" if first[2] == SDBL else "diagnostic words"
    m.over(kind, 4 * other)
    m.over("after the parts", at + size - m.at)


def index_and_data(m: Map, h: dict, own: int, tag: str, detail: int) -> None:
    """The index rows by column; the packets by part, the first `detail` scans down to each peak."""
    v, n = m.version, h["scans"]
    fields = INDEX + ([("offset", 8)] if v >= 64 else []) + ([("cycle number", 4), ("unknown", 4)] if v >= 66 else [])
    size = sum(s for _, s in fields)
    m.block, m.at = f"{tag} index", h["index_at"]
    m.records(fields, n)
    m.block, end = f"{tag} data", h["data_at"]
    after = m.at
    for i in range(n):
        row = h["index_at"] + i * size
        offset = struct.unpack_from("<q", m.data, row + 72)[0] if v >= 64 else struct.unpack_from("<I", m.data, row)[0]
        kind, length = struct.unpack_from("<HxxI", m.data, row + 16)
        at = h["data_at"] + offset
        if kind == 24:
            unit = 28 if v >= 64 else 20
            m.mark("flat peaks", end, at - end)
            for k in range(length):
                for w in range(0, unit, 4):
                    m.mark(f"flat segment +{w}", at + k * unit + w, 4)
            end = at + length * unit
            continue
        m.mark("between the packets", end, at - end)
        ft_packet(m, at, length, i < detail)
        end = at + length
    if n:
        # another detector may keep its samples here
        stop = min((a for a in h.get("others", []) if a >= end), default=own)
        m.mark("after the packets", end, min(stop, own) - end)
    m.at = after


def ms_run(m: Map, h: dict, own: int, detail: int) -> None:
    m.block = "MS method events"
    for _ in range(m.many("segments", 1000)):
        for _ in range(m.many("events", 100_000)):
            m.described_event()
    m.block = "MS trailer"
    trailer = m.schema("trailer")
    m.block = "MS tune data"
    m.records(m.schema("tune"), h["tunes"])
    index_and_data(m, h, own, "MS", detail)
    m.block, m.at = "MS scan events", h["events_at"]
    if h["events"]:
        m.over("count", 4)
        # events that share a preamble differ in their numbers only: the first ones answer for all
        for _ in range(h["events"]):
            m.described_event()
    m.block, m.at = "MS trailer", h["trailer_at"]
    m.records(trailer, h["trailers"])


def detector(m: Map, h: dict, own: int, tag: str, ends: list[int]) -> None:
    """The samples and the index of a detector that is not the mass spectrometer."""
    m.mark("samples", h["data_at"], own - h["data_at"], f"{tag} data") if h["scans"] and 0 < h["data_at"] < own else None
    end = min((e for e in ends if e >= m.at), default=len(m.data))
    row, left = 72 if m.version >= 64 else 64, end - m.at
    m.block = f"{tag} index"
    if h["scans"] and left == row * h["scans"]:
        names = [("offset (32 bit)", 4), ("scan number", 4), ("packet type", 4), ("size", 4), ("unknown", 8), ("rate", 8), ("time", 8), ("number 1", 8),
                 ("number 2", 8), ("number 3", 8)] + ([("offset", 8)] if row == 72 else [])
        m.records(names, h["scans"])
    else:
        m.over("rows of another size", left)


def parts(data: bytes, detail: int = 200) -> dict[tuple[str, str], list[tuple[int, int]]]:
    m = Map(data)
    listed = head(m)
    headers, tags, seen = [], [], {}
    after_head = m.at
    for device, own in listed:
        name = layout.DEVICES.get(device, "unknown")
        seen[name] = seen.get(name, 0) + 1
        tags.append(name if seen[name] == 1 else f"{name} {seen[name]}")
        headers.append(layout.run_header(m, own, device))
    starts = [h["data_at"] for h in headers if h["data_at"] >= after_head] + [own for _, own in listed]
    m.at = after_head
    embedded_method(m, min(starts))
    ends = [h["data_at"] for h in headers if h["data_at"]] + [own for _, own in listed] + [len(data)]
    for (device, own), h, tag in zip(listed, headers, tags):
        run_header(m, own, device, tag)
        strings_and_logs(m, h, tag)
        if device == 0:
            h["others"] = [o["data_at"] for o in headers if o is not h and o["data_at"]]
            ms_run(m, h, own, detail)
        else:
            detector(m, h, own, tag, ends)
    return m.parts
