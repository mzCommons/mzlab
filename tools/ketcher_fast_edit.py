"""Makes an edit of a large molecule cheaper in the vendored Ketcher bundle, with the same drawing (DRAW-EDIT-SPEED).

    python3 tools/ketcher_fast_edit.py [--dry-run]

Two changes to assets/index-*.js, both idempotent:
  - an edited atom had every atom of its molecule redrawn, because the label of a stereo centre ("abs", "&1") can change with the others of its
    fragment. Only the atoms with a stereo label have such a text: the others are no longer redrawn,
  - Raphael's list of recently parsed paths was cleaned with `key != path`, where `path` is an array that is turned into text again at every key.
    The path is turned into text once.
Run after tools/ketcher_senza_monomeri.py, then tools/ketcher_npm.py for the digest. `tests/test_ketcher_fast_edit.py` checks the bundle.
"""
import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "mzlab" / "web" / "vendor" / "ketcher" / "assets"
W = r"[\w$]+"
# `(d===hn.IUPAC||d===hn.Classic)&&J.a.fragment===l&&U.markAtom(N,0)` of Operation.invalidateAtom
REDRAW = re.compile(rf"(\({W}==={W}\.IUPAC\|\|{W}==={W}\.Classic\)&&({W})\.a\.fragment==={W}&&)({W}\.markAtom\({W},0\))")
REDRAW_DONE = re.compile(rf"\.Classic\)&&({W})\.a\.fragment==={W}&&\1\.a\.stereoLabel&&{W}\.markAtom\({W},0\)")
# `function(H){var g=JU.ps=JU.ps||{};` of Raphael's `paths`
PATHS = re.compile(rf"(function\(({W})\)\{{)(var {W}=({W})\.ps=\4\.ps\|\|\{{\}};)")
PATHS_DONE = re.compile(rf"function\(({W})\)\{{\1=String\(\1\);var {W}=({W})\.ps=\2\.ps\|\|\{{\}};")


def patched(s: str) -> str:
    """The bundle text with both changes; ValueError when a place is not found exactly once."""
    for name, find, done, put in (
        ("stereo redraw", REDRAW, REDRAW_DONE, r"\1\2.a.stereoLabel&&\3"),
        ("path list", PATHS, PATHS_DONE, r"\1\2=String(\2);\3"),
    ):
        if len(done.findall(s)) == 1:
            continue
        s, n = find.subn(put, s)
        if n != 1:
            raise ValueError(f"{name}: found {n} times, expected 1")
    return s


def bundle() -> Path:
    cands = [p for p in ASSETS.glob("index-*.js") if p.stat().st_size > 1_000_000]
    if len(cands) != 1:
        sys.exit(f"expected one page bundle, found {len(cands)}")
    return cands[0]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--dry-run", action="store_true")
    a = ap.parse_args()
    path = bundle()
    before = path.read_bytes().decode("utf8")
    try:
        after = patched(before)
    except ValueError as e:
        print(e)
        return 1
    print(f"page bundle {len(before)} -> {len(after)} characters")
    if not a.dry_run and after != before:
        path.write_bytes(after.encode("utf8"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
