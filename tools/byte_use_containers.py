#!/usr/bin/env python3
"""The bytes of each stream of an OLE2 container (`.wiff`, `.lcd`, `.qgd`, the method inside a Thermo `.raw`) for `byte_use.py`: (name, offset, length)."""
import struct

END = 0xFFFFFFFA


def ole_ranges(data: bytes) -> list[tuple[str, int, int]]:
    """Every sector of the container under the stream it belongs to; the tables of the container itself under `(container) ...`."""
    big, small = 1 << struct.unpack_from("<H", data, 30)[0], 1 << struct.unpack_from("<H", data, 32)[0]
    n_fat, dir_at, _, cutoff, mini_at, _, difat_at, n_difat = _head(data)
    at = lambda s: (s + 1) * big  # noqa: E731
    out = [("(container) header", 0, big)]
    fats = list(struct.unpack_from("<109I", data, 76))
    while difat_at < END and n_difat > 0 and at(difat_at) + big <= len(data):
        out.append(("(container) tables", at(difat_at), big))
        row = struct.unpack_from(f"<{big // 4}I", data, at(difat_at))
        fats += row[:-1]
        difat_at, n_difat = row[-1], n_difat - 1
    fat: list[int] = []
    for s in [f for f in fats if f < END][:n_fat]:
        if at(s) + big <= len(data):
            fat += struct.unpack_from(f"<{big // 4}I", data, at(s))
            out.append(("(container) tables", at(s), big))

    def chain(s: int, table: list[int]) -> list[int]:
        got, seen = [], set()
        while s < END and s < len(table) and s not in seen:
            seen.add(s)
            got.append(s)
            s = table[s]
        return got

    directory = chain(dir_at, fat)
    mini_table = chain(mini_at, fat)
    out += [("(container) directory", at(s), big) for s in directory] + [("(container) tables", at(s), big) for s in mini_table]
    entries = [e for s in directory for e in _entries(data[at(s):at(s) + big])]
    mini_fat = [x for s in mini_table for x in struct.unpack_from(f"<{big // 4}I", data, at(s))]
    root = next((e for e in entries if e[1] == 5), None)
    mini_sectors = chain(root[5], fat) if root else []
    for name, kind, path, first, size in _paths(entries):
        if kind != 2:
            continue
        if size < cutoff and root:
            for i, s in enumerate(chain(first, mini_fat)):
                where = s * small
                if where // big < len(mini_sectors):
                    base = at(mini_sectors[where // big]) + where % big
                    out += _cut(path, base, min(small, size - i * small), small)
        else:
            for i, s in enumerate(chain(first, fat)):
                out += _cut(path, at(s), min(big, size - i * big), big)
        del name
    return joined([(n, a, min(k, len(data) - a)) for n, a, k in out if a < len(data)])


def _head(data: bytes) -> tuple:
    n_fat, dir_at = struct.unpack_from("<II", data, 44)
    cutoff, mini_at, n_mini, difat_at, n_difat = struct.unpack_from("<5I", data, 56)
    return n_fat, dir_at, 0, cutoff, mini_at, n_mini, difat_at, n_difat


def _cut(name: str, at: int, used: int, whole: int) -> list[tuple[str, int, int]]:
    """The bytes of a sector a stream uses, and what is left of it."""
    used = max(0, used)
    return [(name, at, used)] * bool(used) + [("(container) unused end of a sector", at + used, whole - used)] * (used < whole)


def _entries(sector: bytes) -> list[tuple]:
    out = []
    for i in range(0, len(sector) - 127, 128):
        n, kind = struct.unpack_from("<HB", sector, i + 64)
        left, right, child = struct.unpack_from("<III", sector, i + 68)
        first, size = struct.unpack_from("<II", sector, i + 116)
        out.append((sector[i:i + max(0, n - 2)].decode("utf-16le", "replace"), kind, left, right, child, first, size))
    return out


def _paths(entries: list[tuple]) -> list[tuple]:
    """(name, kind, path, first sector, size) of every entry, walked from the root."""
    out, todo, seen = [], [(e[4], "") for e in entries[:1]], set()
    while todo:
        i, above = todo.pop()
        if i >= len(entries) or i in seen:
            continue
        seen.add(i)
        name, kind, left, right, child, first, size = entries[i]
        shown = "".join(c if c.isprintable() else f"\\{ord(c)}" for c in name)
        out.append((name, kind, above + shown, first, size))
        todo += [(left, above), (right, above)]
        if kind == 1:
            todo.append((child, above + shown + "/"))
    return out


def joined(ranges: list[tuple[str, int, int]]) -> list[tuple[str, int, int]]:
    """Touching ranges of the same name as one."""
    out: list[tuple[str, int, int]] = []
    for n, a, k in sorted(ranges, key=lambda r: r[1]):
        if out and out[-1][0] == n and out[-1][1] + out[-1][2] == a:
            out[-1] = (n, out[-1][1], out[-1][2] + k)
        else:
            out.append((n, a, k))
    return out
