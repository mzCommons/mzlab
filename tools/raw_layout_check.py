#!/usr/bin/env python3
"""Walk every block of a Thermo .raw (versions 17 and 47 to 66) and check that each one starts where the one before ends (#5895).

Usage: python3 tools/raw_layout_check.py FILE.raw [FILE.raw ...] [--json]
It decodes no spectra (it only adds up the parts of each packet). It reads the chain an instrument writes after the data of each controller: run header, instrument strings, status-log fields
and records, error log, and for an MS run the method events, the trailer fields, the tune fields and values, the index, the scan events and the
trailer records. A vendor library stops at the first block that is out of place; mzLab's reader follows addresses and may not notice.
`mzlab-rawsynth` writes files that pass; instrument files pass too. One line per file; exit 0 when all are sound, 1 when one is not, 2 on usage.
"""
import json
import struct
import sys
import zlib
from pathlib import Path

VERSIONS = (47, 50, 57, 60, 62, 63, 64, 66)
# the LCQ files of Xcalibur 1.x: a container without controllers, events or trailers, and the bytes of an index row
FIRST, FIRST_ROW = 17, 288
# bytes that open a scan event, from the first version that writes so many
PREAMBLES = ((66, 136), (63, 128), (62, 120), (57, 80), (50, 40), (47, 32))
DEVICES = {0: "MS", 2: "analog", 3: "PDA", 4: "UV", 5: "other"}
PACKETS = {1, 14, 15, 18, 19, 20, 21, 24}
# records without a packet header: the bytes of what the index counts, peaks (1, 15) or segment records after the points (14, 24)
PLAIN = {1: 8, 15: 8, 14: 20, 24: 20}
# the event and the segment of a scan in a run whose method lists no events
NONE = 0xFFFF
CHECKED_BYTES = 10 << 20
# bytes of a log value by its type; ASCII (12) and UTF-16 (13) take their length from the field
VALUE_BYTES = {0: 0, 1: 1, 2: 1, 3: 1, 4: 1, 5: 1, 6: 2, 7: 2, 8: 4, 9: 4, 10: 4, 11: 8}


class LayoutError(Exception):
    """A block that is not where or what it should be."""


class Walker:
    """The bytes of one file and a position in them."""

    def __init__(self, data: bytes):
        self.data, self.at = data, 0
        self.version = 0

    def take(self, form: str) -> tuple:
        size = struct.calcsize("<" + form)
        if self.at < 0 or self.at + size > len(self.data):
            raise LayoutError(f"the file ends inside a block at byte {self.at}")
        out = struct.unpack_from("<" + form, self.data, self.at)
        self.at += size
        return out

    def count(self, what: str, most: int) -> int:
        at, (n,) = self.at, self.take("I")
        if n > most:
            raise LayoutError(f"{what}: count {n} at byte {at} is not possible")
        return n

    def skip(self, size: int) -> None:
        """Steps over `size` bytes from where the reading of `size` itself left off."""
        self.at += size

    def text(self) -> str:
        n = self.count("string", 100_000)
        return self.take(f"{2 * n}s")[0].decode("utf-16le", "replace")

    def expect(self, address: int, what: str) -> None:
        if address != self.at:
            raise LayoutError(f"{what} is at byte {address}, the block before ends at {self.at}")

    def fields(self, what: str) -> int:
        """A field block; the bytes of one record of it."""
        size = 0
        for _ in range(self.count(what, 50_000)):
            kind, length = self.take("II")
            if kind not in VALUE_BYTES and kind not in (12, 13):
                raise LayoutError(f"{what}: field type {kind} before byte {self.at}")
            self.text()
            size += VALUE_BYTES.get(kind, length * (2 if kind == 13 else 1))
        return size

    def event(self) -> int:
        """One scan event; its MS level."""
        v = self.version
        size = next(size for first, size in PREAMBLES if v >= first)
        preamble = self.take(f"{size}s")[0]
        self.skip(self.count("reactions of a scan event", 50) * (56 if v >= 66 else 32))
        self.skip(self.count("mass ranges of a scan event", 1000) * 16)
        self.skip(self.count("coefficients of a scan event", 50) * 8)
        self.skip(self.count("source voltages of a scan event", 1000) * 8)
        self.skip(self.count("source ranges of a scan event", 1000) * 16)
        if v >= 66:
            self.text()
        return preamble[6]


