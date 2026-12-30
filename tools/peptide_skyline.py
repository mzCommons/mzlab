#!/usr/bin/env python3
"""Compare `mzlab-cli quant peptides` with the areas that authors saved in a Skyline document (.sky).

    python3 tools/peptide_skyline.py list FILE.sky -o list.csv --window 6
    mzlab-cli quant peptides --targets list.csv RUNS... --format csv > mzlab.csv
    python3 tools/peptide_skyline.py compare FILE.sky mzlab.csv --json

A peak is the same when its apex is between the limits of the document. In PRM data mzLab takes the tallest centroid and Skyline sums the profile,
whose points depend on the resolution of the scan. So areas are also compared after one common factor for each run, and for each peptide of a run.
Limits and results: docs/agenti/peptide-panel.md.
"""

import argparse
import csv
import json
import re
import statistics
import sys
import xml.etree.ElementTree as ET
from collections import defaultdict
from pathlib import Path, PureWindowsPath

# The short names Skyline writes; the residue tells the label of a rounded mass
NAMES = {57: "Carbamidomethyl", 16: "Oxidation", 80: "Phospho", 1: "Deamidated", 42: "Acetyl"}
LABELS = {("K", 8): "Label:13C(6)15N(2)", ("R", 10): "Label:13C(6)15N(4)", ("K", 6): "Label:13C(6)", ("R", 6): "Label:13C(6)"}
LABEL = re.compile(r"\[Label[^]]*\]")
SLACK_MIN = 0.02


def proforma(text: str) -> str | None:
    """The sequence in ProForma, or None when a mass has no name here."""
    lost = False

    def name(m: re.Match) -> str:
        nonlocal lost
        whole = round(float(m[2]))
        found = LABELS.get((m[1], whole)) or NAMES.get(whole)
        lost |= found is None
        return f"{m[1]}[{found}]"

    out = re.sub(r"([A-Z])\[([+-][\d.]+)\]", name, text)
    return None if lost else out


def read(sky: Path) -> tuple[list[dict], list[dict], list[str]]:
    """Transitions, measured peaks (with the name of their run) and the sequences left out."""
    root = ET.parse(sky).getroot()
    runs = {r.get("name"): PureWindowsPath(r.find("sample_file").get("file_path").split("|")[0]).stem for r in root.iter("replicate")}
    rows, peaks, left = [], [], []
    for q in root.iter("precursor"):
        written = q.get("modified_sequence") or ""
        peptide = proforma(written)
        if not peptide:
            left.append(written)
            continue
        for t in q.iter("transition"):
            kind = t.get("fragment_type")
            if kind not in ("a", "b", "c", "x", "y", "z") or float(t.get("loss_neutral_mass") or 0) > 0:
                continue
            z = t.get("product_charge", "1")
            key = {"peptide": peptide, "charge": q.get("charge"), "ion": f"{kind}{t.get('fragment_ordinal')}{'' if z == '1' else '^' + z}"}
            rows.append(key)
            for p in t.iter("transition_peak"):
                if p.get("start_time") is None:
                    continue
                n = {b: float(p.get(a)) for a, b in (("area", "area"), ("retention_time", "rt"), ("start_time", "from"), ("end_time", "to"))}
                peaks.append({**key, **n, "run": runs[p.get("replicate")]})
    return rows, peaks, left


def pair(r: dict) -> tuple[str, str]:
    return LABEL.sub("", r["peptide"]), r["charge"]


def write_list(sky: Path, out, window: float) -> None:
    rows, peaks, left = read(sky)
    times = defaultdict(list)
    for p in peaks:
        times[pair(p)].append(p["rt"])
    w = csv.writer(out, lineterminator="\n")
    w.writerow(["peptide", "charge", "ion", "rt", "window"])
    for r in rows:
        rt = times.get(pair(r))
        w.writerow([r["peptide"], r["charge"], r["ion"], *([f"{statistics.median(rt):.2f}", window] if rt else ["", ""])])
    print(f"{len(rows)} transitions, {len(peaks)} peaks; left out: {sorted(set(left)) or 'none'}", file=sys.stderr)


