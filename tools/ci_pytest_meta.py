"""pytest plugin of the CI (`-p ci_pytest_meta` with PYTHONPATH=tools): with CI_PYTEST_MITA=a|b only the tests of that half run, so the `rest` shard of
test.yml is split in two parallel jobs. The files of tools/pytest_lenti.txt go to the halves by their measured seconds (slowest first, each to the lighter half);
every other file goes by a hash of its path. The files of DIVISI split their tests between the halves; the two halves cover every test exactly once.
CI_PYTEST_PARTE=K/N does the same with N parts (the Mac and Windows jobs of notte.yml, tools/ci_night_plan.py), and takes the seconds of tools/pytest_night.txt first."""
import os
import zlib
from pathlib import Path

LIST = Path(__file__).with_name("pytest_lenti.txt")
NIGHT = Path(__file__).with_name("pytest_night.txt")
SOLO_311 = Path(__file__).with_name("pytest_solo_311.txt")
# one file longer than a quarter of its half sets the floor of that half (xdist --dist loadfile keeps a file in one worker): the 8 families of
# test_lettori_parita are 8 cargo builds of mzlab-lettori-wasm, about 14 min on a cold cache
SPLIT_FILES = {"tests/test_lettori_parita.py"}


def leggi(text: str) -> list[tuple[str, float]]:
    """(file, seconds) of pytest_lenti.txt, slowest first; a line without seconds counts 0."""
    out = []
    for row in text.splitlines():
        p = row.split()
        if p:
            out.append((p[0], float(p[1]) if len(p) > 1 else 0.0))
    return out


def assign(lenti: list[tuple[str, float]], outside: frozenset = frozenset()) -> dict[str, str]:
    """Half of each slow file: slowest first, each to the half with fewer seconds so far (a DIVISI file weighs half on each side; `outside`: files the rest shard never runs)."""
    weight = {"a": 0.0, "b": 0.0}
    out = {}
    for f, s in sorted(lenti, key=lambda x: (-x[1], x[0])):
        if f in outside:
            continue
        if f in SPLIT_FILES:
            weight["a"] += s / 2
            weight["b"] += s / 2
            continue
        h = min("ab", key=lambda k: weight[k])
        out[f] = h
        weight[h] += s
    return out


def meta_di(file: str, assigned: dict[str, str]) -> str:
    """Half ('a' or 'b') that runs this test file (not a DIVISI one)."""
    return assigned.get(file) or "ab"[zlib.crc32(file.encode()) % 2]


def metà(items_nodeid: list[str], assigned: dict[str, str]) -> list[str]:
    """Half of each node id, in order: a DIVISI file alternates its tests by sorted node id, any other file goes whole."""
    per_file: dict[str, list[str]] = {}
    for n in items_nodeid:
        per_file.setdefault(n.split("::", 1)[0], []).append(n)
    place = {n: i for f, ns in per_file.items() if f in SPLIT_FILES for i, n in enumerate(sorted(ns))}
    return ["ab"[place[n] % 2] if n in place else meta_di(n.split("::", 1)[0], assigned) for n in items_nodeid]


def outside_rest() -> frozenset:
    """Whole files of tools/pytest_solo_311.txt: only the solo311 shard runs them."""
    return frozenset(r.strip() for r in SOLO_311.read_text(encoding="utf-8").splitlines() if r.strip() and "::" not in r)


def night_weights(slow: list[tuple[str, float]], measured: list[tuple[str, float]]) -> list[tuple[str, float]]:
    """The seconds of the night where they were measured, those of the pull requests for the other files."""
    return list({**dict(slow), **dict(measured)}.items())


def part_of(nodeids: list[str], slow: list[tuple[str, float]], n: int) -> list[int]:
    """Part (1..n) of each node id, in order, by the rules of the halves: slow files to the part with the least seconds so far, a SPLIT_FILES file one test
    per part in turn, any other file whole by a hash of its path. The whole suite: pytest_solo_311.txt is not left out (no other job of the night runs it)."""
    load, place = [0.0] * n, {}
    for f, s in sorted(slow, key=lambda x: (-x[1], x[0])):
        if f in SPLIT_FILES:
            load = [w + s / n for w in load]
            continue
        k = load.index(min(load))
        place[f], load[k] = k, load[k] + s
    split = sorted(x for x in nodeids if x.split("::", 1)[0] in SPLIT_FILES)
    turn = {x: i % n for i, x in enumerate(split)}
    return [1 + (turn[x] if x in turn else place.get(x.split("::", 1)[0], zlib.crc32(x.split("::", 1)[0].encode()) % n)) for x in nodeids]


def pytest_collection_modifyitems(config, items):
    mita, part = os.environ.get("CI_PYTEST_MITA"), os.environ.get("CI_PYTEST_PARTE")
    if not mita and not part:
        return
    slow, ids = leggi(LIST.read_text(encoding="utf-8")), [it.nodeid for it in items]
    if part:
        k, n = (int(x) for x in part.split("/"))
        if not 1 <= k <= n:
            raise ValueError(f"CI_PYTEST_PARTE wants K/N with 1 <= K <= N, not {part}")
        mita, halves = k, part_of(ids, night_weights(slow, leggi(NIGHT.read_text(encoding="utf-8"))), n)
    else:
        halves = metà(ids, assign(slow, outside_rest()))
    tenuti = [it for it, h in zip(items, halves) if h == mita]
    discarded = [it for it, h in zip(items, halves) if h != mita]
    items[:] = tenuti
    config.hook.pytest_deselected(items=discarded)