def file_info(w: Walker) -> list[tuple[int, int]]:
    """Header, sample row, method and file info up to the controllers: (device type, run-header address) of each."""
    magic, name = w.take("H18s")
    if magic != 0xA101 or name.decode("utf-16le", "replace") != "Finnigan\0":
        raise LayoutError("not a Thermo .raw file")
    w.at = 34
    kind, w.version = w.take("HI")
    if kind != 8:
        raise LayoutError(f"file type {kind} in the header, a raw file is 8")
    if w.version not in (*VERSIONS, FIRST):
        raise LayoutError(f"version {w.version} is not one this tool knows")
    if w.version == FIRST:
        return []
    v = w.version
    w.at = 1356 + 64
    for _ in range(16):
        w.text()
    w.take("I")
    for _ in range(15 if v >= 60 else 0):
        w.text()
    w.take("24s")
    w.text()
    start = w.at
    w.at = start + 28
    listed, controllers = w.take("II")
    if not 0 < controllers <= 64 or listed != controllers:
        raise LayoutError(f"file info counts {listed} and {controllers} controllers")
    out = []
    for i in range(controllers):
        w.at = start + (816 + 16 * i if v >= 64 else 36 + 12 * i)
        device, _, address = w.take("IIq" if v >= 64 else "III")
        if device not in DEVICES:
            raise LayoutError(f"controller {i + 1}: device type {device}")
        out.append((device, address))
    return out


def run_header(w: Walker, own: int, device: int) -> dict:
    """The counts and the addresses of a run header; the walker stops after it."""
    v, w.at = w.version, own
    _, _, first, last, status, errors, _, *old = w.take("12I")
    w.at = own + 592 + 16 + 13 * 520
    events_at, trailer_at, events, trailers, tunes, kind, _, itself = w.take("8I")
    w.take("II")
    h = {"scans": last - first + 1 if last else 0, "status": status, "errors": errors, "events": events, "trailers": trailers, "tunes": tunes}
    if v >= 64:
        index, data, status_at, errors_at, _, events_at, trailer_at, kind, _, itself = w.take("7qIIq")
        w.take("96s")
    else:
        index, data, status_at, errors_at, _ = old
    if itself != own:
        raise LayoutError(f"the run header at {own} says it is at {itself}")
    if kind != device:
        raise LayoutError(f"the run header is of device type {kind}, the file info says {device}")
    return h | {"index_at": index, "data_at": data, "status_at": status_at, "errors_at": errors_at, "events_at": events_at, "trailer_at": trailer_at}


def strings_and_logs(w: Walker, h: dict) -> str:
    """Instrument strings, status log, error log; the instrument name."""
    _, _, labels = w.take("3I")
    if labels > 100:
        raise LayoutError(f"{labels} channel labels")
    names = [w.text() for _ in range(labels + 8)]
    size = w.fields("status log")
    w.expect(h["status_at"], "the status log")
    w.at += h["status"] * (size + 4)
    w.expect(h["errors_at"], "the error log")
    w.take("I")
    for _ in range(h["errors"]):
        w.take("f")
        w.text()
    return names[labels]


def packet(data: bytes, at: int, size: int, scan: int) -> None:
    """The parts a packet announces (ranges, profile, peaks, labels, resolutions, noise) fill it."""
    if size < 40:
        raise LayoutError(f"scan {scan}: packet of {size} bytes")
    windows, profile, peaks, _, labels, resolutions, noise, other = struct.unpack_from("<8I", data, at)
    parts = 32 + 8 * windows + 4 * (profile + peaks + labels + resolutions + noise + other)
    if parts != size:
        raise LayoutError(f"scan {scan}: the parts of the packet are {parts} bytes, the index says {size}")


def ms_index(w: Walker, h: dict, own: int, method: list[int]) -> None:
    """Every packet lies between the data address and the run header, one after the other; every scan names an event of the method (`method`: how many
    each segment has) or none."""
    end = before = 0
    for i in range(h["scans"]):
        offset, trailer, event, segment, _, kind, size, *_ = w.take("IIHHIII6d")
        if w.version >= 64:
            (offset,) = w.take("q")
        if w.version >= 66:
            w.take("II")
        if (event, segment) != (NONE, NONE) and (segment >= len(method) or event >= method[segment]):
            raise LayoutError(f"scan {i + 1}: event {event} of segment {segment}, the method has {method} events a segment")
        kind &= 0xFFFF
        if kind not in PACKETS:
            raise LayoutError(f"scan {i + 1}: packet type {kind}")
        if kind in PLAIN:
            size *= 28 if kind == 24 and w.version >= 64 else PLAIN[kind]
        if offset < end or h["data_at"] + offset + size > own:
            raise LayoutError(f"scan {i + 1}: packet at {offset} of {size} bytes; the one before ends at {end}, the data at {own - h['data_at']}")
        end = offset + size
        if kind in (14, 24):
            # the first segment record says where the peaks of the scan are; a vendor library reads them there
            wide = kind == 24 and w.version >= 64
            (peaks_at,) = struct.unpack_from("<q" if wide else "<I", w.data, h["data_at"] + offset + (20 if wide else 0))
            if peaks_at > offset or (i and peaks_at <= before):
                raise LayoutError(f"scan {i + 1}: its first segment says the peaks are at {peaks_at}, the segments are at {offset}")
            before = peaks_at
        elif kind not in PLAIN:
            packet(w.data, h["data_at"] + offset, size, i + 1)
        if h["events"] and trailer >= h["events"]:
            raise LayoutError(f"scan {i + 1}: scan event {trailer} of {h['events']}")