def spread(values: list[float], within: float) -> dict | None:
    """Median difference with its sign and without, and the part of the values inside `within`."""
    if not values:
        return None
    size = [abs(v) for v in values]
    return {
        "n": len(values),
        "median": round(statistics.median(values), 4),
        "median_abs": round(statistics.median(size), 4),
        "within": round(sum(v <= within for v in size) / len(size), 4),
    }


def light_to_heavy(group: list[tuple[dict, dict]]) -> float | None:
    """Difference of the ratio light to labelled, from the ions that both programs measured in both."""
    ions = defaultdict(dict)
    for ref, own in group:
        ions[ref["ion"]]["[Label" in ref["peptide"]] = (float(own["area"]), ref["area"])
    both = [v for v in ions.values() if len(v) == 2]
    if not both:
        return None
    total = [[sum(v[side][who] for v in both) for who in (0, 1)] for side in (False, True)]
    return (total[0][0] / total[1][0]) / (total[0][1] / total[1][1]) - 1


def compare(sky: Path, result: Path) -> dict:
    with result.open(newline="", encoding="utf-8") as h:
        own = {(Path(r["file"]).stem, r["peptide"], r["charge"], r["ion"]): r for r in csv.DictReader(h)}
    groups = defaultdict(list)
    for p in read(sky)[1]:
        r = own.get((p["run"], p["peptide"], p["charge"], p["ion"]))
        if r and p["area"] > 0:
            groups[(p["run"], *pair(p))].append((p, r))
    peak = {"same": 0, "other": 0, "none": 0}
    areas, ratios, single = defaultdict(list), [], []
    for (run, *_), group in groups.items():
        rt = next((float(r["rt"]) for _, r in group if r["rt"]), None)
        top = max((p for p, _ in group), key=lambda p: p["area"])
        state = "none" if rt is None else "same" if top["from"] - SLACK_MIN <= rt <= top["to"] + SLACK_MIN else "other"
        peak[state] += 1
        if state != "same":
            continue
        seen = [(p, r) for p, r in group if r["state"] == "detected" and float(r["area"]) > 0]
        parts = [float(r["area"]) / p["area"] for p, r in seen]
        areas[run] += parts
        single += [v / statistics.median(parts) - 1 for v in parts if len(parts) > 2]
        ratios.append(light_to_heavy(seen))
    factor = {run: statistics.median(v) for run, v in areas.items() if v}
    return {
        "runs": len({k[0] for k in groups}),
        "peaks": peak,
        "area": spread([v - 1 for l in areas.values() for v in l], 0.20),
        "area_one_factor_per_run": spread([v / factor[run] - 1 for run, l in areas.items() for v in l], 0.20),
        "area_one_factor_per_peptide": spread(single, 0.20),
        "factors": {run: round(f, 4) for run, f in sorted(factor.items())},
        "ratio": spread([r for r in ratios if r is not None], 0.15),
    }


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="what", required=True)
    a = sub.add_parser("list", help="write the transition list of a document")
    a.add_argument("sky", type=Path)
    a.add_argument("-o", "--output", type=Path)
    a.add_argument("--window", type=float, default=6.0, help="min, whole width")
    b = sub.add_parser("compare", help="compare the CSV of `quant peptides` with a document")
    b.add_argument("sky", type=Path)
    b.add_argument("result", type=Path)
    b.add_argument("--json", action="store_true")
    o = ap.parse_args()
    if o.what == "list":
        if o.output:
            with o.output.open("w", newline="", encoding="utf-8") as h:
                write_list(o.sky, h, o.window)
        else:
            write_list(o.sky, sys.stdout, o.window)
        return 0
    found = compare(o.sky, o.result)
    print(json.dumps(found) if o.json else "\n".join(f"{k}: {v}" for k, v in found.items()))
    return 0


if __name__ == "__main__":
    sys.exit(main())
