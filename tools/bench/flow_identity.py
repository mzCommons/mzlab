"""How far the identities of a Flow run can be trusted, in DDA and in DIA: names, false names, formulas, ion labels and gaps on a mixture whose answer is known.

    python3 tools/bench/flow_identity.py OUT_DIR --set dev|test [--cli PATH]

The series are those of `identity_series.py`. The preset runs as it is; `formula.ms1` and `formula.ms2` are added after it, on its own table. OUT_DIR/report.json
(`flow-identity/1`) has every measure, `failed` lists the limits that do not hold. Exit 0: all hold, 1: at least one does not, or a run gave no table.
- **names**, by class of molecule: `top1`, `top5` (right, not first), `wrong`, `no_name`, `no_row`, on the row of the protonated ion.
- **false names**: molecules with no record that got a name. `isomer` = the name has their formula, `other` = it has not; `sure` = given at level 1 or 2.
- **twins**: both isomers listed (`kept`), and rows that are sure of one of the two (`sure`): the spectrum hardly tells them apart.
- **formulas**: rank of the right one by MS1 alone and with MS2. **ions**: the sodium and ammonium ions of a molecule are `joined` to its row (no row of their
  own), `labelled` right, `loose` (a row with no label) or `mislabelled`; `false_labels` counts the protonated ions given another label. `isotope_rows` are rows on the M+1 or M+2 of a molecule.
- **gaps**: molecules left out of the last injection whose cell there is `detected` (false), `filled` or `empty`; `split` = molecules with more than one row."""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import statistics
import subprocess
import sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
    __package__ = "tools.bench"
from . import identity_series, run_flow  # noqa: E402
from .flow_names import TOP, hits_by_row, outcome, skeleton  # noqa: E402

FORMAT, MODES, SEEDS = "flow-identity/1", ("dda", "dia"), {"dev": (1, 2, 3), "test": (7, 11, 13)}
PPM, RT = {"orbitrap": 10.0, "qtof": 25.0}, 0.2
SURE = ("1", "2a", "2b")
C13 = 1.0033548378
# Chosen on the dev seeds, before the test seeds were run: (measure, instrument or None for both, least, most).
LIMITS = (("recall_top5", None, 0.95, 1), ("precision_top1", None, 0.95, 1), ("no_row", None, 0, 0.03), ("false_names", None, 0, 0.05), ("twins_kept", None, 0.85, 1),
          ("ions_joined", None, 0.85, 1), ("false_labels_share", None, 0, 0.05), ("isotope_rows_share", None, 0, 0.05), ("gaps_detected", None, 0, 0),
          ("ms2_top1", "orbitrap", 0.8, 1), ("ms2_top5", "orbitrap", 0.93, 1), ("ms2_top5", "qtof", 0.35, 1))


def read_rows(path: Path) -> list[dict]:
    """Rows with a detected cell: id, m/z, RT and the state in each file."""
    with path.open(encoding="utf-8", newline="") as f:
        rows = [{"id": r["id"], "mz": float(r["mz"]), "rt": float(r["rt"]), "state": {k.split(":")[1]: v for k, v in r.items() if k.endswith(":feature_state")}} for r in csv.DictReader(f)]
    return [r for r in rows if "DETECTED" in r["state"].values()]


def share(a: int, b: int):
    return round(a / b, 3) if b else None


def near(rows, mz: float, rt: float, ppm: float) -> list[dict]:
    return sorted((r for r in rows if abs(r["mz"] / mz - 1) <= ppm * 1e-6 and abs(r["rt"] - rt) <= RT), key=lambda r: abs(r["rt"] - rt))


def rank(formulas: dict[str, list[str]], row: str, right: str) -> int | None:
    """Place of the right formula of a row, from 1; None = not in the list."""
    listed = formulas.get(row, [])
    return listed.index(right) + 1 if right in listed else None


