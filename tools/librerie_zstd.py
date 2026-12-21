"""Lossless transport for trusted v3 slim files. Publish only after a native round trip."""
import hashlib
import struct
import subprocess

BLOCK = 8 << 20
MAX_RECORD = 1 << 20
MAGIC = b"MZLT\x01\0\0\0"


def _zstd(data, *, unpack=False):
    """Publication only. Use the runner's Zstd executable without a Python extension."""
    flags = ["-d"] if unpack else ["-19", "--no-check", "--single-thread", f"--stream-size={len(data)}"]
    return subprocess.run(["zstd", "-q", "-c", *flags], input=data, stdout=subprocess.PIPE, check=True).stdout


def _records(data):
    """Expand deterministic inner blocks, transpose raw table records, preserve everything else."""
    if data[:6] != b"MZLB\x03\0" or len(data) < 36:
        raise ValueError("expected a slim library")
    sections, = struct.unpack_from("<I", data, 12)
    if not 0 < sections <= 64 or 36 + 32 * sections > len(data):
        raise ValueError("invalid section count")
    for i in range(sections):
        kind, start, size, directory = struct.unpack_from("<I4xQQI", data, 36 + 32 * i)
        if kind not in (1, 2, 3):
            continue
        if directory < 8 or directory > size or start + size > len(data):
            raise ValueError("invalid section")
        count, = struct.unpack_from("<I", data, start)
        if count * 40 + 8 != directory:
            raise ValueError("invalid chunk directory")
        for j in range(count):
            off, stored, raw, method = struct.unpack_from("<Q8xII8xB", data, start + 8 + j * 40)
            if off < directory or off + stored > size or method > 1:
                raise ValueError("invalid chunk")
            if not stored or not raw or max(raw, stored) > MAX_RECORD:
                continue
            if method == 1 or kind == 1:
                yield start + off, stored, raw, method


def _copy(data, start, end):
    for i in range(start, end, MAX_RECORD):
        chunk = data[i:min(end, i + MAX_RECORD)]
        yield 0, chunk, chunk


def _operations(data):
    pos = 0
    for start, stored, raw, method in sorted(_records(data)):
        if start < pos:
            raise ValueError("overlapping chunks")
        yield from _copy(data, pos, start)
        pos = start + stored
        chunk = data[start:pos]
        if method:
            body = _zstd(chunk, unpack=True)
            if len(body) != raw:
                raise ValueError("wrong chunk size")
            yield 1, body, chunk
        elif stored % 36 == 0:
            yield 36, b"".join(chunk[k::36] for k in range(36)), chunk
        else:
            yield 0, chunk, chunk
    yield from _copy(data, pos, len(data))


def _frame(recipe, original):
    payload = _zstd(bytes(recipe))
    return struct.pack("<III", len(payload), len(recipe), len(original)) + hashlib.sha256(original).digest() + payload


def encode(data):
    """Return a versioned transport. The catalog still identifies the original slim and full files."""
    if not 0 < len(data) <= 512 << 20:
        raise ValueError("unsupported slim size")
    result = bytearray(MAGIC + struct.pack("<I", len(data)) + hashlib.sha256(data).digest())
    recipe, original = bytearray(), bytearray()
    frames = ops = 0
    for op, body, chunk in _operations(data):
        if ops == 16384 or len(recipe) + 5 + len(body) > BLOCK or len(original) + len(chunk) > BLOCK:
            result.extend(_frame(recipe, original))
            frames += 1
            if frames >= 128:
                raise ValueError("too many frames")
            ops = 0
            recipe.clear()
            original.clear()
        ops += 1
        recipe.extend(struct.pack("<BI", op, len(body)))
        recipe.extend(body)
        original.extend(chunk)
    result.extend(_frame(recipe, original))
    return bytes(result)
