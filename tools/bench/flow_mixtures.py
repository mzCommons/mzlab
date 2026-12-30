"""How far the names and formulas of a Flow run can be trusted on real mixtures of standards of known composition, in DDA and in DIA (#8891).

    python3 tools/bench/flow_mixtures.py STANDARDS.csv LIBRARY.msp OUT --dda FOLDER --run NAME=FOLDER... [--windows MZ,MZ] [--negative] [--cli PATH]

STANDARDS.csv has `mix,name,formula,inchikey`. The files of FOLDER (`--dda`) hold one mixture each, called `PestMixN_...`, and blanks: they give the retention time
of each standard, so no time of the authors is needed. A CSV with an `rt` column (minutes, from the authors) serves a series whose mixtures are not published, such
as MetaboLights MTBLS14343 (Agilent 6546, both polarities, CC0): the time counts only when the ion is seen there, 5 times above the blanks; standards of one formula
within 0.4 min are the isomers. `--negative` reads [M-H]- in place of [M+H]+. `--run` adds series where the mixtures are together. The public series is MetaboLights MTBLS1108 (SCIEX
TripleTOF 6600, positive; its terms do not allow a copy here). OUT/report.json is `flow-mixtures/1`; each series runs with the preset as it is.
- **time**: the highest apex of [M+H]+ in the file of its mixture, at least 10 times the median point and 5 times the blanks and the other mixtures. Standards of one
  formula in the series have no time of their own: they are counted apart (`isomers`), and the name is right when it is one of them. Another series can elute a little
  off: its own time is that of the highest apex of the ion within 0.4 min of the first.
- **counted**: a standard with a time, seen in the series within 0.2 min, with an MS2 of that ion in the library; in DDA also with an MS2 of its own (else `no_ms2`).
- **names**: `top1`, `top5`, `wrong`, `no_name`, `no_row` as in `flow_names.py`; `both` = the same count on the standards counted in every series, `crowded` = those
  with another standard within 0.1 min in the same isolation window (`--windows`, m/z limits).
- **absent**: the same run with a library that has none of the standards of STANDARDS.csv, so every name is false; `sure` = level 1 or 2, `isomer` = same formula.
- **other**: rows named as a standard of the mixtures that are not in the sample. **formulas**: place of the right one by MS1 alone and with MS2."""
from __future__ import annotations

import argparse
import csv
import json
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

import numpy as np

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
    __package__ = "tools.bench"
from . import run_flow  # noqa: E402
from .dilution_quality import ELECTRON, MASS, _run, _xic, height_at, read_points  # noqa: E402
from .flow_identity import SURE, candidates, read_rows, with_formulas  # noqa: E402
from .flow_names import TOP, hits_by_row, outcome, skeleton  # noqa: E402

FORMAT, PPM, RT, SHIFT, CROWD = "flow-mixtures/1", 25.0, 0.2, 0.4, 0.1
ALL = {**MASS, "P": 30.97376200, "S": 31.97207117, "F": 18.99840316, "Cl": 34.96885268, "Br": 78.9183376, "I": 126.9044719, "Si": 27.97692653}
OVER, OTHERS, SCANS = 10, 5, 5
MIX = re.compile(r"PestMix(\d)_1ng")


def records(path: Path):
    """The text of each record of an MSP and its fields, in lower case."""
    for text in re.split(r"\r?\n\r?\n", path.read_text(encoding="utf-8")):
        if text.strip():
            yield text, {k.strip().lower(): v.strip() for k, _, v in (x.partition(":") for x in text.splitlines()) if v}


def split_library(path: Path, standards: list[dict], without: Path, adduct: str = "[M+H]+") -> set[str]:
    """Writes the library without the standards; answers the standards that have an MS2 of `adduct` in it."""
    keys, formulas, seen = {skeleton(s["inchikey"]) for s in standards}, {s["formula"] for s in standards}, set()
    with without.open("w", encoding="utf-8") as f:
        for text, r in records(path):
            key = skeleton(r.get("inchikey"))
            if key in keys:
                if r.get("precursor_type") == adduct and r.get("spectrum_type", "MS2") == "MS2":
                    seen.add(key)
            elif key or r.get("formula") not in formulas:
                f.write(text.strip() + "\n\n")
    return seen


