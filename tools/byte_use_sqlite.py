"""The places of the values of a SQLite database (`analysis.tdf` of a Bruker timsTOF): each column of each table, over all its rows. Format: https://www.sqlite.org/fileformat2.html."""

from __future__ import annotations

import re
import struct
from collections.abc import Iterator

SQLITE = b"SQLite format 3\0"
# bytes of the values of each serial type below 12
SIZES = [0, 1, 2, 3, 4, 6, 8, 8, 0, 0, 0, 0]
# the pages of a table, and those of one WITHOUT ROWID
LEAF, INTERIOR, INDEX_LEAF, INDEX_INTERIOR = 0x0D, 0x05, 0x0A, 0x02


def varint(b: bytes, at: int) -> tuple[int, int]:
    n = 0
    for i in range(8):
        n = n << 7 | b[at + i] & 0x7F
        if b[at + i] < 0x80:
            return n, at + i + 1
    return n << 8 | b[at + 8], at + 9


def records(b: bytes, root: int, size: int, usable: int) -> Iterator[list[tuple[int, int]]]:
    """For each row of the table at page `root` the place of each value, as (offset, length). The part of a long row that is in overflow pages is left out."""
    left, seen = [root], set()
    while left:
        page = left.pop()
        base = (page - 1) * size
        if page in seen or not 0 <= base < len(b):
            continue
        seen.add(page)
        head = base + (100 if page == 1 else 0)
        kind, cells = b[head], struct.unpack_from(">H", b, head + 3)[0]
        if kind in (INTERIOR, INDEX_INTERIOR):
            left += [struct.unpack_from(">I", b, base + p)[0] for p in struct.unpack_from(f">{cells}H", b, head + 12)]
            left.append(struct.unpack_from(">I", b, head + 8)[0])
        if kind not in (LEAF, INDEX_LEAF, INDEX_INTERIOR):
            continue
        for p in struct.unpack_from(f">{cells}H", b, head + (12 if kind == INDEX_INTERIOR else 8)):
            whole, at = varint(b, base + p + (4 if kind == INDEX_INTERIOR else 0))
            if kind == LEAF:
                _, at = varint(b, at)
            here, most = whole, usable - 35 if kind == LEAF else (usable - 12) * 64 // 255 - 23
            if whole > most:
                least = (usable - 12) * 32 // 255 - 23
                here = least + (whole - least) % (usable - 4)
                here = least if here > most else here
            length, k = varint(b, at)
            value, row = at + length, []
            while k < at + length:
                t, k = varint(b, k)
                n = SIZES[t] if t < 12 else (t - 12) // 2
                row.append((value, max(0, min(n, at + here - value))))
                value += n
            yield row


def columns(sql: str) -> list[str]:
    """The names of the columns in a `CREATE TABLE`."""
    inside = re.sub(r"--[^\n]*", "", sql[sql.index("(") + 1:sql.rindex(")")])
    parts, depth = [""], 0
    for c in inside:
        depth += (c == "(") - (c == ")")
        if c == "," and not depth:
            parts.append("")
        else:
            parts[-1] += c
    names = [p.split()[0].strip('"[]`') for p in parts if p.strip()]
    return [n for n in names if n.upper() not in ("PRIMARY", "FOREIGN", "UNIQUE", "CHECK", "CONSTRAINT")]


def sqlite_ranges(b: bytes) -> dict[tuple[str, str], list[tuple[int, int]]]:
    """(table, column) → the places of its values."""
    size = struct.unpack_from(">H", b, 16)[0]
    size = 65536 if size == 1 else size
    usable = size - b[20]
    out: dict[tuple[str, str], list[tuple[int, int]]] = {("(database)", "header"): [(0, 100)]}
    for row in records(b, 1, size, usable):
        kind, name, _, root, sql = (b[a:a + n] for a, n in row[:5])
        out.setdefault(("(database)", "schema"), []).extend(r for r in row if r[1])
        if kind != b"table" or not sql:
            continue
        names = columns(sql.decode("utf-8", "replace"))
        for values in records(b, int.from_bytes(root, "big"), size, usable):
            for i, r in enumerate(values):
                if r[1]:
                    column = names[i] if i < len(names) else f"column {i + 1}"
                    out.setdefault((name.decode("utf-8", "replace"), column), []).append(r)
    return out