def ms_run(w: Walker, h: dict, own: int) -> list[int]:
    """The blocks only an MS run has, from the method events to the trailer records; the MS level of each scan event."""
    method = []
    for _ in range(w.count("method segments", 1000)):
        method.append(w.count("events of a method segment", 100_000))
        for _ in range(method[-1]):
            w.event()
    trailer_size = w.fields("trailer")
    w.skip(w.fields("tune file") * h["tunes"])
    w.expect(h["index_at"], "the index")
    ms_index(w, h, own, method)
    w.expect(h["events_at"], "the scan events")
    if h["events"]:
        w.take("I")
    levels = [w.event() for _ in range(h["events"])]
    if h["events"]:
        w.expect(h["trailer_at"], "the trailer records")
    w.at = h["trailer_at"] + h["trailers"] * trailer_size
    if w.at > len(w.data):
        raise LayoutError(f"the trailer records end at {w.at}, the file at {len(w.data)}")
    return levels


def first_run(w: Walker) -> dict:
    """The one run of a version 17 file: the texts, then the scan records one after the other and an index row for each."""
    w.at = 1356
    _, _, first, last, _, _, _, index_at, data_at, status_at, _, _ = w.take("12I")
    w.at = 1356 + 592
    for _ in range(4):
        w.text()
    w.at += 64
    for _ in range(13):
        w.text()
    # the method flag and the date
    w.at += 20
    for _ in range(6):
        w.text()
    if w.at > data_at:
        raise LayoutError(f"the texts end at {w.at}, the data start at {data_at}")
    scans, end, levels = last - first + 1, 0, {}
    for k in range(scans):
        w.at = index_at + FIRST_ROW * k
        row = w.take(f"{FIRST_ROW}s")[0]
        flags, level, at, size = (struct.unpack_from("<I", row, i)[0] for i in (52, 84, 280, 284))
        if flags & 0x40:
            w.at = data_at + at
            start, _, _, _, points = w.take("IffdI")
            if start != end or start + points != at:
                raise LayoutError(f"scan {k + 1}: its points start at {start} and take {points} bytes, the record is at {at}")
        elif at != end:
            raise LayoutError(f"scan {k + 1}: its record is at {at}, the one before ends at {end}")
        end = at + size * PLAIN[14 if flags & 0x40 else 15]
        levels[level] = levels.get(level, 0) + 1
    w.at = data_at + end
    if w.at > index_at:
        raise LayoutError(f"the scan data end at {w.at}, the index starts at {index_at}")
    w.at = index_at + FIRST_ROW * scans
    w.expect(status_at, "the status log")
    return {"device": "MS", "name": [], "scans": scans, "levels": levels}


def check(data: bytes) -> dict:
    """What the file holds; raises `LayoutError` at the first block out of place."""
    w = Walker(data)
    listed = file_info(w)
    head = bytearray(data[:CHECKED_BYTES])
    stored = struct.unpack_from("<I", head, 148)[0]
    head[148:152] = bytes(4)
    unsigned = stored == 0 and w.version < 50  # versions 17 and 47 leave the field empty
    if not unsigned and zlib.adler32(bytes(head), 0) != stored:
        raise LayoutError("the checksum of the header is wrong (a cut or changed file)")
    controllers = [first_run(w)] if w.version == FIRST else []
    for device, own in listed:
        h = run_header(w, own, device)
        row = {"device": DEVICES[device], "name": strings_and_logs(w, h), "scans": h["scans"]}
        if device == 0:
            row["levels"] = ms_run(w, h, own)
        else:
            w.expect(h["index_at"], "the index")
        controllers.append(row)
    return {"version": w.version, "controllers": controllers}


def main(argv: list[str]) -> int:
    files = [a for a in argv if a != "--json"]
    if not files or any(f.startswith("-") for f in files):
        print(__doc__.strip(), file=sys.stderr)
        return 2
    rows, bad = [], 0
    for f in files:
        row: dict = {"file": Path(f).name}
        try:
            row |= {"ok": True} | check(Path(f).read_bytes())
        except (LayoutError, OSError) as e:
            row |= {"ok": False, "problem": str(e)}
            bad += 1
        rows.append(row)
        if "--json" not in argv:
            what = ", ".join(f"{c['device']} {c['scans']}" for c in row.get("controllers", []))
            print(f"{'ok ' if row['ok'] else 'BAD'} {row['file']}: {'v' + str(row['version']) + ', ' + what if row['ok'] else row['problem']}")
    if "--json" in argv:
        print(json.dumps(rows, indent=1))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
