"""Known contaminants: the built-in lists (contaminants.json, Keller 2008 background; pesticides.csv, pesticides and environmental contaminants) expanded
into ions with exact m/z computed from the formulas (elements.py).

The result is a flat list of ions {list, id, name, cls, formula, adduct, z, mz, pol, series, source}; the matching, the series and the lists of the user are
done in the browser by web/liste.js (one engine for every list of reference). A coincidence of m/z is a compatibility, never an identification.
"""
from __future__ import annotations

import csv
import json
from functools import lru_cache
from pathlib import Path

from .elements import ADDUCT_SHIFT, ELECTRON, fmt, mass, parse_formula
from ..i18n import UserError

# adducts that elements.py does not have: ions of this list only. shift = mass added to the neutral, z = charge; mz = (M + shift) / z
_NH4 = ADDUCT_SHIFT["[M+NH4]+"]
_CH3COO = mass(parse_formula("C2H3O2")) + ELECTRON
_NA2H = mass(parse_formula("Na")) - 2 * mass(parse_formula("H")) + ELECTRON
_CF3COO = mass(parse_formula("C2F3O2")) + ELECTRON
_ACN = mass(parse_formula("C2H3N"))
_CH4 = mass(parse_formula("CH4"))
EXTRA = {
    "[M+CH3CN+H]+": (ADDUCT_SHIFT["[M+H]+"] + _ACN, 1), "[M+CH3CN+NH4]+": (_NH4 + _ACN, 1), "[M+CH3CN+Na]+": (ADDUCT_SHIFT["[M+Na]+"] + _ACN, 1),
    "[M+H-CH4]+": (ADDUCT_SHIFT["[M+H]+"] - _CH4, 1),
    "[M]+": (-ELECTRON, 1), "[M]-": (ELECTRON, 1),
    "[M+2H]2+": (2 * ADDUCT_SHIFT["[M+H]+"], 2), "[M+2NH4]2+": (2 * _NH4, 2), "[M+2Na]2+": (2 * ADDUCT_SHIFT["[M+Na]+"], 2),
    "[M+H+NH4]2+": (ADDUCT_SHIFT["[M+H]+"] + _NH4, 2),
    "[M+CH3COO]-": (_CH3COO, 1),
    "[M+Na-2H]-": (_NA2H, 1),
    "[M+CF3COO]-": (_CF3COO, 1),
}
# negative-mode adducts computed by rule for entries that list none of them (CONT-NEG-IONS): polyether chains take formate, acetate and chloride; the other rows are by class.
# These ions are predicted from the formula, not seen in a paper: they carry `predicted` and a note, and they never serve as calibration ions.
PREDICT_UNIT = {"C2H4O": ["[M+HCOO]-", "[M+CH3COO]-", "[M+Cl]-"], "C3H6O": ["[M+HCOO]-", "[M+CH3COO]-", "[M+Cl]-"], "C2H6OSi": ["[M+HCOO]-", "[M+CH3COO]-"]}
PREDICT_CLASS = {"fatty acids": ["[M+HCOO]-", "[M+CH3COO]-"], "bisphenols": ["[M+HCOO]-", "[M+Cl]-"], "parabens": ["[M+HCOO]-", "[M+Cl]-"]}
PREDICTED_NOTE = "predicted adduct (computed from the formula, not observed in a paper)"
PATH = Path(__file__).with_name("contaminants.json")
PEST = Path(__file__).with_name("pesticides.csv")                # one row per compound: curated names, class, use, ions + PubChem columns
PEST_META = Path(__file__).with_name("pesticides_meta.json")     # the list header and the closed vocabulary of classes and uses


def ion_shift(adduct: str) -> tuple[float, int]:
    if adduct in ADDUCT_SHIFT:
        return ADDUCT_SHIFT[adduct], 1
    if adduct in EXTRA:
        return EXTRA[adduct]
    raise UserError("err.adduct.unknown", {"adduct": adduct}, f"unknown adduct: {adduct}")


def _mass(formula: str) -> float:
    return mass(parse_formula(formula)) if formula else 0.0


def expand(entry: dict, list_id: str = "keller") -> list[dict]:
    """The ions of one entry of the list (a polymer gives one set of ions for each n)."""
    if entry.get("family"):
        return family(entry, list_id)
    out = []
    base = {"list": list_id, "id": entry["id"], "cls": entry.get("class", ""), "source": entry.get("source", ""), "note": entry.get("note"),
            **{k: entry[k] for k in ("cas", "use") if entry.get(k)}}
    pol_of = lambda ad, p: 1 if ad.endswith("+") else -1                         # noqa: E731
    if entry.get("formula") is None:                                             # only an m/z (no formula): lower reliability
        mz = float(entry["mz"]); pol = {"positive": 1, "negative": -1}.get(entry.get("polarity"), 1)
        return [{**base, "name": entry["name"], "formula": None, "adduct": None, "z": 1, "mz": mz, "pol": pol, "series": None, "mzonly": True}]
    ser = entry.get("series")
    units = [(n, n * _mass(ser["unit"]) + _mass(ser.get("end", "")), f"{ser['unit']}x{n}") for n in range(ser["n"][0], ser["n"][1] + 1)] if ser else [(None, _mass(entry["formula"]), entry["formula"])]
    predicted = [a for a in (PREDICT_UNIT.get(ser["unit"], []) if ser else PREDICT_CLASS.get(entry.get("class", ""), [])) if a not in entry["ions"]]
    pnote = f"{entry['note']}; {PREDICTED_NOTE}" if entry.get("note") else PREDICTED_NOTE
    for n, m, fm in units:
        for ad in [*entry["ions"], *predicted]:
            sh, z = ion_shift(ad)
            guess = ad in predicted
            out.append({**base, "name": entry["name"] + (f" n={n}" if n is not None else ""), "formula": fm, "adduct": ad, "z": z, "mz": round((m + sh) / z, 5), "pol": pol_of(ad, 0),
                        "series": {"id": entry["id"] + "|" + ad, "n": n} if ser else None, "mzonly": False, **({"predicted": True, "note": pnote} if guess else {})})
    return out