def ion_mz(formula: str, negative: bool = False) -> float:
    """m/z of [M+H]+, or of [M-H]-."""
    proton = MASS["H"] - ELECTRON
    return sum(ALL[e] * int(n or 1) for e, n in re.findall(r"([A-Z][a-z]?)(\d*)", formula)) + (-proton if negative else proton)


def apex(f: dict, mz: float, rt: float | None = None, reach: float = RT):
    """(RT, height) of the highest peak of an ion, or None when it is not clearly seen."""
    y = _xic(f, mz, PPM)
    if rt is not None:
        y = np.where(np.abs(f["rt"] - rt) <= reach, y, 0)
    k = int(np.argmax(y))
    lo, hi = _run(y, k)
    return (float(f["rt"][k]), float(y[k])) if y[k] >= OVER * f["median"] and hi - lo + 1 >= SCANS else None


def given(standards: list[dict], files: dict[str, dict], negative: bool) -> list[dict]:
    """The standards with the time of the authors, kept when the ion is seen there in a file and 5 times lower in every blank."""
    blanks = [f for n, f in files.items() if n.startswith("Blank")]
    out = []
    for s in standards:
        mz, rt = ion_mz(s["formula"], negative), float(s["rt"])
        got = max((a for n, f in files.items() if not n.startswith("Blank") and (a := apex(f, mz, rt))), key=lambda a: a[1], default=None)
        if got and any(height_at(f, mz, got[0], PPM) * OTHERS > got[1] for f in blanks):
            got = None
        twins = any(o["inchikey"][:14] != s["inchikey"][:14] and o["formula"] == s["formula"] and abs(float(o["rt"]) - rt) <= SHIFT for o in standards)
        out.append({**s, "mz": mz, "rt": got and got[0], "isomers": twins})
    return out


def times(standards: list[dict], files: dict[str, dict]) -> list[dict]:
    """The standards of the mixtures of the series, each with `mz` and `rt` (None = none of its own)."""
    mine = {m[1]: f for n, f in files.items() if (m := MIX.search(n))}
    here = [s for s in standards if s["mix"] in mine]
    many = Counter(s["formula"] for s in {skeleton(s["inchikey"]): s for s in here}.values())
    out = []
    for s in here:
        mz = ion_mz(s["formula"])
        got = apex(mine[s["mix"]], mz) if many[s["formula"]] == 1 else None
        if got and any(height_at(f, mz, got[0], PPM) * OTHERS > got[1] for f in files.values() if f is not mine[s["mix"]]):
            got = None
        out.append({**s, "mz": mz, "rt": got and got[0], "isomers": many[s["formula"]] > 1})
    return out


def shifted(timed: list[dict], points: list[dict]) -> list[dict]:
    """The standards with the time each has in another series; one that is not seen there keeps the first."""
    out = []
    for s in timed:
        seen = [a for f in points if (a := apex(f, s["mz"], s["rt"], SHIFT))] if s["rt"] is not None else []
        out.append({**s, "rt": max(seen, key=lambda a: a[1])[0] if seen else s["rt"]})
    return out


def centroids(run: Path, folder: Path) -> list[Path]:
    """The centroid files a run wrote; a series that is already centroid mzML has none and its own files are read."""
    return sorted(run.glob("cen-*.mzML")) or sorted(folder.glob("*.mzML"))


def precursors(files: list[Path]) -> list[tuple[float, float]]:
    """(m/z, RT) of every MS2 of the files."""
    out = []
    for p in files:
        for s in re.finditer(r"<spectrum .*?</spectrum>", p.read_text(encoding="utf-8"), re.S):
            m = re.search(r'MS:1000744"[^>]*value="([^"]+)"', s[0])
            t = re.search(r'MS:1000016"[^>]*value="([^"]+)"([^>]*)', s[0])
            if m:
                out.append((float(m[1]), float(t[1]) / (60 if "UO:0000010" in t[2] else 1)))
    return out


def ranks(formulas: dict, picked: list[tuple[dict, dict]]) -> dict:
    places = [(formulas.get(r["id"], []).index(s["formula"]) + 1) if s["formula"] in formulas.get(r["id"], []) else 99 for s, r in picked]
    return {"count": len(places), "top1": sum(p == 1 for p in places), "top5": sum(p <= TOP for p in places), "listed": sum(p < 99 for p in places)}


