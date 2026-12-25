#!/usr/bin/env python3
"""The map of each format for `byte_use.py`: which field every byte of a file belongs to. A format with no map gives its members and the
streams of its containers, whole."""
import re
import struct
from collections.abc import Iterable
from pathlib import Path

import byte_use_thermo
import raw_layout_check
from byte_use_containers import ole_ranges
from byte_use_sqlite import SQLITE, sqlite_ranges

OLE = b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1"
THERMO = b"\x01\xA1F\0i\0n\0n\0i\0g\0a\0n\0"
Parts = dict[tuple[str, str], list[tuple[int, int, int]]]


def members(path: Path) -> tuple[list[str], list[bytes]]:
    """The names and the bytes of a dataset, in the order of the harness: a file (with its `.scan`), or every file of a run folder."""
    if path.is_dir():
        found = sorted((f"{path.name}/{p.relative_to(path)}", p) for p in path.rglob("*") if p.is_file())
    else:
        beside = [Path(f"{path}.{e}") for e in ("scan", "mtd")]
        found = [(path.name, path)] + [(p.name, p) for p in beside if p.is_file()]
    return [n for n, _ in found], [p.read_bytes() for _, p in found]


def format_of(path: Path, data: list[bytes]) -> str:
    if data[0].startswith(THERMO):
        return f"Thermo .raw v{struct.unpack_from('<I', data[0], 36)[0]}"
    return f"{path.suffix.lower() or path.name} folder" if path.is_dir() else path.suffix.lower()


def kind(name: str) -> str:
    """The name of a member or a stream without its numbers: the ones of ten samples or ten functions are asked about together."""
    return re.sub(r"\d+", "#", name)


def side_table(b: bytes) -> dict[str, list[tuple[int, int]]] | None:
    """The columns of a Waters `_FUNCnnn.STS` or `.EE`: a head of 32 bytes, 48 bytes for each column (type, offset, name), then the rows."""
    if len(b) < 32:
        return None
    start, _, row, n = struct.unpack_from("<4H", b)
    if not row or start != 32 + 48 * n or start > len(b):
        return None
    out = {"head": [(0, start)]}
    for i in range(n):
        code, at = struct.unpack_from("<HH", b, 34 + 48 * i)
        name = b[38 + 48 * i:80 + 48 * i].split(b"\0")[0].decode("latin-1").strip()
        size = {0: 1, 1: 2}.get(code, 4)
        out.setdefault(name or f"column {i + 1}", []).extend((r + at, size) for r in range(start, len(b) - row + 1, row))
    return out


def parts(path: Path, names: list[str], data: list[bytes]) -> tuple[Parts, set[tuple[str, str]]]:
    """The parts of a dataset, and those that are a field: the others are a whole member or stream, to be looked into byte by byte."""
    out: Parts = {}
    fields = set()

    def add(block: str, field: str, m: int, ranges: Iterable[tuple[int, int]], one: bool) -> None:
        out.setdefault((block, field), []).extend((m, a, n) for a, n in ranges)
        if one:
            fields.add((block, field))

    for m, b in enumerate(data):
        name = kind(names[m].split("/", 1)[-1] if path.is_dir() else names[m][len(path.stem):])
        if b.startswith(THERMO):
            try:
                found = byte_use_thermo.parts(b)
            except (raw_layout_check.LayoutError, ValueError, struct.error):
                add("no map of this layout", "bytes", m, [(0, len(b))], False)   # an old or a cut file: bytes at random
                continue
            for (block, field), ranges in found.items():
                add(block, field, m, ranges, True)
        elif b.startswith(OLE):
            for stream, a, n in ole_ranges(b):
                add(name, kind(stream), m, [(a, n)], False)
        elif b.startswith(SQLITE):
            for (table, column), ranges in sqlite_ranges(b).items():
                add(f"{name} {table}", column, m, ranges, True)
        elif name.lower().endswith((".sts", ".ee")) and (columns := side_table(b)):
            for column, ranges in columns.items():
                add(name, column, m, ranges, column != "head")
        elif b:
            add(name, "bytes", m, [(0, len(b))], False)
    return out, fields