def score(truth: dict, rows: list[dict], hits: list[dict], levels: list[dict], ions: dict, ms1: dict, ms2: dict) -> dict:
    ppm, comp = PPM[truth["instrument"]], truth["compounds"]
    names, level = hits_by_row(hits), {str(r["id"]): r["level"] for r in levels}
    formula = {(str(h["query"]), skeleton(h.get("inchikey"))): h.get("formula") for h in hits}
    label = dict(zip(map(str, ions["id"]), ions["ion"]))
    classes: dict[str, Counter] = {}
    false, twins, places, other, gaps = Counter(), Counter(), {"ms1": [], "ms2": []}, Counter(), Counter()
    bad_label = isotope = split = 0
    for c in comp:
        mine = near(rows, c["mz"], c["rt"], ppm)
        row = min(mine, key=lambda r: (r["id"] not in names, abs(r["rt"] - c["rt"])), default=None)
        got, kind = names.get(row["id"], []) if row else [], c["class"]
        split += len(mine) > 1
        if kind in identity_series.IN_LIBRARY:
            classes.setdefault(kind, Counter())[outcome(c, rows, names, ppm, RT, {})] += 1
        else:
            false["count"] += row is not None
            if got:
                false["isomer" if formula.get((row["id"], got[0])) == c["formula"] else "other"] += 1
                false["sure"] += level.get(row["id"]) in SURE
        if row is None:
            continue
        if kind == "twin" and got:
            twins["count"] += 1
            twins["kept"] += len(got[:TOP]) > 1 and skeleton(c["inchikey"]) in got[:TOP]
            twins["sure"] += level.get(row["id"]) in SURE
        for k, d in (("ms1", ms1), ("ms2", ms2)):
            places[k].append(rank(d, row["id"], c["formula"]))
        bad_label += label.get(row["id"]) not in (None, "[M+H]+")
        isotope += any(near(rows, c["mz"] + n * C13, c["rt"], ppm) for n in (1, 2))
        for i in c["ions"][1:]:
            own = near(rows, i["mz"], c["rt"], ppm)
            other["count"] += 1
            other["joined" if not own else "labelled" if label.get(own[0]["id"]) == i["adduct"] else "loose" if not label.get(own[0]["id"]) else "mislabelled"] += 1
        if kind == "weak":
            state = row["state"][truth["files"][-1]]
            gaps["detected" if state == "DETECTED" else "filled" if state == "ESTIMATED" else "empty"] += 1
    total, seen = sum(classes.values(), Counter()), [r for r in names if names[r]]
    named = total["top1"] + total["top5"] + total["wrong"]
    ranks = {k: {"count": len(v), "top1": share(sum(x == 1 for x in v), len(v)), "top5": share(sum(x is not None and x <= TOP for x in v), len(v))} for k, v in places.items()}
    return {"names": {k: dict(v) for k, v in classes.items()}, "recall_top5": share(total["top1"] + total["top5"], total.total()), "precision_top1": share(total["top1"], named),
            "no_row": share(total["no_row"], total.total()), "false": dict(false), "false_names": share(false["isomer"] + false["other"], false["count"]), "twins": dict(twins),
            "formulas": ranks, "ions": dict(other), "false_labels": bad_label, "isotope_rows": isotope, "gaps": dict(gaps), "split": split, "rows": len(rows), "named_rows": len(seen)}


def failed(r: dict) -> list[str]:
    """The limits a series does not hold; a measure that could not be taken does not hold either."""
    if "error" in r:
        return [f"{r['series']}: {r['error']}"]
    n = r["formulas"]["ms1"]["count"]
    got = {**r, "twins_kept": share(r["twins"].get("kept", 0), r["twins"].get("count", 0)), "ions_joined": share(r["ions"].get("joined", 0), r["ions"].get("count", 0)),
           "false_labels_share": share(r["false_labels"], n), "isotope_rows_share": share(r["isotope_rows"], n), "gaps_detected": r["gaps"].get("detected", 0),
           "ms2_top1": r["formulas"]["ms2"]["top1"], "ms2_top5": r["formulas"]["ms2"]["top5"]}
    return [f"{r['series']}: {k} {got[k]} not in {lo}-{hi}" for k, only, lo, hi in LIMITS if only in (None, r["instrument"]) and not (got[k] is not None and lo <= got[k] <= hi)]


def one_spectrum_per_row(mgf: Path, links: list[dict], out: Path) -> None:
    """The strongest MS2 of the ion of each row (`<row>@...` is another ion), among all the files: a table shows one spectrum per row, and the search of a formula costs seconds for each hundred."""
    rows = {f"{Path(k['file']).stem}.{n}": str(k["row"]) for k in links for n in k["scans"]}
    best: dict[str, tuple[float, str]] = {}
    for text in mgf.read_text(encoding="utf-8").split("BEGIN IONS\n")[1:]:
        head = dict(x.split("=", 1) for x in text.splitlines() if "=" in x)
        row = head.get("FEATURE_ID") or rows.get(head["TITLE"])
        total = sum(float(x.split()[1]) for x in text.splitlines() if x[:1].isdigit())
        if row and "@" not in row and total > best.get(row, (0.0, ""))[0]:
            best[row] = (total, text if "FEATURE_ID" in head else f"FEATURE_ID={row}\n{text}")
    out.write_text("".join(f"BEGIN IONS\n{t.rstrip()}\n\n" for _, t in best.values()), encoding="utf-8")