def count(each: dict[str, str]) -> dict:
    n = Counter(each.values())
    named = n["top1"] + n["top5"] + n["wrong"]
    return {"count": len(each), **{k: n[k] for k in ("top1", "top5", "wrong", "no_name", "no_row")}, "precision_top1": round(n["top1"] / named, 3) if named else None,
            "recall_top5": round((n["top1"] + n["top5"]) / len(each), 3) if each else None}


def table_of(at: Path) -> tuple[list[dict], list[dict], dict, dict]:
    hits = json.loads((at / "mat.json").read_text(encoding="utf-8"))["hits"]
    levels = {str(r["id"]): r["level"] for r in json.loads((at / "lvl.json").read_text(encoding="utf-8"))["rows"]}
    ions: dict[str, list[float]] = {}
    for h in hits:
        if h.get("ion"):
            ions.setdefault(str(h["query"]), []).append(h["ion"]["mz"])
    return read_rows(at / "csv.csv"), hits, levels, ions


def row_of(s: dict, rows: list[dict], names: dict) -> dict | None:
    near = [r for r in rows if abs(r["mz"] / s["mz"] - 1) <= PPM * 1e-6 and abs(r["rt"] - s["rt"]) <= RT]
    return min(near, key=lambda r: (r["id"] not in names, abs(r["rt"] - s["rt"])), default=None)


