"""The names of a Flow run (`table.match`) against standards whose identity is known.

    python3 tools/bench/flow_names.py RUN_DIR STANDARDS.csv [--ppm 10] [--rt 0.2] [--absent]

RUN_DIR holds `csv.csv`, `mat.json` and `lnk.json` of a group; STANDARDS.csv has the columns `name,mz,rt,inchikey`, one ion per standard. List only what can be
found: an ion seen in the raw file, with an MS2 of its own and a record in the library. The bench does not check this. Two entries are the same compound when
the first block of the InChIKey is equal (MS2 does not tell stereoisomers).

- **standards**: the DETECTED row of each standard (at its m/z, or named by another ion of the row with that m/z), a named one first, then the nearest in time: `top1`, `top5` (right, not first), `wrong`, `no_name`, `no_row`.
  `precision_top1` = top1 / standards with a name; `recall_top5` = (top1 + top5) / all.
- **rows**: every named row. `unlinked` = `features.ms2_link` of the same plan gives that row no MS2 of its own m/z: most of them took the spectrum of another ion in
  the isolation window (some are only late in time). `compounds` = different names.
- `--absent`: the library had none of the standards, so every name on a standard is false; the report then gives `false_names` = wrong / standards with a row."""
from __future__ import annotations

import argparse
import csv
import json
import sys
from pathlib import Path

TOP = 5


def skeleton(key: str | None) -> str:
    return (key or "")[:14]


def hits_by_row(hits: list[dict]) -> dict[str, list[str]]:
    """Row id -> skeletons (or names, for a record without InChIKey), best first, each compound once."""
    out: dict[str, list[str]] = {}
    for h in hits:
        mine = out.setdefault(str(h["query"]), [])
        one = skeleton(h.get("inchikey")) or h["name"]
        if one not in mine:
            mine.append(one)
    return out


def outcome(standard: dict, rows: list[dict], names: dict[str, list[str]], ppm: float, rt: float, ions: dict[str, list[float]]) -> str:
    def fits(r):
        return any(abs(mz / standard["mz"] - 1) <= ppm * 1e-6 for mz in (r["mz"], *ions.get(r["id"], [])))
    near = [r for r in rows if fits(r) and abs(r["rt"] - standard["rt"]) <= rt]
    if not near:
        return "no_row"
    row = min(near, key=lambda r: (r["id"] not in names, abs(r["rt"] - standard["rt"])))
    got = names.get(row["id"], [])
    if not got:
        return "no_name"
    right = skeleton(standard["inchikey"])
    return "top1" if got[0] == right else "top5" if right in got[:TOP] else "wrong"


def score(rows: list[dict], hits: list[dict], links: list[dict], standards: list[dict], ppm=10.0, rt=0.2, absent=False) -> dict:
    names, ions = hits_by_row(hits), {}
    for h in hits:
        if h.get("ion"):
            ions.setdefault(str(h["query"]), []).append(h["ion"]["mz"])
    each = {s["name"]: outcome(s, rows, names, ppm, rt, ions) for s in standards}
    n = {k: list(each.values()).count(k) for k in ("top1", "top5", "wrong", "no_name", "no_row")}
    named, with_row = n["top1"] + n["top5"] + n["wrong"], len(each) - n["no_row"]
    share = lambda a, b: round(a / b, 3) if b else None  # noqa: E731
    out = {"count": len(each), **n}
    if absent:
        out["false_names"] = share(named, with_row)
    else:
        out |= {"precision_top1": share(n["top1"], named), "recall_top5": share(n["top1"] + n["top5"], len(each))}
    linked = {str(x["row"]) for x in links}
    return {"format": "flow-names/1", "standards": out,
            "rows": {"table": len(rows), "named": len(names), "unlinked": len(set(names) - linked), "compounds": len({v[0] for v in names.values()})}, "each": each}


def read_rows(path: Path) -> list[dict]:
    """The rows with a DETECTED cell."""
    with path.open(encoding="utf-8", newline="") as f:
        return [{"id": r["id"], "mz": float(r["mz"]), "rt": float(r["rt"])} for r in csv.DictReader(f)
                if any(v == "DETECTED" for k, v in r.items() if k.endswith(":feature_state"))]


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("run", type=Path)
    ap.add_argument("standards", type=Path)
    ap.add_argument("--ppm", type=float, default=10.0)
    ap.add_argument("--rt", type=float, default=0.2)
    ap.add_argument("--absent", action="store_true")
    a = ap.parse_args(argv)
    with a.standards.open(encoding="utf-8", newline="") as f:
        standards = [{**r, "mz": float(r["mz"]), "rt": float(r["rt"])} for r in csv.DictReader(f)]
    doc = [json.loads((a.run / name).read_text(encoding="utf-8")) for name in ("mat.json", "lnk.json")]
    print(json.dumps(score(read_rows(a.run / "csv.csv"), doc[0]["hits"], doc[1]["links"], standards, a.ppm, a.rt, a.absent), indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
