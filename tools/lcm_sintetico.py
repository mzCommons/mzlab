"""Synthetic Shimadzu LabSolutions methods (`.lcm`, an OLE2 container) for the tests; invented numbers and names, no laboratory data.
Only the bytes the reader uses, in the layout of the format (docs/agenti/method-shimadzu.md).
  python3 tools/lcm_sintetico.py OUT_DIR   writes mrm.lcm, product.lcm, cut.lcm, q3scan.lcm, single.lcm, other.lcm"""
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from shimadzu_sintetico import ole  # noqa: E402

STORAGE = "GUMM_Information/ShimadzuLCMS3030.1/GUM.METHOD"


def block(size: int, fields, version: int = 11) -> bytes:
    """A block of `size` bytes that starts with its length and version; `fields`: (offset, struct format, value)."""
    b = bytearray(size)
    struct.pack_into("<IH", b, 0, size, version)
    for at, fmt, value in fields:
        struct.pack_into("<" + fmt, b, at, value)
    return bytes(b)


def transition(q1: float, q3: float, dwell_ms: float, ce: int) -> bytes:
    return block(110, [(6, "I", round(q1 * 1e4)), (10, "I", round(q3 * 1e4)), (14, "I", 30), (18, "I", round(dwell_ms * 10)), (98, "i", ce)])


def event(n: int, name: str, minutes, rows, kind: int = 15, negative: bool = False, mz=(100, 1000, 100, 1000), settings: int = 194) -> bytes:
    """One event; `rows`: (Q1, Q3, dwell in ms, collision energy in mV with the sign of the file); `mz`: Q1 from and to, Q3 from and to."""
    head = [(6, "H", n), (8, "I", n), (12, "127s", name.encode("utf-8")), (140, "I", round(minutes[0] * 6e4)), (144, "I", round(minutes[1] * 6e4)),
            (148, "H", kind), (150, "H", int(negative))]
    ranges = [(settings - 100 + 4 * i, "I", round(v * 1e4)) for i, v in enumerate(mz)]
    return b"".join([block(156, head), block(settings, ranges), block(16, []), block(16, []), block(18, []), block(108, []),
                     *(transition(*r) for r in rows), block(16, []), block(16, [])])


def mass(events, stated=None) -> bytes:
    """The spectrometer part: its header, the events, without the last 20 bytes (the last event has one closing block, and that one is cut)."""
    head = bytearray(260)
    head[:18] = b"CTLM3030Parameters"
    struct.pack_into("<II", head, 64, 4, 256)
    struct.pack_into("<H", head, 254, len(events) if stated is None else stated)
    struct.pack_into("<I", head, 256, 1)
    return bytes(head) + b"".join(events)[:-20]


def lcm(part: bytes, path: str = STORAGE, keep=None) -> bytes:
    """The container; `keep`: how many bytes of the part are written although all are stated."""
    xml = f'<GUD Type="SystemParameter"><SN>ShimadzuLCMS3030</SN><UP Name="LCMS" UI="1" LI="1"><UPD ID="Mass"><Val>{len(part)}\t1\t{part[:keep].hex().upper()}</Val><Type>8209</Type></UPD></UP></GUD>'
    return ole([("GUMM_Information/ShimadzuLC.1/GUC.1.METHOD", b"<GUD></GUD>"), (path, xml.encode("utf-16-le"))])


def methods() -> dict[str, bytes]:
    a = event(1, "Alfa", (0, 6), [(301.2, 111.1, 25, -18000), (301.2, 93.4, 25, -26999)])
    b = event(2, "Beta", (4.5, 12), [(255.3, 137.6, 100, 22000)], negative=True, settings=186)
    p = event(1, "Gamma", (0, 60), [(402.5, 402.5, 100, -24000)], kind=14, mz=(402.5, 402.5, 60, 410))
    mrm = mass([a, b])
    return {
        "mrm.lcm": lcm(mrm),
        "product.lcm": lcm(mass([p])),
        "cut.lcm": lcm(mrm, keep=600),
        "q3scan.lcm": lcm(mass([event(1, "", (0, 9), [], kind=3)])),
        "single.lcm": lcm(b"", path="GUMM_Information/ShimadzuLCMS2020.1/GUC.1.METHOD"),
        "other.lcm": ole([("Contents", b"text")]),
    }


def write(folder) -> Path:
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    for name, data in methods().items():
        (folder / name).write_bytes(data)
    return folder


if __name__ == "__main__":
    write(sys.argv[1])
