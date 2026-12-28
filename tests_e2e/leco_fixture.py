"""Synthetic LECO input for the browser reader and mixed drop tests."""
import struct

MASSES, SPECTRA = 5, 30


def value(m, k):
    return 0 if m == 3 else (m + 1) * 10 + k


def peg():
    """Masses 50 to 54, 30 spectra at 10 a second from 60 s."""
    head = b"\0" * 28 + struct.pack("<Id32x2d6xH6x", SPECTRA, 60.0, 1.8, 17.0, 1) + b"CItrSegment" + struct.pack("<HddHHdd", 0x66, 0, SPECTRA / 10, 50, MASSES, 10, 1500)
    rows = b"".join(struct.pack("<H", value(m, k)) for m in range(MASSES) for k in range(SPECTRA))
    body = head + b"\0" * 4 + rows + b"\1" * (4 * SPECTRA)
    whole = len(body) + 40
    return b"Hs&S" + struct.pack("<6I", 1, 28, len(head), len(body), len(body) + 32, whole) + body[28:] + b"\0" * 32 + struct.pack("<d", 41000.25)