def with_formulas(run: Path, group: str, folder: Path, library: Path, cli: Path) -> None:
    """The plan of the preset plus the two formula steps, in the same run folder: the steps already done are not done again."""
    at, inputs = run / group, [str(x) for p in (folder, next(p.parent for p in run.rglob("samples.json")), library, run) for x in ("--in", p)]
    plan = json.loads((at / "plan.json").read_text(encoding="utf-8"))

    def go(name: str) -> None:
        (run / f"{name}.mzflow.json").write_text(json.dumps(plan), encoding="utf-8")
        with (run / f"{name}.log").open("w", encoding="utf-8") as log:
            subprocess.run([str(cli), "flow", "run", str(run / f"{name}.mzflow.json"), *inputs, "--out", str(at), "--budget-mb", "6000"], check=True, stdout=subprocess.DEVNULL, stderr=log)

    links = []
    if all(s["id"] != "ms2" for s in plan["steps"]):                # the preset of a DDA run reads its MS2 without writing them
        links = json.loads((at / "lnk.json").read_text(encoding="utf-8"))["links"]
        plan["steps"].append({"id": "ms2", "step": "spectra.ms2@1", "in": {"source": "cen.mzml"}})
        go("spectra")
    chosen = run / "chosen.mgf"
    one_spectrum_per_row(at / "ms2.mgf", links, chosen)
    plan["inputs"].append({"name": chosen.name, "sha256": hashlib.sha256(chosen.read_bytes()).hexdigest(), "bytes": chosen.stat().st_size, "type": "spectra"})
    plan["steps"] += [{"id": "fm1", "step": "formula.ms1@1", "in": {"features": "gap.table", "index": "idx.index"}},
                      {"id": "fm2", "step": "formula.ms2@1", "in": {"spectra": f"file:{chosen.name}", "formulas": "fm1.formulas"}}]
    go("formulas")


def candidates(path: Path, adduct: str = "[M+H]+") -> dict[str, list[str]]:
    """Row id -> the neutral formulas of its ion `adduct`, best first."""
    doc = json.loads(path.read_text(encoding="utf-8"))
    if "features" in doc:                                           # formula.ms1
        return {str(f["id"]): [c["neutral"] for c in (f.get("result") or {}).get("candidates", [])] for f in doc["features"] if f.get("ion") == adduct}
    return {str(c["feature"]): [x["formula"] for x in g["candidates"] if x["adduct"] == adduct] for g in doc["spectra"] for c in g["candidates"][:1]}


def one(out: Path, instrument: str, seed: int, cli: Path) -> list[dict]:
    base = out / f"{instrument}-{seed}"
    truth = identity_series.generate(base, instrument, seed)
    results = []
    for mode in MODES:
        run, name = base / f"run-{mode}", {"series": f"{mode}-{instrument}-{seed}", "mode": mode, "instrument": instrument, "seed": seed}
        doc = run_flow.run(base / mode, run, cli, libs=[base / "library.msp"])
        if len(doc["groups"]) != 1 or not doc["groups"][0]["table"]:
            results.append({**name, "error": "expected one group with a table", "groups": doc["groups"]})
            continue
        g = doc["groups"][0]
        with_formulas(run, g["group"], base / mode, base / "library.msp", cli)
        at = run / g["group"]
        read = lambda f: json.loads((at / f).read_text(encoding="utf-8"))  # noqa: E731,B023
        results.append({**name, **score(truth, read_rows(at / "csv.csv"), read("mat.json")["hits"], read("lvl.json")["rows"], read("grp.json"), candidates(at / "fm1.json"), candidates(at / "fm2.json")),
                        "run": {k: g[k] for k in ("seconds", "cpu_s", "peak_mb")}})
    return results


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("out", type=Path)
    ap.add_argument("--set", choices=sorted(SEEDS), required=True, dest="which")
    ap.add_argument("--cli", type=Path, default=run_flow.ROOT / "target" / "release" / "mzlab-cli")
    ap.add_argument("--jobs", type=int, default=2)
    a = ap.parse_args(argv)
    version = subprocess.run([str(a.cli), "--version"], capture_output=True, encoding="utf-8", check=True).stdout.splitlines()[0]
    with ThreadPoolExecutor(a.jobs) as pool:
        results = [r for rs in pool.map(lambda j: one(a.out, *j, a.cli), [(i, s) for i in PPM for s in SEEDS[a.which]]) for r in rs]
    bad = [x for r in results for x in failed(r)]
    doc = {"format": FORMAT, "version": version, "set": a.which, "limits": LIMITS, "failed": bad, "results": results}
    (a.out / "report.json").write_text(json.dumps(doc, indent=1) + "\n", encoding="utf-8")
    print("series             top5  first  false  MS1 first/5   MS2 first/5   ions joined  seconds")
    for r in (r for r in results if "error" not in r):
        f, i = r["formulas"], r["ions"]
        print(f"{r['series']:18} {r['recall_top5']:.2f}  {r['precision_top1']:.2f}   {r['false_names']:.2f}   {f['ms1']['top1']:.2f} / {f['ms1']['top5']:.2f}   {f['ms2']['top1']:.2f} / {f['ms2']['top5']:.2f}   "
              f"{i.get('joined', 0)} of {i['count']}     {r['run']['seconds']}")
    print("\n".join(bad), file=sys.stderr)
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
