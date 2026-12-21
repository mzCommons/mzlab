"""Small synthetic fixtures for the transport writer."""
import hashlib
import struct
import unittest
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from librerie_zstd import encode, _zstd  # noqa: E402


def slim():
    raw = bytes(range(108))
    # One three-row table chunk and an opaque suffix.
    data = bytearray(512 + 48 + len(raw) + 10)
    struct.pack_into('<4sHHII', data, 0, b'MZLB', 3, 3, 3, 1)
    struct.pack_into('<I4xQQI', data, 36, 1, 512, len(raw) + 48, 48)
    struct.pack_into('<I', data, 512, 1)
    struct.pack_into('<Q8xII8xB', data, 520, 48, len(raw), len(raw), 0)
    data[560:668] = raw
    return bytes(data)


class TransportTests(unittest.TestCase):
    @unittest.skipUnless(shutil.which("zstd"), "requires Zstandard")
    def test_exact_record_layout(self):
        data = slim()
        payload = encode(data)
        self.assertEqual(payload[:8], b'MZLT\x01\0\0\0')
        self.assertEqual(payload[12:44], hashlib.sha256(data).digest())
        compressed, expanded, size = struct.unpack_from('<III', payload, 44)
        self.assertEqual((compressed, size), (len(payload) - 88, len(data)))
        self.assertEqual(payload[56:88], hashlib.sha256(data).digest())
        recipe = _zstd(payload[88:], unpack=True)
        self.assertEqual(len(recipe), expanded)
        self.assertEqual(recipe[:5], struct.pack('<BI', 0, 560))
        self.assertEqual(recipe[565:570], struct.pack('<BI', 36, 108))
        self.assertEqual(recipe[570:576], bytes((0, 36, 72, 1, 37, 73)))
        self.assertEqual(encode(data), payload)

    def test_bad_directory(self):
        for offset in (0, 12, 44, 60, 512, 520, 536, 552):
            data = bytearray(slim())
            data[offset] ^= 128
            with self.assertRaises(ValueError, msg=str(offset)):
                encode(data)
