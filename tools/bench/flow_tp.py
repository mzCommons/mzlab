"""The transformation products Flow proposes against known ones: a run of `flow auto --tp` + `flow run` scored on a list of products, and the reference of the public
series ETPlib (electrochemical cell after the column; doi 10.5281/zenodo.22960737 files and 10.5281/zenodo.22960106 libraries, CC BY 4.0).

    python3 tools/bench/flow_tp.py score RUN_DIR TRUTH.json [--reference NAME...] [--json]
    python3 tools/bench/flow_tp.py etplib LIBRARY.mgf FOLDER --mix N --out DIR

TRUTH.json is `{"products": [{"formula", "mz", "rt"}], "reference": ["name of a blank or t0 file"]}`; `rt` null looks at every time. Each known product gets one outcome:

- **right_first**, **right_in_five**: a row is a product and the known formula is the first of its hypotheses, or one of the first five;
- **other_formula**, **no_formula**: the row is a product under another formula, or with no hypothesis at its own m/z;
- **not_linked**: a row formed by the treatment that nothing ties to the parent; **control**, **in_source**, **parent**: what the gates made of the row;
- **inside_family**: the ion is only a member of the row of another ion; **no_row**: the table does not hold it.

`searched` says whether the rules had written that formula: a product no rule gives cannot be proposed. `by_isotope` counts the shown products whose hypothesis
fits only an isotope peak of the row, `like_reference` those with a third or more of their largest area in a reference file. Both are false whatever the truth.

`etplib` writes one TRUTH.json per parent of a mixture. A parent enters if its ion is visible at 0 mV, a product if it is visible at another voltage and three
times over 0 mV and the blank. The visibility comes from the raw points, not from mzLab. The products leave the cell with the retention time of the parent: this
series says nothing on the rules of retention time, and the family step (ions that rise and fall together) finds it harder than a real one."""
from __future__ import annotations

import argparse
import collections
import json
import re
import struct
import sys
from pathlib import Path

import numpy as np

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
    __package__ = "tools.bench"
from .dilution_quality import ELECTRON, MASS, height_at, neutral_mass, read_points  # noqa: E402

PPM, RT_TOL, OVER_MEDIAN, OVER_REFERENCE = 5, 0.2, 10, 3
PRODUCT, STATUS = 0, {0: "product", 1: "control", 2: "in_source", 3: "not_linked", 4: "parent"}
ISOTOPE, ABSENT = 2, 3
DTYPE = {"f64": "<f8", "f32": "<f4", "u32": "<u4", "u16": "<u2", "u8": "u1", "i8": "i1"}
VOLTAGES = ("0mV", "1000mV", "2500mV", "-1500mV")