def score(at: Path, absent: Path, timed: list[dict], points: list[dict], inside: set[str], others: list[dict], windows: list[float], cen: list[Path] | None, adduct: str = "[M+H]+") -> dict:
    rows, hits, levels, ions = table_of(at)
    names, ms2, dda = hits_by_row(hits), precursors(cen) if cen else [], cen is not None
    counted, left, isomers = [], Counter(), {}
    for s in timed:
        if skeleton(s["inchikey"]) not in inside:
            left["no_record"] += 1
        elif s["isomers"]:
            isomers.setdefault(s["formula"], []).append(s)
        elif s["rt"] is None:
            left["no_time"] += 1
        elif not any(apex(f, s["mz"], s["rt"]) for f in points):
            left["not_seen"] += 1
        elif dda and not any(abs(m / s["mz"] - 1) <= PPM * 1e-6 and abs(t - s["rt"]) <= RT for m, t in ms2):
            left["no_ms2"] += 1
        else:
            counted.append(s)
    each = {s["name"]: outcome(s, rows, names, PPM, RT, ions) for s in counted}
    window = lambda s: int(np.searchsorted(windows, s["mz"]))  # noqa: E731
    crowded = {s["name"] for s in counted if any(o is not s and o["rt"] is not None and abs(o["rt"] - s["rt"]) <= CROWD and window(o) == window(s) for o in timed)} if windows else set()
    picked = [(s, r) for s in counted if (r := row_of(s, rows, names))]
    a_rows, a_hits, a_levels, _ = table_of(absent)
    a_names, false, wrong = hits_by_row(a_hits), Counter(), []
    formula = {(str(h["query"]), skeleton(h.get("inchikey")) or h["name"]): (h["name"], h.get("formula"), h["score"]) for h in a_hits}
    for s in counted:
        r = row_of(s, a_rows, a_names)
        false["rows"] += r is not None
        if r and a_names.get(r["id"]):
            got = formula[(r["id"], a_names[r["id"]][0])]
            false["named"] += 1
            false["isomer"] += got[1] == s["formula"]
            false["sure"] += a_levels.get(r["id"]) in SURE
            false["sure_other"] += a_levels.get(r["id"]) in SURE and got[1] != s["formula"]
            wrong.append([s["name"], s["formula"], *got, a_levels.get(r["id"])])
    here, away = {skeleton(s["inchikey"]) for s in timed}, {skeleton(s["inchikey"]): s["name"] for s in others}
    strange = [[away[n[0]], levels.get(r)] for r, n in names.items() if n[0] in away and n[0] not in here]
    groups = {f: any(names.get(r["id"], [""])[0] in {skeleton(s["inchikey"]) for s in g} for r in rows if abs(r["mz"] / g[0]["mz"] - 1) <= PPM * 1e-6) for f, g in isomers.items()}
    level = Counter(levels.get(r["id"]) for s, r in picked if each[s["name"]] == "top1")
    return {"left_out": dict(left), "names": count(each), "crowded": count({k: v for k, v in each.items() if k in crowded}), "levels_top1": dict(level),
            "isomers": {"formulas": len(groups), "right": sum(groups.values())}, "absent": {**false, "each": wrong}, "other": strange,
            "formulas": {k: ranks(candidates(at / f"{k}.json", adduct), picked) for k in ("fm1", "fm2") if (at / f"{k}.json").is_file()},
            "rows": len(rows), "named_rows": len(names), "each": each}


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("standards", type=Path)
    ap.add_argument("library", type=Path)
    ap.add_argument("out", type=Path)
    ap.add_argument("--dda", type=Path, required=True)
    ap.add_argument("--run", action="append", default=[], dest="runs", metavar="NAME=FOLDER")
    ap.add_argument("--negative", action="store_true")
    ap.add_argument("--windows", default="", help="upper m/z limits of the isolation windows, comma separated")
    ap.add_argument("--set", action="append", default=[], dest="sets", help="a value of the plan, for development only")
    ap.add_argument("--keep", action="store_true", help="only score again the runs already in OUT")
    ap.add_argument("--no-formulas", action="store_true")
    ap.add_argument("--cli", type=Path, default=run_flow.ROOT / "target" / "release" / "mzlab-cli")
    a = ap.parse_args(argv)
    a.out.mkdir(parents=True, exist_ok=True)
    with a.standards.open(encoding="utf-8", newline="") as f:
        standards = list(csv.DictReader(f))
    bare = a.out / "absent.msp"
    adduct = "[M-H]-" if a.negative else "[M+H]+"
    inside = split_library(a.library, standards, bare, adduct)
    series, results, timed = [("dda", a.dda), *((n, Path(p)) for n, _, p in (r.partition("=") for r in a.runs))], {}, []
    for name, folder in series:
        at = {}
        for kind, lib in (("with", a.library), ("absent", bare)):
            done = a.out / name / kind / "flow.json"
            doc = json.loads(done.read_text(encoding="utf-8")) if a.keep and done.is_file() else run_flow.run(folder, a.out / name / kind, a.cli, sets=a.sets, libs=[lib])
            if len(doc["groups"]) != 1 or not doc["groups"][0]["table"]:
                raise SystemExit(f"{name}: expected one group with a table, got {doc['groups']}")
            at[kind] = a.out / name / kind / doc["groups"][0]["group"]
        if not (a.no_formulas or a.keep and (at["with"] / "fm2.json").is_file()):
            with_formulas(a.out / name / "with", at["with"].name, folder, a.library, a.cli)
        cen = centroids(at["with"], folder)
        files = {p.stem.removeprefix("cen-"): read_points(p) for p in cen}
        if name == "dda":
            timed = given(standards, files, a.negative) if "rt" in standards[0] else times(standards, files)
        mixes, points = {s.get("mix") for s in timed}, [f for n, f in files.items() if not n.startswith("Blank")]
        results[name] = score(at["with"], at["absent"], timed if name == "dda" else shifted(timed, points), points, inside, [s for s in standards if s.get("mix") not in mixes],
                              [float(x) for x in a.windows.split(",") if x], cen if name == "dda" else None, adduct)
    common = set.intersection(*(set(r["each"]) for r in results.values()))
    for r in results.values():
        r["both"] = count({k: v for k, v in r["each"].items() if k in common})
    version = subprocess.run([str(a.cli), "--version"], capture_output=True, encoding="utf-8", check=True).stdout.splitlines()[0]
    doc = {"format": FORMAT, "version": version, "set": a.sets, "library": a.library.name, "standards": len(timed), "with_time": sum(s["rt"] is not None for s in timed), "series": results}
    (a.out / "report.json").write_text(json.dumps(doc, indent=1) + "\n", encoding="utf-8")
    for n, r in results.items():
        print(n, *(f"\n  {k}: {json.dumps(v)}" for k, v in r.items() if k not in ("each",)))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