# the two members of the ethoxylated alkylamines with a confirmed name and CAS (10.3390/polym15122656)
FAMILY_KNOWN = {(12, 2): ("N,N-bis(2-hydroxyethyl)dodecylamine", "1541-67-9"), (18, 2): ("N,N-bis(2-hydroxyethyl)octadecylamine", "10213-78-2")}
# published product ions of the family, and the diethanolamine ion (C4H12NO2+) with its water loss (C4H10NO+)
FAMILY_FRAGMENTS = ("C4H10NO", "C4H12NO2")


def family(entry: dict, list_id: str) -> list[dict]:
    """A family of saturated alkylamines CnH2n+3N with k ethylene oxide units, generated from the two ranges (ends included)."""
    (c0, c1), (k0, k1) = entry["family"]["chain"], entry["family"]["units"]
    out = []
    for c in range(c0, c1 + 1):
        for k in range(k0, k1 + 1):
            fm = f"C{c + 2 * k}H{2 * (c + 2 * k) + 3}NO{k}"
            name, cas = FAMILY_KNOWN.get((c, k), (f"{entry['name']} C{c} EO{k}", None))
            member = {**entry, "family": None, "id": f"{entry['id']}_c{c}", "name": name, "formula": fm, "cas": cas}
            frags = [round(_mass(f) - ELECTRON, 5) for f in FAMILY_FRAGMENTS]
            for ion in expand(member, list_id):
                water = round(ion["mz"] - _mass("H2O"), 5)
                extra = {"frags": [*frags, water]} if ion["adduct"] == "[M+H]+" else {}
                out.append({**ion, "series": {"id": f"{member['id']}|{ion['adduct']}", "n": k}, **extra})
    return out


def info(meta: dict, items: list[dict]) -> dict:
    """Provenance of a built-in list: where it comes from, its version or date (None when not documented), what it covers."""
    return {"url": meta.get("url"), "doi": meta.get("doi"), "version": meta.get("version"), "date": meta.get("date"),
            "source_known": meta.get("source_known", True), "provenance": meta.get("provenance"),
            "compounds": len({i["id"] for i in items}), "classes": len({i["cls"] for i in items if i["cls"]})}


@lru_cache(maxsize=1)
def builtin() -> dict:
    d = json.loads(PATH.read_text(encoding="utf-8"))
    items = [i for e in d["entries"] for i in expand(e, d["id"])]
    return {"id": d["id"], "name": d["name"], "source": d["source"], "license": d["license"], "builtin": True, "info": info(d, items), "items": items}


@lru_cache(maxsize=1)
def pesticides() -> dict:
    """The second built-in list: target compounds, not background, so `background` is false (the mass-accuracy check skips it)."""
    meta = json.loads(PEST_META.read_text(encoding="utf-8"))
    items = []
    for r in csv.DictReader(PEST.open(encoding="utf-8"), delimiter=";"):
        f = parse_formula(r["formula"])
        base = {"list": meta["id"], "id": r["id"], "cls": meta["classes"][r["class"]], "source": f"PubChem CID {r['pubchem_cid']}", "note": None,
                "name": r["name"], "formula": fmt(f), "tags": [f"chemical:{r['class']}", f"use:{r['use']}"],
                "smiles": r["smiles"], "inchikey": r["inchikey"], "series": None, "mzonly": False}
        for ad in r["ions"].split("|"):
            sh, z = ion_shift(ad)
            items.append({**base, "adduct": ad, "z": z, "mz": round((mass(f) + sh) / z, 5), "pol": 1 if ad.endswith("+") else -1})
    return {"id": meta["id"], "name": meta["name"], "source": meta["source"], "license": meta["license"], "builtin": True, "background": False, "info": info(meta, items), "items": items}


MORE = Path(__file__).with_name("contaminants_more.json")        # the other background lists (additives, personal care) and the link-only tables


@lru_cache(maxsize=1)
def _more() -> dict:
    return json.loads(MORE.read_text(encoding="utf-8"))


def more() -> list[dict]:
    """The background lists compiled for this program. `calibration` is false: the mass-accuracy check keeps its own reference ions (Keller 2008)."""
    out = []
    for d in _more()["lists"]:
        items = [i for e in d["entries"] for i in expand(e, d["id"])]
        out.append({"id": d["id"], "name": d["name"], "source": d["source"], "license": d["license"], "builtin": True, "calibration": False, "info": info(d, items), "items": items})
    return out


def links() -> list[dict]:
    """Published tables of contaminants that cannot be reproduced (no licence): shown as links, never read."""
    return _more()["links"]


def lists() -> list[dict]:
    """Every built-in list, in the order the page shows them."""
    return [builtin(), pesticides(), *more()]