def read_table(path: Path) -> tuple[dict, dict]:
    """(meta, columns) of a `.mzfeat`."""
    data = path.read_bytes()
    if data[:8] != b"MZFEAT01":
        raise ValueError(f"{path.name} is not a .mzfeat")
    n = struct.unpack("<Q", data[8:16])[0]
    meta, start = json.loads(data[16:16 + n]), -(-(16 + n) // 64) * 64
    return meta, {a["name"]: np.frombuffer(data, DTYPE[a["dtype"]], a["count"], start + a["offset"]) for a in meta["arrays"]}


def atoms(formula: str) -> dict[str, int]:
    out: collections.Counter = collections.Counter()
    for e, n in re.findall(r"([A-Z][a-z]?)(\d*)", formula):
        out[e] += int(n or 1)
    return dict(out)


def near(values: np.ndarray, mz: float) -> np.ndarray:
    return np.abs(values / mz - 1) <= PPM * 1e-6


class Run:
    """The outputs of the steps `tpl`, `tpf` and `tpg` of a run folder."""

    def __init__(self, folder: Path):
        self.meta, self.t = read_table(folder / "tpl.mzfeat")
        stages = json.loads((folder / "tpf.json").read_text(encoding="utf-8"))["stages"]
        self.hidden = {i: s["id"] for s in stages for i in s["ids"]}
        hyps = json.loads((folder / "tpg.json").read_text(encoding="utf-8"))["hypotheses"]
        self.formulas, self.ions = {h["formula"] for h in hyps}, np.array([h["mz"] for h in hyps])
        text, off = self.t["interp"].tobytes(), self.t["interp_off"]
        self.interp = {int(i): json.loads(text[off[k]:off[k + 1]]) for k, i in enumerate(self.t["interp_id"])}
        area = np.where(self.t["state"] == ABSENT, 0, np.nan_to_num(self.t["area"]))
        self.area = area.reshape(-1, self.meta["files"])

    def hypotheses(self, row: int) -> list[dict]:
        """The ion formulas (atoms of each) the product table shows for a row, the closest first."""
        change = (self.interp.get(int(self.t["id"][row])) or {}).get("change")
        return [atoms(x["ion_formula"]) for x in [change, *change["alternatives"]]] if change else []

    def members(self, row: int) -> range:
        return range(*self.t["member_start"][row:row + 2].tolist()) if len(self.t["member_start"]) else range(0)

    def outcome(self, mz: float, rt: float | None, formula: str) -> str:
        t = self.t
        at = lambda ions, times: np.flatnonzero(near(ions, mz) & (True if rt is None else np.abs(times - rt) <= RT_TOL))  # noqa: E731
        rows = at(t["mz"], t["rt"])
        if not len(rows):
            return "inside_family" if len(at(t["member_mz"], t["member_rt"])) else "no_row"
        row = min(rows, key=lambda r: (t["tp_status"][r] != PRODUCT, -self.area[r].max()))
        if t["tp_status"][row] != PRODUCT:
            return STATUS[int(t["tp_status"][row])]
        found, known = self.hypotheses(row), atoms(formula + "H")
        return "no_formula" if not found else "right_first" if found[0] == known else "right_in_five" if known in found[:5] else "other_formula"

    def shown(self) -> list[int]:
        """The rows the product table shows: products that no filter hides."""
        return [int(r) for r in np.flatnonzero(self.t["tp_status"] == PRODUCT) if int(self.t["id"][r]) not in self.hidden]

    def by_isotope(self, row: int) -> bool:
        fits = lambda mz: bool(near(self.ions, mz).any())  # noqa: E731
        roles = [int(self.t["member_role"][k]) for k in self.members(row) if fits(self.t["member_mz"][k])]
        return not fits(self.t["mz"][row]) and bool(roles) and all(r == ISOTOPE for r in roles)


def score(folder: Path, truth: dict) -> dict:
    run = Run(folder)
    names = [x["name"] for x in run.meta["inputs"]]
    ref = [i for i, n in enumerate(names) if n in set(truth.get("reference", []))]
    treated = [i for i in range(len(names)) if i not in ref]
    products = [{**p, "outcome": run.outcome(p["mz"], p["rt"], p["formula"]), "searched": p["formula"] in run.formulas} for p in truth["products"]]
    shown = run.shown()
    return {"schema": "flow-tp-quality/1", "known": len(products), "searched": sum(p["searched"] for p in products),
            "outcomes": dict(sorted(collections.Counter(p["outcome"] for p in products).items())),
            "outcomes_searched": dict(sorted(collections.Counter(p["outcome"] for p in products if p["searched"]).items())),
            "shown": len(shown), "no_formula": sum(not run.hypotheses(r) for r in shown), "by_isotope": sum(map(run.by_isotope, shown)),
            "like_reference": sum(bool(ref) and bool(run.area[r][ref].max() * OVER_REFERENCE >= run.area[r][treated].max()) for r in shown), "products": products}


def read_library(path: Path) -> list[dict]:
    """The headers of the records of an MGF library."""
    out: list[dict] = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if line == "BEGIN IONS":
            out.append({})
        elif out and "=" in line and not line[0].isdigit():
            k, v = line.split("=", 1)
            out[-1][k] = v
    return [r for r in out if neutral_mass(r.get("FORMULA", "")) is not None]


def etplib(library: list[dict], files: dict, blank: dict) -> dict[str, dict]:
    """{parent: truth} of a mixture; `files` = the points of each voltage. The names of the products are `PARENT_ETP_...`; one entry per formula."""
    ion = lambda f: neutral_mass(f) + MASS["H"] - ELECTRON  # noqa: E731
    parents, products = {}, collections.defaultdict(dict)
    for r in library:
        name, rt = r["NAME"].split("_ETP_")[0], float(r["RTINSECONDS"]) / 60
        (products[name] if "_ETP_" in r["NAME"] else parents).setdefault(r["FORMULA"] if "_ETP_" in r["NAME"] else name, rt if "_ETP_" in r["NAME"] else (r["FORMULA"], rt))
    out, zero = {}, files["0mV"]
    for name, (formula, rt) in parents.items():
        h = height_at(zero, ion(formula), rt, PPM, 0.5)
        if name not in products or h < OVER_MEDIAN * max(zero["median"], height_at(blank, ion(formula), rt, PPM, 0.5)):
            continue
        keep = []
        for f, at in products[name].items():
            low = max(height_at(x, ion(f), rt, PPM, 0.3) for x in (zero, blank))
            if max(height_at(x, ion(f), rt, PPM, 0.3) for v, x in files.items() if v != "0mV") >= max(OVER_MEDIAN * zero["median"], OVER_REFERENCE * low):
                keep.append({"formula": f, "mz": round(ion(f), 5), "rt": round(at, 3)})
        out[name] = {"parent": {"name": name, "formula": formula}, "products": keep}
    return out


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("score")
    a.add_argument("run", type=Path)
    a.add_argument("truth", type=Path)
    a.add_argument("--reference", nargs="*", help="names of the blank, dark and t0 files (default: those of TRUTH.json)")
    a.add_argument("--json", action="store_true")
    b = sub.add_parser("etplib")
    b.add_argument("library", type=Path)
    b.add_argument("folder", type=Path, help="positive scans only: MixN_0mV.mzML, MixN_1000mV.mzML, MixN_2500mV.mzML, MixN_-1500mV.mzML, blank_0V.mzML")
    b.add_argument("--mix", type=int, required=True)
    b.add_argument("--out", type=Path, required=True)
    o = ap.parse_args(argv)
    if o.cmd == "score":
        truth = json.loads(o.truth.read_text(encoding="utf-8"))
        r = score(o.run, truth if o.reference is None else {**truth, "reference": o.reference})
        print(json.dumps(r) if o.json else "\n".join(f"{k}: {v}" for k, v in r.items() if k not in ("schema", "products")))
        return 0
    files = {v: read_points(o.folder / f"Mix{o.mix}_{v}.mzML") for v in VOLTAGES}
    o.out.mkdir(parents=True, exist_ok=True)
    for name, truth in etplib(read_library(o.library), files, read_points(o.folder / "blank_0V.mzML")).items():
        truth["reference"] = [f"Mix{o.mix}_0mV.mzML", "blank_0V.mzML"]
        (o.out / (re.sub(r"\W+", "_", name) + ".json")).write_text(json.dumps(truth, indent=1) + "\n", encoding="utf-8")
        print(name, len(truth["products"]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
